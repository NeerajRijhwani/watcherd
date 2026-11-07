use std::fs::read_dir;
use std::path::Path;
use std::{io, path::PathBuf};
use watcherd_core;
//walikng a directory to store all the sub dirs in a vector
pub fn walk_dir(path: &str) -> io::Result<Vec<PathBuf>> {
    let dir_path = PathBuf::from(path);

    if !dir_path.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Path '{}' is not a valid directory", path),
        ));
    }
    watcherd_core::ignore_files(dir_path.clone());
    let mut ls: Vec<PathBuf> = Vec::new();
    recur_dir(dir_path, &mut ls)?;
    Ok(ls)
}

// recursively find dirs
pub fn recur_dir(dir: impl AsRef<Path>, list: &mut Vec<PathBuf>) -> io::Result<()> {
    let dir = dir.as_ref();
    list.push(dir.to_path_buf());

    for file in read_dir(dir)? {
        let file = file?;
        let path = file.path();
        let recur_path = path.clone();
        if path.is_dir() {
            recur_dir(recur_path, list)?;
        }
    }
    Ok(())
}
