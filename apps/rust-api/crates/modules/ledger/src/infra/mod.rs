//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582).

mod partitions;

pub use partitions::{PartitionReport, ensure_partitions};
