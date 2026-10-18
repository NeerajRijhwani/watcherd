use std::io;

use clap::Parser;
use tokio::sync::mpsc;
use tokio::sync::mpsc::Receiver;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;
use watcherd_core::event::RawEvent;
use watcherd_inotify::notify::{InotifyWatcher, WatchHandler};
#[derive(Debug, Parser)]
struct Args {
    #[arg(short, long, num_args = 1.. )]
    add_dir: Vec<String>,

    #[arg(short,long, num_args=1..)]
    remove_dir: Vec<String>,
}
#[tokio::main]
async fn main() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("watcherd=info"));

    tracing_subscriber::fmt().with_env_filter(filter).init();

    info!("watcherd is starting");
    warn!("This is a warning");

    let (watcher, mut handler) = match InotifyWatcher::new() {
        Ok((w, h)) => (w, h),
        Err(e) => {
            // handle error
            tracing::error!("watcherd init failed {}", e);
            return;
        }
    };
    let args = Args::parse();

    if let Err(e) = handle(args, &mut handler) {
        tracing::error!(error = %e, "watcherd failed due to WatchHandler");
        std::process::exit(1);
    }

    if let Err(e) = run(watcher).await {
        tracing::error!(error = %e, "watcherd failed due to InotifyWatcher");
        std::process::exit(1);
    }
}

async fn run(watcher: InotifyWatcher) -> io::Result<()> {
    let (tx, rx) = mpsc::channel(1024);
    tokio::spawn(async move {
        if let Err(e) = watcher.read_events(tx).await {
            tracing::error!("watcher died: {e}");
        }
    });
    event_channel(rx).await;
    Ok(())
}

async fn event_channel(mut rx: Receiver<Box<RawEvent>>) {
    while let Some(message) = rx.recv().await {
        tracing::info!("Event Captured : {:?}", message)
    }
}

fn handle(args: Args, handler: &mut WatchHandler) -> io::Result<()> {
    for path in &args.add_dir {
        handler.add_dir(path.as_str())?;
    }

    for path in args.remove_dir {
        handler.remove_dir(&path)?;
    }
    Ok(())
}
