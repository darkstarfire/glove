//! The PDF side of the viewer: a book to study on. `engine` owns the document (in its own
//! thread), `model` is what the window knows about it, `reader` is the window.

pub mod engine;
mod ffi;
mod marks;
pub mod lookup;
pub mod model;
pub mod reader;
pub mod store;
pub mod study;
