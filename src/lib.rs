//! Discover, render and index installed Linux manual pages offline.
//!
//! Start with [`discovery::discover`] for the installed manuals or
//! [`discovery::discover_in`] for a controlled set of roots. Each [`ManPage`]
//! identifies a source whose metadata can be shared by several [`Chunk`]s.
//! Use [`render::render`] to format one discovered source. For text that has
//! already been formatted, [`normalize::normalize`] works entirely in memory.
//! Iterate over [`chunk::chunks`] to consume one passage at a time.
//! To write all discovered passages to a persistent Tantivy index, use
//! [`index::build`] with [`index::store::default_data_dir`] or a private directory.
//! Use [`search::search`] for ranked evidence from that index.

pub mod chunk;
pub mod discovery;
pub mod index;
mod man;
pub mod normalize;
pub mod render;
pub mod search;

pub use man::{Chunk, ManPage};
