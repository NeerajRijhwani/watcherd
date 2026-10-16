use std::path::PathBuf;

#[derive(Debug)]
pub enum EventKind {
    Create,
    Delete,
    Modify,
    Other,
}

#[derive(Debug)]
pub struct RawEvent {
    pub path: PathBuf,
    pub kind: EventKind,
    pub cookie: Option<u32>,
    pub is_dir: bool,
}

pub fn init_raw_event(
    path: PathBuf,
    kind: EventKind,
    cookie: Option<u32>,
    is_dir: bool,
) -> Box<RawEvent> {
    Box::new(RawEvent {
        path,
        kind,
        cookie,
        is_dir,
    })
}
