//! Without PipeWire (FreeBSD) there is no picture to give: `AvailableSourceTypes` is 0 and
//! nothing gets here.

use crate::screen::{Place, Source};

pub struct Cast;

impl Cast {
    pub fn start(_source: Source, _cursor: bool, _ended: impl FnOnce() + Send + 'static) -> (Self, async_channel::Receiver<(u32, Place)>) {
        // The channel is born closed: the portal answers that it failed.
        (Self, async_channel::bounded(1).1)
    }
}
