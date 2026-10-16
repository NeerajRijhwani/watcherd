use inotify::{EventMask, Inotify, WatchDescriptor, WatchMask};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use tracing;
use watcherd_core::event::{self, EventKind, RawEvent};
// const FILE_NAME: &str = "/home/neeraj/Projects/test/";

pub struct InotifyWatcher {
    inotify: Inotify,
    watches: HashMap<WatchDescriptor, PathBuf>,
}

impl InotifyWatcher {
    pub fn new() -> io::Result<Box<Self>> {
        let inotify = Inotify::init()?;

        let watcher = Self {
            inotify: inotify,
            watches: HashMap::new(),
        };

        Ok(Box::new(watcher))
    }

    pub fn add_dir(&mut self, path: &str) -> io::Result<()> {
        let dir_path = PathBuf::from(path);

        // checks if the path is a direcctory or not

        if !dir_path.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Path '{}' is not a valid directory", path),
            ));
        }

        // Returns A WatchDesciptor when a Path is added

        let wd = self.inotify.watches().add(
            path,
            WatchMask::MODIFY | WatchMask::CREATE | WatchMask::DELETE,
        )?;
        // insert the WatchDesciptor in the HashMap
        self.watches.insert(wd, dir_path);

        Ok(())
    }

    pub fn read_events(&mut self) -> io::Result<()> {
        let mut buffer = [0; 1024];

        loop {
            let events = self
                .inotify
                .read_events_blocking(&mut buffer)
                .map_err(|e| io::Error::new(e.kind(), format!("Error while reading events")))?;

            for ev in events {
                let e = self.extract_event(&ev);
                tracing::info!("{:?}", e);
            }
        }
    }

    fn extract_event(&self, e: &inotify::Event<&std::ffi::OsStr>) -> Option<Box<RawEvent>> {
        let kind = if e.mask.contains(EventMask::CREATE) {
            EventKind::Create
        } else if e.mask.contains(EventMask::DELETE) {
            EventKind::Delete
        } else if e.mask.contains(EventMask::MODIFY) {
            EventKind::Modify
        } else {
            EventKind::Other
        };

        let path = self.watches.get(&e.wd)?.join(e.name?);

        let is_dir = e.mask.contains(EventMask::ISDIR);
        let cookie = Some(e.cookie);

        Some(event::init_raw_event(path, kind, cookie, is_dir))
    }
}
