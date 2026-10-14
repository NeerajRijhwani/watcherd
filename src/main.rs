use tracing::{debug, error, info, warn};
use tracing_subscriber::EnvFilter;

fn main() {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("watcherd=info"));

    tracing_subscriber::fmt().with_env_filter(filter).init();

    info!("watcherd is starting");
    warn!("This is a warning");
}
