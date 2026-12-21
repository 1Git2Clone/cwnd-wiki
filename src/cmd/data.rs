use crate::item::{Item, data_page};
use crate::wiki::{Login, Res};
use std::{fs, path::PathBuf};

#[derive(clap::Args)]
pub struct Args {
    /// JSON array of items
    items: PathBuf,
    /// Print the data page instead of saving
    #[arg(long)]
    dry_run: bool,
    /// Overwrite the page even if a person (not a bot account) edited it last
    #[arg(long)]
    force: bool,
    #[arg(long, default_value = "Module:Items/data.json")]
    page: String,
}

/// Returns 1 if the page was not saved.
pub fn run(args: Args, login: &Login) -> Res<usize> {
    let Args {
        items: path,
        dry_run,
        force,
        page,
    } = args;
    let json = fs::read_to_string(&path)?;
    let items: Vec<Item> =
        serde_json::from_str(&json).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = data_page(&items)?;
    if dry_run {
        println!("{text}");
        return Ok(0);
    }

    let wiki = login.connect()?;
    if let Some((editor, _)) = wiki.last_revision(&page)?
        && !force
        && !wiki.is_bot_edit(&editor)?
    {
        return Err(format!(
            "{page} was last edited by {editor}, not a bot; check that edit, then rerun with --force"
        )
        .into());
    }
    let res = wiki.edit(&page, &text, &format!("Import {} items", items.len()))?;
    if res["edit"]["result"] == "Success" {
        println!("saved {page} ({} items)", items.len());
        println!("purged {} pages that use it", wiki.purge_embedding(&page)?);
        Ok(0)
    } else {
        println!("FAILED {page} {}", res.get("error").unwrap_or(&res));
        Ok(1)
    }
}
