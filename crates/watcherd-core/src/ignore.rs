use globset::{Error, Glob, GlobSet, GlobSetBuilder};
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use tracing::info;

pub struct IgnoreMatcher {
    matcher: GlobSet,
}

impl IgnoreMatcher {
    pub fn new() -> Self {
        Self {
            matcher: GlobSetBuilder::new().build().unwrap(),
        }
    }

    fn commit(&mut self, builder: &mut GlobSetBuilder) -> io::Result<()> {
        self.matcher = builder
            .build()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        Ok(())
    }
    fn add_glob(&mut self, pat: &str, builder: &mut GlobSetBuilder) -> io::Result<()> {
        let glob = Glob::new(pat);
        let g = glob.map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        builder.add(g);
        Ok(())
    }

    pub fn parse_ignore(&mut self, path: &PathBuf) -> io::Result<()> {
        let ignore_path = path.join(".watcherdignore");
        let file = File::open(ignore_path)?;
        let reader = BufReader::new(file);
        let mut builder = GlobSetBuilder::new();
        info!("ignored dirs : ");
        for line in reader.lines() {
            let line = line?;
            let ignore_path = path.join(line);
            let final_path = match ignore_path.to_str() {
                Some(s) => s,
                None => continue,
            };
            info!("dir : {}", final_path);
            self.add_ignore_rule(final_path, &mut builder)?;
        }
        self.commit(&mut builder)
    }

    pub fn add_ignore_rule(&mut self, line: &str, builder: &mut GlobSetBuilder) -> io::Result<()> {
        self.add_glob(line, builder)?;
        Ok(())
    }

    pub fn exists<P: AsRef<Path>>(&self, path: &P) -> bool {
        self.matcher.is_match(path)
    }
}
