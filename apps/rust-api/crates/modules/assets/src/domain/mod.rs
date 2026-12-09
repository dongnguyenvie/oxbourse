//! Entities and rules of the assets module (no IO): the registry of WAL-2.

use serde::{Deserialize, Serialize};

/// The job lane of the module's event listeners.
pub const LANE: &str = "assets";

/// One currency, whatever chains it lives on (WAL-2, WAL-3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub code: String,
    pub name: String,
    pub scale: i16,
    pub enabled: bool,
    pub networks: Vec<Network>,
}

/// One deployment of an asset on a chain; amounts are decimal strings (NUMERIC(39,0)).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Network {
    pub id: String,
    pub chain_id: i64,
    pub kind: String,
    pub contract_address: Option<String>,
    pub decimals: i16,
    pub min_deposit: String,
    pub min_withdraw: String,
    pub max_withdraw: Option<String>,
    pub withdraw_fee: String,
    pub confirmations: i32,
    pub deposit_enabled: bool,
    pub withdraw_enabled: bool,
}

impl Asset {
    /// The asset with its code, case sensitive (codes are upper case, `assets_code_format`).
    pub fn matches(&self, code: &str) -> bool {
        self.code == code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_code_exactly() {
        let a = Asset {
            id: "1".into(),
            code: "ETH".into(),
            name: "Ether".into(),
            scale: 18,
            enabled: true,
            networks: vec![],
        };
        assert!(a.matches("ETH"));
        assert!(!a.matches("eth"));
    }
}
