//! Without PipeWire (FreeBSD): only what the answer of the portal is made of.

pub struct Place {
    pub at: (i32, i32),
    pub size: (i32, i32),
}

/// What the person chose to show.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub enum Source {
    /// A monitor, by the name of its connector.
    Monitor(String),
    /// A new one that only the app sees, with this many pixels.
    Virtual(u32, u32),
}
