use inotify::{Inotify, WatchDescriptor, WatchMask};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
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

            for event in events {
                tracing::info!("{:?}", event);
            }
        }
    }
}
