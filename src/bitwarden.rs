//! Wiki logins from a Bitwarden vault, through the official `bw` CLI (`just bw-install`).
//! The item "cwnd-wiki <wiki>" holds the login: username (Name@appid), password, and the wiki's
//! api.php URL as its first URI.

use crate::wiki::{Creds, Res};
use serde::Deserialize;
use std::{
    env,
    process::{Command, Stdio},
};

#[derive(Deserialize)]
struct Item {
    name: String,
    login: Option<ItemLogin>,
}

#[derive(Deserialize)]
struct ItemLogin {
    username: Option<String>,
    password: Option<String>,
    uris: Option<Vec<Uri>>,
}

#[derive(Deserialize)]
struct Uri {
    uri: Option<String>,
}

pub fn creds(wiki: &str) -> Res<Creds> {
    let name = format!("cwnd-wiki {wiki}");
    // an unlocked terminal (export BW_SESSION=...) is reused; otherwise bw asks for the master password
    let session = match env::var("BW_SESSION") {
        Ok(s) if !s.is_empty() => s,
        _ => bw(&["unlock", "--raw"], None)?,
    };
    // `bw list --search` also returns items that merely mention the name, so match it exactly
    let items: Vec<Item> =
        serde_json::from_str(&bw(&["list", "items", "--search", &name], Some(&session))?)?;
    let mut matches = items.into_iter().filter(|i| i.name == name);
    let item = match (matches.next(), matches.next()) {
        (Some(item), None) => item,
        (None, _) => return Err(format!("no Bitwarden item named \"{name}\" (bw sync?)").into()),
        (Some(_), Some(_)) => {
            return Err(format!("more than one Bitwarden item named \"{name}\"").into());
        }
    };
    let login = item
        .login
        .ok_or_else(|| format!("Bitwarden item \"{name}\" is not a login"))?;
    let need = |v: Option<String>, what: &str| {
        v.filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Bitwarden item \"{name}\" has no {what}"))
    };
    let api = login
        .uris
        .and_then(|u| u.into_iter().next())
        .and_then(|u| u.uri);
    Ok(Creds {
        api: need(api, "URI (the wiki's api.php URL)")?,
        user: need(login.username, "username (Name@appid)")?,
        pass: need(login.password, "password")?,
    })
}

/// Runs bw with the terminal attached, so it can prompt; returns what it prints.
fn bw(args: &[&str], session: Option<&str>) -> Res<String> {
    let mut cmd = Command::new("bw");
    cmd.args(args)
        .stdin(Stdio::inherit())
        .stderr(Stdio::inherit());
    if let Some(s) = session {
        cmd.env("BW_SESSION", s);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("can't run bw ({e}); install it with just bw-install"))?;
    if !out.status.success() {
        return Err(format!("bw {} failed", args.join(" ")).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}
