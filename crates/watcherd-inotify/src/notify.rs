use inotify::{EventMask, Inotify, StreamExt, WatchDescriptor, WatchMask, Watches};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, mpsc};

use std::path::{Path, PathBuf};
use tracing;
use watcherd_core::event::{self, EventKind, RawEvent};

type WatchMap = Arc<Mutex<HashMap<WatchDescriptor, PathBuf>>>;

#[derive(Clone)]
pub struct WatchHandler {
    watches: Watches,
    map: WatchMap,
}

impl WatchHandler {
    pub fn add_dir(&mut self, path: &str) -> io::Result<()> {
        let dir_path = PathBuf::from(path);

        // checks if the path is a direcctory or not

        if !dir_path.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Path '{}' is not a valid directory", path),
            ));
        }

        // clones the watches of Arc i.e  holds a refernce to watcher since Arc is a smart pointer
        let mut watches = self.watches.clone();

        // Lock the Map for multiple threads to aceess it
        let mut map = self.map.lock().unwrap();

        // Insert the direcctory in watcher list
        let wd = watches.add(
            path,
            WatchMask::MODIFY | WatchMask::CREATE | WatchMask::DELETE,
        )?;

        // insert the WatchDesciptor in the HashMap
        map.insert(wd, dir_path);

        Ok(())
    }

    pub fn remove_dir(&self, path: impl AsRef<Path>) -> io::Result<()> {
        let path = path.as_ref();

        // check if path is a dir
        if !path.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Path '{}' is not a valid directory", path.display()),
            ));
        }

        // lock the map for async operations
        let mut map = self.map.lock().unwrap();

        // find the watch descriptor of the given path by iterating map
        let wd = map
            .iter()
            .find(|(_, p)| p.as_path() == path)
            .map(|(wd, _)| wd.clone())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "path is not watched"))?;

        // remove the wd in map
        map.remove(&wd);

        // remove the wd in inptify watches
        self.watches.clone().remove(wd);
    }
}

pub struct InotifyWatcher {
    inotify: Inotify,
    map: WatchMap,
}

impl InotifyWatcher {
    pub fn new() -> io::Result<(Self, WatchHandler)> {
        let inotify = Inotify::init()?;
        let map: WatchMap = Arc::new(Mutex::new(HashMap::new()));

        let watch_handle = WatchHandler {
            watches: inotify.watches(),
            map: Arc::clone(&map),
        };

        let watcher = Self {
            inotify: inotify,
            map: map,
        };

        Ok((watcher, watch_handle))
    }

    pub async fn read_events(self, tx: mpsc::Sender<Box<RawEvent>>) -> io::Result<()> {
        let mut buffer = [0; 1024];
        let mut stream = self.inotify.into_event_stream(&mut buffer)?;

        while let Some(ev) = stream.next().await {
            let ev = ev?;
        }

        Ok(())
    }
}

fn extract_event(
    watches: &HashMap<WatchDescriptor, PathBuf>,
    e: &inotify::Event<&std::ffi::OsStr>,
) -> Option<Box<RawEvent>> {
    let kind = if e.mask.contains(EventMask::CREATE) {
        EventKind::Create
    } else if e.mask.contains(EventMask::DELETE) {
        EventKind::Delete
    } else if e.mask.contains(EventMask::MODIFY) {
        EventKind::Modify
    } else {
        EventKind::Other
    };

    let path = watches.get(&e.wd)?.join(e.name.as_ref()?);
    let is_dir = e.mask.contains(EventMask::ISDIR);
    let cookie = Some(e.cookie);

    Some(event::init_raw_event(path, kind, cookie, is_dir))
}
