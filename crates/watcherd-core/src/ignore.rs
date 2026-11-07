use globset::GlobSet;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::PathBuf;
use tracing::info;

#[derive(Debug)]
pub struct IgnoreRule {
    pub pattern: String,

    // Whether the pattern ends with /
    pub directory_only: bool,

    // Whether the pattern starts with /
    pub anchored: bool,

    // Whether the pattern contains /
    pub has_slash: bool,

    // Directory containing the ignore file
    pub base_dir: PathBuf,
}

pub struct IgnoreMatcher {
    pub matcher: GlobSet,
}

pub struct IgnoreFile {
    // Location of .gitignore or .ignore
    pub path: PathBuf,

    // Directory relative to which its rules apply
    pub base_dir: PathBuf,
}

pub fn parse_ignore(base_dir: PathBuf, path: PathBuf) -> io::Result<()> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);

    for line in reader.lines() {
        let line = line?;
        let directory_only = line.ends_with('/');

        let anchored = line.starts_with('/');

        let has_slash = line.contains('/');

        let rule = IgnoreRule {
            pattern: line,
            directory_only,
            anchored,
            has_slash,
            base_dir: base_dir.clone(),
        };

        info!("pattern ignored {:?}", rule);
    }
    Ok(())
}
