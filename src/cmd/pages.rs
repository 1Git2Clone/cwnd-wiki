use super::files_in;
use crate::wiki::{Login, Res};
use std::{fs, path::PathBuf, thread::sleep, time::Duration};

#[derive(clap::Args)]
pub struct Args {
    #[arg(default_value = "pages")]
    dir: PathBuf,
    /// List the page titles instead of saving
    #[arg(long)]
    dry_run: bool,
    /// Overwrite pages even if a person (not a bot account) edited them last
    #[arg(long)]
    force: bool,
}

/// Returns the number of failed pages.
pub fn run(args: Args, login: &Login) -> Res<usize> {
    let Args {
        dir,
        dry_run,
        force,
    } = args;
    let files = files_in(&dir, |ext| matches!(ext, "wiki" | "lua"))?;
    let titles = files
        .iter()
        .map(|f| {
            f.file_stem()
                .and_then(|s| s.to_str())
                .ok_or("non-UTF-8 file name")
        })
        .collect::<Result<Vec<_>, _>>()?;
    if dry_run {
        for t in &titles {
            println!("{t}");
        }
        return Ok(0);
    }

    let wiki = login.connect()?;
    let (mut saved, mut unchanged, mut skipped, mut failed) = (0, 0, 0, 0);
    for (file, title) in files.iter().zip(titles) {
        let text = fs::read_to_string(file)?;
        if let Some((editor, current)) = wiki.last_revision(title)? {
            // MediaWiki stores pages without trailing whitespace
            if current.trim_end() == text.trim_end() {
                unchanged += 1;
                continue;
            }
            if !force && !wiki.is_bot_edit(&editor)? {
                skipped += 1;
                println!(
                    "skipped {title}: last edited by {editor}, not a bot (check it, then --force)"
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
