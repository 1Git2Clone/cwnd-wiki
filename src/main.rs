//! Tools for filling the game's MediaWiki. Login env: `WIKI_API`, `WIKI_USER`, `WIKI_PASS` (bot password),
//! read from the environment or a dotenv file (the default one in the working directory, or --env-file).

mod bitwarden;
mod cmd;
mod item;
mod wiki;

use clap::{Parser, Subcommand};
use std::{path::PathBuf, process::exit};
use wiki::{Login, Res};

#[derive(Parser)]
#[command(about = "Tools for filling the game's MediaWiki")]
struct Cli {
    /// Read the wiki login from this dotenv file instead of the default one, e.g. for a second wiki
    #[arg(long, global = true, value_name = "FILE")]
    env_file: Option<PathBuf>,
    /// Take the wiki login from the Bitwarden item "cwnd-wiki <WIKI>" instead, e.g. --bw miraheze
    #[arg(long, global = true, value_name = "WIKI", conflicts_with = "env_file")]
    bw: Option<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Validate a JSON array of items and write it to the wiki's data page (schema: src/item.rs)
    Data(cmd::data::Args),
    /// Print the current text of wiki pages
    Get(cmd::get::Args),
    /// Push wiki pages from files: "Module:Item.lua" becomes the page Module:Item (*.wiki and *.lua, not recursive)
    Pages(cmd::pages::Args),
    /// Print the JSON Schema of the items file (what the Luau exporter must produce)
    Schema,
    /// Upload every image in a folder; files already on the wiki are skipped
    Upload(cmd::upload::Args),
}

fn main() -> Res<()> {
    let cli = Cli::parse();
    // login settings may live in a git-ignored file; real environment variables (e.g. from just dev) win
    match &cli.env_file {
        Some(path) => {
            dotenvy::from_path(path)
                .map_err(|e| format!("{}: {}", path.display(), dotenv_error(&e)))?;
        }
        None => match dotenvy::dotenv() {
            Err(e) if !e.not_found() => return Err(dotenv_error(&e).into()),
            _ => {}
        },
    }
    let login = cli.bw.map_or(Login::Env, Login::Bitwarden);
    let failed = match cli.cmd {
        Cmd::Data(args) => cmd::data::run(args, &login)?,
        Cmd::Get(args) => cmd::get::run(&args, &login)?,
        Cmd::Pages(args) => cmd::pages::run(args, &login)?,
        Cmd::Schema => {
            println!("{}", item::schema());
            0
        }
        Cmd::Upload(args) => cmd::upload::run(args, &login)?,
    };
    if failed > 0 {
        exit(1);
    }
    Ok(())
}

/// A dotenv error without the offending line, since that line may hold the password.
fn dotenv_error(e: &dotenvy::Error) -> String {
    match e {
        dotenvy::Error::LineParse(line, at) => {
            // name the key only when it looks like one; a line without "=" could be a bare password
            let key = line.split_once('=').map(|(k, _)| k.trim()).filter(|k| {
                !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
            match key {
                Some(key) => format!("dotenv file: can't parse the {key} line (at character {at})"),
                None => format!("dotenv file: can't parse a line (at character {at})"),
            }
        }
        other => format!("dotenv file: {other}"),
    }
}
