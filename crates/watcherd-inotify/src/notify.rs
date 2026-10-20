use inotify::{EventMask, Inotify, StreamExt, WatchDescriptor, WatchMask, Watches};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing::{error, info};
use watcherd_core::event::{self, EventKind, RawEvent};

use crate::recursive::walk_dir;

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
        let ls = walk_dir(path)?;
        // clones the watches of Arc i.e  holds a refernce to watcher since Arc is a smart pointer
        let mut watches = self.watches.clone();

        // Lock the Map for multiple threads to aceess it
        let mut map = self.map.lock().unwrap();
        for dir in ls {
            info!("Path Added:{}", dir.display());
            let wd = watches.add(
                &dir,
                WatchMask::MODIFY | WatchMask::CREATE | WatchMask::DELETE,
            )?;

            // insert the WatchDesciptor in the HashMap
            map.insert(wd, dir);
            // Insert the direcctory in watcher list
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
        self.watches.clone().remove(wd)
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
    watches: &HashMap<WatchDescriptor, PathBuf>,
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

    let path = watches.get(&e.wd)?.join(e.name.as_ref()?);
    let is_dir = e.mask.contains(EventMask::ISDIR);
    let cookie = Some(e.cookie);

    Some(event::init_raw_event(path, kind, cookie, is_dir))
}
