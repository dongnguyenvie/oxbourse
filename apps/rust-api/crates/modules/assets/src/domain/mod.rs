//! Entities and rules of the assets module (no IO): the registry of WAL-2.

pub mod errors;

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
    /// Member withdrawals of the asset per rolling 24 h, minor units, if limited (WAL-28).
    #[serde(default)]
    pub withdraw_daily_limit: Option<String>,
    /// From this amount a withdrawal waits for staff review (WAL-28).
    #[serde(default)]
    pub withdraw_review_threshold: Option<String>,
    /// From this amount a withdrawal needs two approvers (WAL-28).
    #[serde(default)]
    pub withdraw_dual_threshold: Option<String>,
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
    /// Unswept deposits of an address from which they are swept, chain units (WAL-33).
    #[serde(default)]
    pub sweep_min: Option<String>,
    /// Hot wallet balance above which staff are alerted, chain units (WAL-34).
    #[serde(default)]
    pub hot_wallet_max: Option<String>,
}

impl Asset {
    /// The asset with its code, case sensitive (codes are upper case, `assets_code_format`).
    pub fn matches(&self, code: &str) -> bool {
        self.code == code
    }
}

/// The most confirmations a network can ask for (WAL-11): the wallet's reorg window of 64 blocks
/// (WAL-12), so a deposit is credited while its block is still checked for reorgs.
pub const MAX_CONFIRMATIONS: i32 = 64;

/// Audit entity of an asset (XAD-12).
pub const AUDIT_ENTITY_ASSET: &str = "Asset";
/// Audit entity of an asset network (XAD-12).
pub const AUDIT_ENTITY_NETWORK: &str = "AssetNetwork";
/// Audit action: asset added.
pub const AUDIT_ACTION_ASSET_CREATE: &str = "asset.create";
/// Audit action: asset edited or enabled / disabled.
pub const AUDIT_ACTION_ASSET_UPDATE: &str = "asset.update";
/// Audit action: network added.
pub const AUDIT_ACTION_NETWORK_CREATE: &str = "asset_network.create";
/// Audit action: network edited or enabled / disabled.
pub const AUDIT_ACTION_NETWORK_UPDATE: &str = "asset_network.update";

/// A new asset (XAD-12); `scale` is fixed at creation (WAL-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAsset {
    pub code: String,
    pub name: String,
    pub scale: i16,
}

/// A new network of an asset; both enable flags start off and staff turn them on (WAL-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNetwork {
    pub chain_id: i64,
    pub kind: String,
    pub contract_address: Option<String>,
    pub decimals: i16,
    pub min_deposit: String,
    pub min_withdraw: String,
    pub max_withdraw: Option<String>,
    pub withdraw_fee: String,
    pub confirmations: i32,
}

/// Changes to an asset; `None` leaves a field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AssetChanges {
    pub name: Option<String>,
    pub enabled: Option<bool>,
}

/// Changes to a network; `None` leaves a field as it is, `max_withdraw` `Some(None)` clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NetworkChanges {
    pub min_deposit: Option<String>,
    pub min_withdraw: Option<String>,
    pub max_withdraw: Option<Option<String>>,
    pub withdraw_fee: Option<String>,
    pub confirmations: Option<i32>,
    pub deposit_enabled: Option<bool>,
    pub withdraw_enabled: Option<bool>,
}

/// A refused field: its location and message.
pub type Invalid = (&'static str, &'static str);

