use std::path::PathBuf;

use clap::Parser;

#[derive(Debug, Parser)]
struct Args {
    #[arg(short, long)]
    path: PathBuf,
}

fn start_cli() {
    let cli = Args::parse();
}
