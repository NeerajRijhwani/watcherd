# Watcherd

A lightweight filesystem watcher written in Rust.

watcherd is a filesystem monitoring utility designed to observe directory changes.
It watches directories for changes and detects filesystem activity as it happens, without repeatedly scanning directories. 
The goal is to provide a simple and efficient foundation for reacting to filesystem events.

## Requirements

  - Linux
  - Rust toolchain (rustc and cargo)

## Run Locally

  git clone https://github.com/NeerajRijhwani/watcherd.git

  cd watcherd
  
  cargo build --release
  
  cargo run --release

### Test,Linting and Formatting

  cargo test
  
  cargo check
  
  cargo clippy --all-targets --all-features
  
  cargo fmt



