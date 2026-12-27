//! Our own small reader and writer for ABC notation.
//!
//! The reader takes ordinary single-voice tunes, as found in folk collections, and the two-voice dialect that
//! YuE2 plans in. The writer only speaks that dialect.

mod read;
mod write;

pub use read::read;
pub use write::write_for_yue2;
