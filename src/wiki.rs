//! Minimal MediaWiki API client (bot-password login, edit, upload).

use reqwest::blocking::{Client, RequestBuilder, multipart};
use serde_json::Value;
use std::{env, error::Error, path::Path, thread::sleep, time::Duration};

pub type Res<T> = Result<T, Box<dyn Error>>;

/// A bot-password login: the wiki's api.php URL, Name@appid and the password.
pub struct Creds {
    pub api: String,
    pub user: String,
    pub pass: String,
}

impl Creds {
    /// From `WIKI_API`, `WIKI_USER` and `WIKI_PASS` (the environment or a dotenv file).
    pub fn from_env() -> Res<Self> {
        let var = |k: &str| env::var(k).map_err(|_| format!("{k} is not set"));
        Ok(Self {
            api: var("WIKI_API")?,
            user: var("WIKI_USER")?,
            pass: var("WIKI_PASS")?,
        })
    }
}

/// Where the login comes from. Read only when a command talks to the wiki, so --dry-run never asks.
pub enum Login {
    Env,
    /// The Bitwarden item "cwnd-wiki <wiki>"
    Bitwarden(String),
}

impl Login {
    pub fn connect(&self) -> Res<Wiki> {
        let creds = match self {
            Self::Env => Creds::from_env()?,
            Self::Bitwarden(wiki) => crate::bitwarden::creds(wiki)?,
        };
        Wiki::login(&creds)
    }
}

pub struct Wiki {
    http: Client,
    api: String,
    csrf: String,
    /// The logged-in user, without the "@appid" suffix.
    pub user: String,
}

impl Wiki {
    /// Logs in with a bot password.
    pub fn login(creds: &Creds) -> Res<Self> {
        let Creds { api, user, pass } = creds;
        let mut w = Wiki {
            http: Client::builder()
                .cookie_store(true)
                .user_agent("cwnd-wiki-tools/0.1")
                .build()?,
            api: api.clone(),
            csrf: String::new(),
            user: String::new(),
        };
        let q = w.get(&[("action", "query"), ("meta", "tokens"), ("type", "login")])?;
        let tok = q["query"]["tokens"]["logintoken"]
            .as_str()
            .ok_or("no login token")?
            .to_owned();
        let form = [
            ("action", "login"),
            ("lgname", user.as_str()),
            ("lgpassword", pass.as_str()),
            ("lgtoken", tok.as_str()),
        ];
        let r = Self::send(|| Ok(w.http.post(&w.api).form(&form)))?;
        if r["login"]["result"] != "Success" {
            return Err(format!("login failed: {}", r["login"]).into());
        }
        r["login"]["lgusername"]
            .as_str()
            .unwrap_or(user)
            .clone_into(&mut w.user);
        let q = w.get(&[("action", "query"), ("meta", "tokens")])?;
        q["query"]["tokens"]["csrftoken"]
            .as_str()
            .ok_or("no csrf token")?
            .clone_into(&mut w.csrf);
        Ok(w)
    }

    fn get(&self, params: &[(&str, &str)]) -> Res<Value> {
        Self::send(|| Ok(self.http.get(&self.api).query(params)))
    }

    /// Sends a request built by mk (rebuilt per attempt), retrying while the wiki is busy.
    fn send(mk: impl Fn() -> Res<RequestBuilder>) -> Res<Value> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            let v: Value = mk()?
                .query(&[("format", "json"), ("maxlag", "5")])
                .send()?
                .error_for_status()?
                .json()?;
            match v["error"]["code"].as_str() {
                Some(code @ ("ratelimited" | "maxlag")) if attempt < 5 => {
                    eprintln!("wiki busy ({code}), retrying in {}s", 10 * attempt);
                    sleep(Duration::from_secs(10 * attempt));
                }
                _ => return Ok(v),
            }
        }
    }

    /// None if the page doesn't exist, else (user who made the last edit, current text).
    pub fn last_revision(&self, title: &str) -> Res<Option<(String, String)>> {
        let q = self.get(&[
            ("action", "query"),
            ("titles", title),
            ("prop", "revisions"),
            ("rvprop", "user|content"),
            ("rvslots", "main"),
            ("formatversion", "2"),
        ])?;
        let page = &q["query"]["pages"][0];
        if page.get("missing").is_some() {
            return Ok(None);
        }
        let rev = &page["revisions"][0];
        let user = rev["user"].as_str().ok_or("bad query reply")?;
        let text = rev["slots"]["main"]["content"].as_str().unwrap_or("");
        Ok(Some((user.into(), text.into())))
    }

    /// Whether an edit by `editor` may be overwritten: it's ours, or another bot account's
    /// (e.g. a second importer). Edits by people are kept until someone passes --force.
    pub fn is_bot_edit(&self, editor: &str) -> Res<bool> {
        if editor == self.user {
            return Ok(true);
        }
        let q = self.get(&[
            ("action", "query"),
            ("list", "users"),
            ("ususers", editor),
            ("usprop", "groups"),
            ("formatversion", "2"),
        ])?;
        let groups = q["query"]["users"][0]["groups"].as_array();
        Ok(groups.is_some_and(|g| g.iter().any(|x| x == "bot")))
    }

    pub fn edit(&self, title: &str, text: &str, summary: &str) -> Res<Value> {
        let form = [
            ("action", "edit"),
            ("title", title),
            ("text", text),
            ("summary", summary),
            ("bot", "1"),
            ("token", &self.csrf),
        ];
        Self::send(|| Ok(self.http.post(&self.api).form(&form)))
    }

    /// Purges every page that transcludes or loads `title`, so readers see new data right away
    /// instead of whenever the job queue gets to it. Returns how many pages were purged.
    pub fn purge_embedding(&self, title: &str) -> Res<usize> {
        // shortcut: one batch (500 pages, 5000 with apihighlimits), add continuation when the wiki grows past that
        let form = [
            ("action", "purge"),
            ("generator", "embeddedin"),
            ("geititle", title),
            ("geilimit", "max"),
            ("forcelinkupdate", "1"),
        ];
        let res = Self::send(|| Ok(self.http.post(&self.api).form(&form)))?;
        if let Some(e) = res.get("error") {
            return Err(format!("purge failed: {e}").into());
        }
        Ok(res["purge"].as_array().map_or(0, Vec::len))
    }

    /// Uploads without ignoring warnings, so an existing file comes back as a warning, never overwritten.
    pub fn upload(&self, file: &Path, name: &str, text: &str) -> Res<Value> {
        Self::send(|| {
            let form = multipart::Form::new()
                .text("action", "upload")
                .text("filename", name.to_owned())
                .text("text", text.to_owned())
                .text("comment", "Bulk upload")
                .text("token", self.csrf.clone())
                .file("file", file)?;
            Ok(self.http.post(&self.api).multipart(form))
        })
    }
}
