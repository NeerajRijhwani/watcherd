use tracing::{debug, error, info, warn};
use tracing_subscriber::EnvFilter;

use watcherd_inotify::notify::InotifyWatcher;

const FILE_NAME: &str = "/home/neeraj/Projects/test/";

fn main() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("watcherd=info"));

    tracing_subscriber::fmt().with_env_filter(filter).init();

    info!("watcherd is starting");
    warn!("This is a warning");

    if let Err(e) = run() {
        tracing::error!(error = %e, "watcherd failed");
        std::process::exit(1);
    }
}

fn run() -> std::io::Result<()> {
    let mut watcher = InotifyWatcher::new()?;
    watcher.add_dir(FILE_NAME)?;
    watcher.read_events()?;
    Ok(())
}
