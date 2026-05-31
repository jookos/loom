//! loom-core: data model, storage, and git integration for Loom.
//!
//! v0.0.1 surface is deliberately tiny. Stable APIs will emerge as the
//! anchoring layer is added in v0.1.

pub mod record;
pub mod repo;
pub mod store;

pub use record::{Confidence, Record, RecordKind};
pub use store::JsonStore;
