use inotify::{EventMask, Inotify, StreamExt, WatchDescriptor, WatchMask, Watches};
use std::collections::HashMap;
use std::io;
use std::io::ErrorKind::NotFound;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::{error, info};
use watcherd_core::event::{self, EventKind, RawEvent};
use watcherd_core::ignore::IgnoreMatcher;

use crate::recursive::walk_dir;

type WatchMap = Arc<Mutex<HashMap<WatchDescriptor, WatchEntry>>>;
type WatchPath = Mutex<HashMap<PathBuf, WatchDescriptor>>;
type Globs = Mutex<HashMap<PathBuf, IgnoreMatcher>>;

#[derive(Debug)]
pub struct WatchEntry {
    path: PathBuf,
    ref_count: usize,
}

impl WatchEntry {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path: path,
            ref_count: 0,
        }
    }
}

// #[derive(Clone)]
pub struct WatchHandler {
    watches: Watches,
    map_wd: WatchMap,
    map_path: WatchPath,
    globs: Globs,
}

impl WatchHandler {
    // !TODO : handle moved cases especially make sure the ref_count satys consistent with the move
    // we can updtae the watch but need to handle ref_count
    fn update_glob(&mut self, path: PathBuf) -> io::Result<()> {
        let mut matcher = IgnoreMatcher::new();
        matcher.parse_ignore(&path)?;
        {
            let mut globs = self.globs.lock().unwrap();
            globs.insert(path, matcher);
        }
        Ok(())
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
        self.update_glob(dir_path.clone())?;
        let ls = walk_dir(path)?;
        // clones the watches of Arc i.e  holds a refernce to watcher since Arc is a smart pointer
        let mut watches = self.watches.clone();

        // Lock the Map for multiple threads to aceess it
        let mut map_wd = self.map_wd.lock().unwrap();
        let map_path = self.map_path.lock().unwrap();
        let globs = self.globs.lock().unwrap();
        let glob = globs.get(&dir_path).unwrap();

        for dir in ls {
            info!("Added dir : {}", dir.display());
            if glob.exists(&dir) {
                continue;
            }
            if map_path.contains_key(&dir) {
                let wd = map_path
                    .get(&dir)
                    .ok_or_else(|| io::Error::new(NotFound, "path not found"))?
                    .clone();
                map_wd.entry(wd).and_modify(|e| {
                    e.ref_count += 1;
                });
            } else {
                // insert the WatchDesciptor in the HashMap
                let wd = watches.add(
                    &dir,
                    WatchMask::MODIFY | WatchMask::CREATE | WatchMask::DELETE,
                )?;
                let entry = WatchEntry::new(dir);
                // Insert the direcctory in watcher list
                map_wd.insert(wd, entry);
            }
        }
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
        let mut map_wd = self.map_wd.lock().unwrap();
        let mut map_path = self.map_path.lock().unwrap();

        let wd = map_path
            .get(path)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("No watch registered for '{}'", path.display()),
                )
            })?
            .clone();

        let entry = map_wd.get_mut(&wd).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("No watch descriptor found for '{}'", path.display()),
            )
        })?;

        if entry.ref_count > 1 {
            entry.ref_count -= 1;
            return Ok(());
        }

        // Last reference: remove the kernel watch.
        self.watches.clone().remove(wd.clone())?;

        // Remove both indexes only after kernel removal succeeds.
        map_wd.remove(&wd);
        map_path.remove(path);
        Ok(())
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
            map_wd: Arc::clone(&map),
            map_path: Mutex::new(HashMap::new()),
            globs: Mutex::new(HashMap::new()),
        };

        let watcher = Self {
            inotify: inotify,
            map: map,
        };

        Ok((watcher, watch_handle))
    }

    pub async fn read_events(
        self,
        tx: mpsc::Sender<Box<RawEvent>>,
        token: CancellationToken,
    ) -> io::Result<()> {
        let Self { inotify, map } = self;

        let mut buffer = [0; 1024];
        let mut stream = inotify.into_event_stream(&mut buffer)?;
        info!("About to read events");
        loop {
            tokio::select! {
                _ = token.cancelled() => {
                    tracing::info!("Event producer shutting down");
                    break;
                }

                ev = stream.next() => {
                info!("Events received");
                    match ev {
                        Some(Ok(ev)) => {
                            if ev.mask.contains(EventMask::IGNORED) {
                                map.lock().unwrap().remove(&ev.wd);
                                continue;
                            }

                            if ev.mask.contains(EventMask::Q_OVERFLOW) {
                                tracing::warn!("Inotify queue overflow!");
                                continue;
                            }

                            let raw = {
                                let map = map.lock().unwrap();
                                extract_event(&map, &ev)
                            };

                            if let Some(raw) = raw {
                              info!("Processing event");

                                tokio::select! {
                                    _ = token.cancelled() => {
                                        tracing::info!("Event producer shutting down");
                                        break;
                                    }
                                    result = tx.send(raw) => {
                                        if result.is_err() {
                                            break;
                                        }
                                    }
                                }
                            }
                        }

                        Some(Err(e)) => {
                            error!(error = %e, "Stream error");
                            return Err(e);
                        }
                        None => break,
                    }
                }
            }
        }
        Ok(())
    }
}
fn extract_event(
    watches: &HashMap<WatchDescriptor, WatchEntry>,
    e: &inotify::Event<std::ffi::OsString>,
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
    let entry = watches.get(&e.wd)?;
    let path = entry.path.join(e.name.as_ref()?);
    let is_dir = e.mask.contains(EventMask::ISDIR);
    let cookie = Some(e.cookie);

    Some(event::init_raw_event(path, kind, cookie, is_dir))
}
