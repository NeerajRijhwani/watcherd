use crate::event::RawEvent;
use std::io;

pub trait EventSource {
    fn next_event(&mut self) -> io::Result<Option<RawEvent>>;
}
