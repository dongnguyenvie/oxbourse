//! Entities and rules of the wallet module (no IO): withdrawal states (WAL-21), the address and
//! amount checks of a request (WAL-3, WAL-20, WAL-28), the whitelist (WAL-29) and the risk flags
//! that send a request to staff review (WAL-26).

mod address;
mod errors;
mod withdrawal;

pub use address::{checksum_address, parse_address};
pub use errors::*;
pub use withdrawal::*;
