//! Tools for filling the game's MediaWiki. Login env: WIKI_API, WIKI_USER, WIKI_PASS (bot password),
//! read from the environment or a dotenv file in the working directory.

mod cmd;
mod item;
mod wiki;

use clap::{Parser, Subcommand};
use std::process::exit;
use wiki::Res;

#[derive(Parser)]
#[command(about = "Tools for filling the game's MediaWiki")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Validate a JSON array of items and write it to the wiki's data page (schema: src/item.rs)
    Data(cmd::data::Args),
    /// Push wiki pages from files: "Module:Item.lua" becomes the page Module:Item (*.wiki and *.lua, not recursive)
    Pages(cmd::pages::Args),
    /// Print the JSON Schema of the items file (what the Luau exporter must produce)
    Schema,
    /// Upload every image in a folder; files already on the wiki are skipped
    Upload(cmd::upload::Args),
}

fn main() -> Res<()> {
    // login settings may live in a git-ignored file; real environment variables (e.g. from make dev) win
    dotenvy::dotenv().ok();
    let failed = match Cli::parse().cmd {
        Cmd::Data(args) => cmd::data::run(args)?,
        Cmd::Pages(args) => cmd::pages::run(args)?,
        Cmd::Schema => {
            println!("{}", item::schema());
            0
        }
        Cmd::Upload(args) => cmd::upload::run(args)?,
    };
    if failed > 0 {
        exit(1);
    }
    Ok(())
}
