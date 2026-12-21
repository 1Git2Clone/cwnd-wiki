use super::files_in;
use crate::wiki::{Login, Res};
use std::{path::PathBuf, thread::sleep, time::Duration};

const IMAGE_EXTS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "svg"];

#[derive(clap::Args)]
pub struct Args {
    folder: PathBuf,
    /// List the files instead of uploading
    #[arg(long)]
    dry_run: bool,
    /// Wikitext for each file page, e.g. "[[Category:Images]]"
    #[arg(long, default_value = "")]
    text: String,
}

/// Returns the number of failed uploads.
pub fn run(args: Args, login: &Login) -> Res<usize> {
    let Args {
        folder,
        dry_run,
        text,
    } = args;
    let files = files_in(&folder, |ext| {
        IMAGE_EXTS.contains(&ext.to_lowercase().as_str())
    })?;
    println!("{} files in {}", files.len(), folder.display());
    if dry_run {
        for f in &files {
            println!("{}", f.display());
        }
        return Ok(0);
    }

    let wiki = login.connect()?;
    let (mut ok, mut skipped, mut failed) = (0, 0, 0);
    for f in &files {
        let name = f
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("non-UTF-8 file name")?;
        let res = wiki.upload(f, name, &text)?;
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
