use std::io;

use clap::Parser;
use tokio::sync::mpsc;
use tokio::sync::mpsc::Receiver;
use tokio_util::sync::CancellationToken;
use tracing::{error, info, warn};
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
    let token = CancellationToken::new();
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("watcherd=info"));

    tracing_subscriber::fmt().with_env_filter(filter).init();

    info!("watcherd is starting");
    warn!("This is a warning");

    let (watcher, mut handler) = match InotifyWatcher::new() {
        Ok((w, h)) => (w, h),
        Err(e) => {
            // handle error
            error!("watcherd init failed {}", e);
            return;
        }
    };
    let args = Args::parse();

    if let Err(e) = handle(args, &mut handler) {
        error!(error = %e, "watcherd failed due to WatchHandler");
        std::process::exit(1);
    }
    let daemon_token = token.clone();
    let daemon = tokio::spawn(async move { run(watcher, daemon_token).await });

    shutdown(token, daemon).await
}

async fn run(watcher: InotifyWatcher, daemon_token: CancellationToken) -> io::Result<()> {
    let (tx, rx) = mpsc::channel(1024);
    let producer_token = daemon_token.clone();
    let consumer_token = daemon_token.clone();
    let reader = tokio::spawn(async move { watcher.read_events(tx, producer_token).await });

    event_channel(rx, consumer_token).await;
    match reader.await {
        Ok(Ok(())) => info!("Event Producer stopped"),
        Ok(Err(e)) => tracing::error!(error = %e, "Event Producer failed"),
        Err(e) => tracing::error!(error = %e, "Event Producer tokio task failed"),
    }

    Ok(())
}

async fn event_channel(mut rx: Receiver<Box<RawEvent>>, token: CancellationToken) {
    loop {
        tokio::select! {
             _=token.cancelled() =>{
                 tracing::info!("Event Consumer shutting down");
                 break;
            }
            message= rx.recv() => {
                match message{
                    Some(message)=>{
                         tracing::info!("Event Captured : {:?}", message)
                    }
                    None => break,
                }
            }
        }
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

async fn shutdown(token: CancellationToken, daemon: tokio::task::JoinHandle<io::Result<()>>) {
    if let Err(e) = tokio::signal::ctrl_c().await {
        tracing::error!(error = %e, "failed to listen cntrl C");
        token.cancel();
        return;
    }
    token.cancel();
    info!("Shutdown signal received");
    token.cancel();

    match daemon.await {
        Ok(Ok(())) => info!("watcherd shut down cleanly"),
        Ok(Err(e)) => tracing::error!(error = %e, "watcherd failed"),
        Err(e) => tracing::error!(error = %e, "daemon task failed"),
    }
}
