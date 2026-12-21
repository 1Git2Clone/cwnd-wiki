//! One module per subcommand: its options (`Args`) and its `run`, which returns the number of failures.

pub mod data;
pub mod get;
pub mod pages;
pub mod upload;

use crate::wiki::Res;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Files directly in `dir` (not recursive) whose extension passes `keep`, sorted by name.
fn files_in(dir: &Path, keep: impl Fn(&str) -> bool) -> Res<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    files.retain(|f| f.extension().and_then(|e| e.to_str()).is_some_and(&keep));
    files.sort();
    Ok(files)
}
