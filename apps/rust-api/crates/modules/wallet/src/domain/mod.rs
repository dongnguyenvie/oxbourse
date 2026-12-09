//! Entities and rules of the wallet module (no IO): withdrawal states (WAL-21), the address and
//! amount checks of a request (WAL-3, WAL-20, WAL-28), the whitelist (WAL-29) and the risk flags
//! that send a request to staff review (WAL-26), and the HD deposit addresses (WAL-10).

mod address;
mod deposit;
mod errors;
mod hd;
mod withdrawal;

pub use address::{checksum_address, parse_address};
pub use deposit::{DepositAsset, DepositNetwork, MemberDepositAddress};
pub use errors::*;
pub use hd::{DEPOSIT_NODE_DEPTH, DepositKeys, HARDENED, HdError};
pub use withdrawal::*;
