//! Local Linux manual-page discovery and ingestion types.
//!
//! Start with [`discovery::discover`] for the installed manuals or
//! [`discovery::discover_in`] for a controlled set of roots. Each [`ManPage`]
//! identifies a source whose metadata can be shared by several [`Chunk`]s.
//! Use [`render::render`] to format one discovered source. For text that has
//! already been formatted, [`normalize::normalize`] works entirely in memory.
//! Iterate over [`chunk::chunks`] to consume one passage at a time.

pub mod chunk;
pub mod discovery;
mod man;
pub mod normalize;
pub mod render;

pub use man::{Chunk, ManPage};
