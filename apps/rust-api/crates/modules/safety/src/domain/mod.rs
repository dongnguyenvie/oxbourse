//! Entities and rules of the safety module (no IO): blocks, reports, flags, the evidence documents,
//! limits and refusals.

pub mod constants;
pub mod errors;
pub mod evidence;
pub mod rows;

pub use rows::{Block, Report, ReportSnapshot, UserFlag};
