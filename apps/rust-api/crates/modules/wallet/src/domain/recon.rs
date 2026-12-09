//! Chain reconciliation (WAL-27, WAL-35): what the chain holds against what the ledger owes, in
//! integer ledger minor units.

use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::NetworkKind;

/// A network of the chain the reconciliation covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconNetwork {
    pub network_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub scale: u8,
    pub decimals: u8,
    pub kind: NetworkKind,
}

/// The signed drift `on_chain − liabilities` in minor units; `None` on overflow.
pub fn chain_drift(on_chain: Amount, liabilities: Amount) -> Option<Amount> {
    on_chain.checked_sub(liabilities).ok()
}

/// Whether a drift is above the tolerance in either direction (WAL-27).
pub fn drift_exceeds(drift: Amount, tolerance: u64) -> bool {
    drift.minor().unsigned_abs() > u128::from(tolerance)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drift_is_signed_and_tolerance_is_inclusive() {
        let d = chain_drift(Amount::from_minor(90), Amount::from_minor(100)).unwrap();
        assert_eq!(d.minor(), -10);
        assert!(!drift_exceeds(d, 10));
        assert!(drift_exceeds(d, 9));
        assert!(!drift_exceeds(Amount::from_minor(0), 0));
        assert!(drift_exceeds(Amount::from_minor(1), 0));
    }
}
