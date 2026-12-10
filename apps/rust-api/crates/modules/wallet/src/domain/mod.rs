//! Entities and rules of the wallet module (no IO): withdrawal states (WAL-21), the address and
//! amount checks of a request (WAL-3, WAL-20, WAL-28), the whitelist (WAL-29) and the risk flags
//! that send a request to staff review (WAL-26), the HD deposit addresses (WAL-10) and the chain
//! watcher's deposits (WAL-11..13), and the signing path of a withdrawal (WAL-22, WAL-25), and sweeps with the hot
//! wallet limit (WAL-23, WAL-24, WAL-33, WAL-34), and the chain reconciliation (WAL-27, WAL-35).

mod address;
mod chain_watch;
mod deposit;
mod errors;
mod hd;
pub mod jobs;
mod recon;
mod registry;
mod signing;
mod sweep;
mod withdrawal;

pub use address::{checksum_address, parse_address};
pub use chain_watch::*;
pub use deposit::{DepositAsset, DepositNetwork, MemberDepositAddress};
pub use errors::*;
pub use hd::{DEPOSIT_NODE_DEPTH, DepositKeys, HARDENED, HdError};
pub use recon::*;
pub use registry::*;
pub use signing::*;
pub use sweep::*;
pub use withdrawal::*;
