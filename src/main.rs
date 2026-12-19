//! Tools for filling the game's MediaWiki. Login env: WIKI_API, WIKI_USER, WIKI_PASS (bot password),
//! read from the environment or a dotenv file in the working directory.

mod item;
mod wiki;

use clap::{Parser, Subcommand};
use item::{Item, data_page, schema};
use std::{fs, path::PathBuf, process::exit, thread::sleep, time::Duration};
use wiki::{Res, Wiki};

#[derive(Parser)]
#[command(about = "Tools for filling the game's MediaWiki")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Validate a JSON array of items and write it to the wiki's data page (schema: src/item.rs)
    Data {
        /// JSON array of items
        items: PathBuf,
        /// Print the data page instead of saving
        #[arg(long)]
        dry_run: bool,
        /// Overwrite the page even if someone other than the bot edited it last
        #[arg(long)]
        force: bool,
        #[arg(long, default_value = "Module:Items/data.json")]
        page: String,
    },
    /// Push wiki pages from files: "Module:Item.lua" becomes the page Module:Item (*.wiki and *.lua, not recursive)
    Pages {
        #[arg(default_value = "pages")]
        dir: PathBuf,
        /// List the page titles instead of saving
        #[arg(long)]
        dry_run: bool,
        /// Overwrite pages even if someone other than the bot edited them last
        #[arg(long)]
        force: bool,
    },
    /// Print the JSON Schema of the items file (what the Luau exporter must produce)
    Schema,
    /// Upload every image in a folder; files already on the wiki are skipped
    Upload {
        folder: PathBuf,
        /// List the files instead of uploading
        #[arg(long)]
        dry_run: bool,
        /// Wikitext for each file page, e.g. "[[Category:Images]]"
        #[arg(long, default_value = "")]
        text: String,
    },
}

const IMAGE_EXTS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

fn main() -> Res<()> {
    // login settings may live in a git-ignored file; real environment variables (e.g. from make dev) win
    dotenvy::dotenv().ok();
    let failed = match Cli::parse().cmd {
        Cmd::Schema => {
            println!("{}", schema());
            0
        }
        Cmd::Pages {
            dir,
            dry_run,
            force,
        } => pages(dir, dry_run, force)?,
        Cmd::Data {
            items,
            dry_run,
            force,
            page,
        } => data(items, dry_run, force, &page)?,
        Cmd::Upload {
            folder,
            dry_run,
            text,
        } => upload(folder, dry_run, &text)?,
    };
    if failed > 0 {
        exit(1);
    }
    Ok(())
}

/// Returns 1 if the page was not saved.
fn data(path: PathBuf, dry_run: bool, force: bool, page: &str) -> Res<usize> {
    let json = fs::read_to_string(&path)?;
    let items: Vec<Item> =
        serde_json::from_str(&json).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = data_page(&items)?;
    if dry_run {
        println!("{text}");
        return Ok(0);
    }

    let wiki = Wiki::login_from_env()?;
    if let Some((editor, _)) = wiki.last_revision(page)?
        && editor != wiki.user
        && !force
    {
        return Err(format!(
            "{page} was last edited by {editor}, not the bot; check that edit, then rerun with --force"
        )
        .into());
    }
    let res = wiki.edit(page, &text, &format!("Import {} items", items.len()))?;
    if res["edit"]["result"] == "Success" {
        println!("saved {page} ({} items)", items.len());
        println!("purged {} pages that use it", wiki.purge_embedding(page)?);
        Ok(0)
    } else {
        println!("FAILED {page} {}", res.get("error").unwrap_or(&res));
        Ok(1)
    }
}

/// Returns the number of failed pages.
fn pages(dir: PathBuf, dry_run: bool, force: bool) -> Res<usize> {
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    files.retain(|f| matches!(f.extension().and_then(|e| e.to_str()), Some("wiki" | "lua")));
    files.sort();
    let titles = files
        .iter()
        .map(|f| {
            f.file_stem()
                .and_then(|s| s.to_str())
                .ok_or("non-UTF-8 file name")
        })
        .collect::<Result<Vec<_>, _>>()?;
    if dry_run {
        titles.iter().for_each(|t| println!("{t}"));
        return Ok(0);
    }

    let wiki = Wiki::login_from_env()?;
    let (mut saved, mut unchanged, mut skipped, mut failed) = (0, 0, 0, 0);
    for (file, title) in files.iter().zip(titles) {
        let text = fs::read_to_string(file)?;
        if let Some((editor, current)) = wiki.last_revision(title)? {
            // MediaWiki stores pages without trailing whitespace
            if current.trim_end() == text.trim_end() {
                unchanged += 1;
                continue;
            }
            if editor != wiki.user && !force {
                skipped += 1;
                println!(
                    "skipped {title}: last edited by {editor}, not the bot (check it, then --force)"
                );
                continue;
            }
        }
        let res = wiki.edit(title, &text, "Sync from the cwnd-wiki repo")?;
        if res["edit"]["result"] != "Success" {
            failed += 1;
            println!("FAILED {title} {}", res.get("error").unwrap_or(&res));
        } else if res["edit"].get("nochange").is_some() {
            unchanged += 1;
        } else {
            saved += 1;
            println!("saved {title}");
            sleep(Duration::from_secs(1)); // be polite to the wiki
        }
    }
    println!("done: {saved} saved, {unchanged} unchanged, {skipped} skipped, {failed} failed");
    Ok(failed)
}

/// Returns the number of failed uploads.
fn upload(folder: PathBuf, dry_run: bool, text: &str) -> Res<usize> {
    let mut files: Vec<PathBuf> = fs::read_dir(&folder)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    files.retain(|f| {
        f.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| IMAGE_EXTS.contains(&e.to_lowercase().as_str()))
    });
    files.sort();
    println!("{} files in {}", files.len(), folder.display());
    if dry_run {
        files.iter().for_each(|f| println!("{}", f.display()));
        return Ok(0);
    }

    let wiki = Wiki::login_from_env()?;
    let (mut ok, mut skipped, mut failed) = (0, 0, 0);
    for f in &files {
        let name = f
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("non-UTF-8 file name")?;
        let res = wiki.upload(f, name, text)?;
        let code = res["error"]["code"].as_str().unwrap_or("");
        match res["upload"]["result"].as_str() {
            Some("Success") => {
                ok += 1;
                println!("uploaded {name}");
            }
            // never overwrite: an existing file is a warning (or a fileexists-* error)
            Some("Warning") => {
                skipped += 1;
                println!("skipped {name} {}", res["upload"]["warnings"]);
            }
            _ if code.starts_with("fileexists") => {
                skipped += 1;
                println!("skipped {name} ({code})");
            }
            _ => {
                failed += 1;
                println!("FAILED {name} {}", res.get("error").unwrap_or(&res));
            }
        }
        sleep(Duration::from_secs(1)); // be polite to the wiki
    }
    println!("done: {ok} uploaded, {skipped} skipped, {failed} failed");
    Ok(failed)
}