/// `^[A-Z0-9]{2,12}$` (`assets_code_format`).
pub fn is_code(code: &str) -> bool {
    (2..=12).contains(&code.len())
        && code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// A non-negative integer in decimal digits that fits `NUMERIC(39, 0)`.
pub fn is_amount(s: &str) -> bool {
    (1..=39).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

/// `^0x[0-9a-f]{40}$` (`asset_networks_contract`).
pub fn is_address(s: &str) -> bool {
    s.len() == 42
        && s.starts_with("0x")
        && s[2..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn name_ok(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 64
}

impl NewAsset {
    /// The refused fields, empty when the asset is valid.
    pub fn invalid(&self) -> Vec<Invalid> {
        let mut out = vec![];
        if !is_code(&self.code) {
            out.push(("body.code", "expected 2..12 upper-case letters or digits"));
        }
        if !name_ok(&self.name) {
            out.push(("body.name", "expected 1..64 characters"));
        }
        if !(0..=36).contains(&self.scale) {
            out.push(("body.scale", "expected 0..36"));
        }
        out
    }
}

impl AssetChanges {
    /// The refused fields, empty when the changes are valid.
    pub fn invalid(&self) -> Vec<Invalid> {
        match &self.name {
            Some(n) if !name_ok(n) => vec![("body.name", "expected 1..64 characters")],
            _ => vec![],
        }
    }
}

impl NewNetwork {
    /// The refused fields, empty when the network is valid.
    pub fn invalid(&self) -> Vec<Invalid> {
        let mut out = vec![];
        if self.chain_id <= 0 {
            out.push(("body.chainId", "expected a positive chain id"));
        }
        match (self.kind.as_str(), &self.contract_address) {
            ("native", None) => {}
            ("native", Some(_)) => out.push(("body.contractAddress", "a native coin has none")),
            ("erc20", Some(a)) if is_address(a) => {}
            ("erc20", _) => out.push(("body.contractAddress", "expected a lower-case 0x address")),
            _ => out.push(("body.kind", "expected native or erc20")),
        }
        if !(0..=36).contains(&self.decimals) {
            out.push(("body.decimals", "expected 0..36"));
        }
        for (loc, v) in [
            ("body.minDeposit", &self.min_deposit),
            ("body.minWithdraw", &self.min_withdraw),
            ("body.withdrawFee", &self.withdraw_fee),
        ] {
            if !is_amount(v) {
                out.push((loc, "expected digits, at most 39"));
            }
        }
        if self.max_withdraw.as_deref().is_some_and(|v| !is_amount(v)) {
            out.push(("body.maxWithdraw", "expected digits, at most 39"));
        }
        if !(0..=MAX_CONFIRMATIONS).contains(&self.confirmations) {
            out.push(("body.confirmations", "expected 0..64"));
        }
        out
    }
}

impl NetworkChanges {
    /// The refused fields, empty when the changes are valid.
    pub fn invalid(&self) -> Vec<Invalid> {
        let mut out = vec![];
        for (loc, v) in [
            ("body.minDeposit", &self.min_deposit),
            ("body.minWithdraw", &self.min_withdraw),
            ("body.withdrawFee", &self.withdraw_fee),
        ] {
            if v.as_deref().is_some_and(|v| !is_amount(v)) {
                out.push((loc, "expected digits, at most 39"));
            }
        }
        if let Some(Some(v)) = &self.max_withdraw
            && !is_amount(v)
        {
            out.push(("body.maxWithdraw", "expected digits, at most 39"));
        }
        if self
            .confirmations
            .is_some_and(|c| !(0..=MAX_CONFIRMATIONS).contains(&c))
        {
            out.push(("body.confirmations", "expected 0..64"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_inputs() {
        assert!(is_code("USDT") && !is_code("usdt") && !is_code("A"));
        assert!(is_amount("0") && !is_amount("-1") && !is_amount("1.5") && !is_amount(""));
        assert!(is_address(&format!("0x{}", "ab".repeat(20))));
        assert!(!is_address(&format!("0x{}", "AB".repeat(20))));
        let mut n = NewNetwork {
            chain_id: 11155111,
            kind: "erc20".into(),
            contract_address: Some(format!("0x{}", "0a".repeat(20))),
            decimals: 6,
            min_deposit: "1".into(),
            min_withdraw: "1".into(),
            max_withdraw: None,
            withdraw_fee: "0".into(),
            confirmations: 12,
        };
        assert!(n.invalid().is_empty());
        n.kind = "native".into();
        assert_eq!(n.invalid().len(), 1);
    }

    #[test]
    fn confirmations_stop_at_the_reorg_window() {
        let mut n = NewNetwork {
            chain_id: 11155111,
            kind: "native".into(),
            contract_address: None,
            decimals: 18,
            min_deposit: "1".into(),
            min_withdraw: "1".into(),
            max_withdraw: None,
            withdraw_fee: "0".into(),
            confirmations: 64,
        };
        assert!(n.invalid().is_empty());
        n.confirmations = 65;
        assert_eq!(n.invalid(), vec![("body.confirmations", "expected 0..64")]);
        let changes = |c| NetworkChanges {
            confirmations: Some(c),
            ..NetworkChanges::default()
        };
        assert!(changes(64).invalid().is_empty());
        assert_eq!(changes(10_000).invalid().len(), 1);
    }

    #[test]
    fn matches_code_exactly() {
        let a = Asset {
            id: "1".into(),
            code: "ETH".into(),
            name: "Ether".into(),
            scale: 18,
            enabled: true,
            withdraw_daily_limit: None,
            withdraw_review_threshold: None,
            withdraw_dual_threshold: None,
            networks: vec![],
        };
        assert!(a.matches("ETH"));
        assert!(!a.matches("eth"));
    }
}
