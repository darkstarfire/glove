//! Custom keyboards: the configuration kept inside a keyboard with a configurable firmware
//! (keys, layers, macros, keys with more than one use, lights and settings), read and changed over its USB configuration interface. The protocol is
//! described in `openspec/changes/custom-keyboards/design.md`.

pub mod boot;
pub mod definition;
pub mod descriptor;
pub mod extras;
pub mod keycodes;
pub mod legend;
pub mod lights;
pub mod profile;
pub mod protocol;
pub mod settings;
pub mod sim;
mod table;
pub mod transport;
pub mod uf2;
pub mod worker;

/// What can go wrong talking to a keyboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The system does not let this user open the configuration interface.
    NoAccess,
    /// The keyboard was taken out.
    Gone,
    /// No answer in time.
    Timeout,
    /// The keyboard answered something that makes no sense (why).
    Invalid(String),
    /// It has the interface, but not a configuration this program understands.
    NotCompatible,
    /// The keyboard did not take the change (what it has instead is what is shown).
    Rejected,
    /// The keyboard asks to be unlocked first.
    Locked,
    /// An unlock was started and not finished: the cable has to go out and in.
    Waiting,
    /// The user gave up.
    Cancelled,
    Io(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}
