pub mod event;
pub mod event_source;
pub mod ignore;
pub use event_source::EventSource;
use std::path::PathBuf;
use tracing::error;

use crate::ignore::parse_ignore;

pub struct Config {
    is_recursive: bool,
    allow_git_ignore: bool,
}

pub fn ignore_files(path: PathBuf) {
    let git_ignore_path = path.join(".gitignore");
    let watcherd_ign_path = path.join(".watcherdignore");
    if let Err(e) = parse_ignore(path.clone(), git_ignore_path) {
        error!("unable to parse git ignore{}", e)
    }
    if let Err(e) = parse_ignore(path, watcherd_ign_path) {
        error!("unable to parse watcherd ignore {}", e)
    }
}
