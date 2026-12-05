pub mod event;
pub mod event_source;
pub mod ignore;
pub use event_source::EventSource;

pub struct Config {
    is_recursive: bool,
    allow_git_ignore: bool,
}
