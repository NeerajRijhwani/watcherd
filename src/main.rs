use clap::{ArgAction, Parser};
use tracing::{debug, error, info, warn};
use tracing_subscriber::EnvFilter;
use watcherd_inotify::notify::InotifyWatcher;

#[derive(Debug, Parser)]
struct Args {
    #[arg(short, long, num_args = 1.. )]
    path: Vec<String>,
}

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
    let cli = Args::parse();

    for path in &cli.path {
        watcher.add_dir(path.as_str())?;
    }

    watcher.read_events()?;
    Ok(())
}
