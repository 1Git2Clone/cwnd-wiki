use crate::wiki::{Login, Res};

#[derive(clap::Args)]
pub struct Args {
    /// Page titles, e.g. MediaWiki:Common.css
    #[arg(required = true)]
    titles: Vec<String>,
}

/// Prints each page's current text (the wiki may be private, so this needs the login too).
pub fn run(args: &Args, login: &Login) -> Res<usize> {
    let wiki = login.connect()?;
    let mut missing = 0;
    for title in &args.titles {
        if let Some((editor, text)) = wiki.last_revision(title)? {
            println!("===== {title} (last edit: {editor})\n{text}");
        } else {
            missing += 1;
            println!("===== {title}: no such page");
        }
    }
    Ok(missing)
}
