//! Local Linux manual-page discovery and ingestion types.
//!
//! Start with [`discovery::discover`] for the installed manuals or
//! [`discovery::discover_in`] for a controlled set of roots. Each [`ManPage`]
//! identifies a source whose metadata can be shared by several [`Chunk`]s.

pub mod discovery;
mod man;

pub use man::{Chunk, ManPage};
