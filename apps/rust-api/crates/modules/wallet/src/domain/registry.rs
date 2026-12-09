//! The asset registry as the wallet reads it (WAL-2): the assets module owns `assets` and
//! `asset_networks`, and the wallet reaches them only through its `AssetRegistry` consumer trait
//! (ENG-567, ENG-583). These functions derive each view the wallet needs from that one read, with
//! the same filters and order the wallet's own queries used to apply.

use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::{
    AssetNetwork, DEFAULT_CONFIRMATIONS, DepositAsset, DepositNetwork, GasAsset, HotLimit,
    NetworkKind, ReconNetwork, SendNetwork, WatchNetwork,
};

/// One asset of the registry, values as the registry publishes them (amounts are decimal strings
/// of minor or chain units).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAsset {
    pub id: Uuid,
    pub code: String,
    pub scale: i16,
    pub enabled: bool,
    pub withdraw_daily_limit: Option<String>,
    pub withdraw_review_threshold: Option<String>,
    pub withdraw_dual_threshold: Option<String>,
    /// Ordered by chain id, then network id.
    pub networks: Vec<RegistryNetwork>,
}

/// One network of a registry asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryNetwork {
    pub id: Uuid,
    pub chain_id: i64,
    /// `native` or `erc20`.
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
    pub sweep_min: Option<String>,
    pub hot_wallet_max: Option<String>,
}

/// A registry value the wallet cannot use (an amount that does not parse, a scale out of range,
/// an unknown network kind): a bug or a bad row, never the member's fault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryError(String);

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "asset registry: {}", self.0)
    }
}

impl std::error::Error for RegistryError {}

impl From<RegistryError> for oxb_kernel_core::AppError {
    fn from(e: RegistryError) -> Self {
        Self::internal(e)
    }
}

/// A network of the chain whose unswept deposits are swept from `sweep_min` on (WAL-33).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepNetwork {
    pub network_id: Uuid,
    pub asset_id: Uuid,
    pub asset_code: String,
    pub scale: u8,
    pub decimals: u8,
    pub kind: NetworkKind,
    /// The contract as deposits record it, lowercase; empty for the native coin.
    pub token: String,
    /// Ledger minor units of the asset.
    pub sweep_min: Amount,
}

/// The registry, read once per use case run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registry(pub Vec<RegistryAsset>);

fn amount(text: &str) -> Result<Amount, RegistryError> {
    text.parse::<Amount>()
        .map_err(|_| RegistryError(format!("bad amount {text}")))
}

fn opt_amount(text: Option<&str>) -> Result<Option<Amount>, RegistryError> {
    text.map(amount).transpose()
}

fn small(v: i16) -> Result<u8, RegistryError> {
    u8::try_from(v).map_err(|_| RegistryError("scale or decimals out of range".to_owned()))
}

/// The network's kind; `lower` lowercases the contract (the watcher, sweeps and recon compare
/// lowercase addresses; the signing path sends the stored contract as is).
fn kind(n: &RegistryNetwork, lower: bool) -> Result<NetworkKind, RegistryError> {
    match (n.kind.as_str(), &n.contract_address) {
        ("native", _) => Ok(NetworkKind::Native),
        ("erc20", Some(contract)) => Ok(NetworkKind::Erc20 {
            contract: if lower {
                contract.to_lowercase()
            } else {
                contract.clone()
            },
        }),
        _ => Err(RegistryError("bad network kind".to_owned())),
    }
}

impl Registry {
    fn on_chain(&self, chain_id: i64) -> impl Iterator<Item = (&RegistryAsset, &RegistryNetwork)> {
        self.0.iter().flat_map(move |a| {
            a.networks
                .iter()
                .filter(move |n| n.chain_id == chain_id)
                .map(move |n| (a, n))
        })
    }

    /// The networks of `chain_id` ordered by network id.
    fn on_chain_by_id(&self, chain_id: i64) -> Vec<(&RegistryAsset, &RegistryNetwork)> {
        let mut v: Vec<_> = self.on_chain(chain_id).collect();
        v.sort_by_key(|(_, n)| n.id);
        v
    }

    /// The asset by code and its network on `chain_id`, with the asset's limits (WAL-28).
    ///
    /// # Errors
    /// A registry value out of range.
    pub fn asset_network(
        &self,
        code: &str,
        chain_id: i64,
    ) -> Result<Option<AssetNetwork>, RegistryError> {
        let Some((a, n)) = self.on_chain(chain_id).find(|(a, _)| a.code == code) else {
            return Ok(None);
        };
        Ok(Some(AssetNetwork {
            asset_id: a.id,
            network_id: n.id,
            code: a.code.clone(),
            scale: small(a.scale)?,
            asset_enabled: a.enabled,
            chain_id: n.chain_id,
            decimals: small(n.decimals)?,
            min_withdraw: amount(&n.min_withdraw)?,
            max_withdraw: opt_amount(n.max_withdraw.as_deref())?,
            withdraw_fee: amount(&n.withdraw_fee)?,
            withdraw_enabled: n.withdraw_enabled,
            daily_limit: opt_amount(a.withdraw_daily_limit.as_deref())?,
            review_threshold: opt_amount(a.withdraw_review_threshold.as_deref())?,
            dual_threshold: opt_amount(a.withdraw_dual_threshold.as_deref())?,
        }))
    }

    /// The asset by code with its networks ordered by chain, for `depositAddress`.
    ///
    /// # Errors
    /// A registry value out of range.
    pub fn deposit_asset(&self, code: &str) -> Result<Option<DepositAsset>, RegistryError> {
        let Some(a) = self.0.iter().find(|a| a.code == code) else {
            return Ok(None);
        };
        let mut networks = a
            .networks
            .iter()
            .map(|n| {
                Ok(DepositNetwork {
                    chain_id: n.chain_id,
                    kind: n.kind.clone(),
                    contract_address: n.contract_address.clone(),
                    decimals: small(n.decimals)?,
                    min_deposit: amount(&n.min_deposit)?,
                    confirmations: n.confirmations,
                    deposit_enabled: n.deposit_enabled,
                })
            })
            .collect::<Result<Vec<_>, RegistryError>>()?;
        networks.sort_by_key(|n| n.chain_id);
        Ok(Some(DepositAsset {
            asset_id: a.id,
            code: a.code.clone(),
            scale: small(a.scale)?,
            enabled: a.enabled,
            networks,
        }))
    }

    /// Whether a network of the registry runs on `chain_id`.
    pub fn chain_known(&self, chain_id: i64) -> bool {
        self.on_chain(chain_id).next().is_some()
    }

    /// The networks of `chain_id` as the watcher reads them (WAL-11).
    ///
    /// # Errors
    /// A registry value out of range.
    pub fn watch_networks(&self, chain_id: i64) -> Result<Vec<WatchNetwork>, RegistryError> {
        self.on_chain(chain_id)
            .map(|(a, n)| {
                Ok(WatchNetwork {
                    asset_id: a.id,
                    asset_code: a.code.clone(),
                    scale: small(a.scale)?,
                    decimals: small(n.decimals)?,
                    token: n.contract_address.as_deref().map(str::to_lowercase),
                    min_deposit: amount(&n.min_deposit)?,
                    confirmations: u64::try_from(n.confirmations)
                        .ok()
                        .filter(|c| *c > 0)
                        .unwrap_or(DEFAULT_CONFIRMATIONS),
                    watched: a.enabled && n.deposit_enabled,
                })
            })
            .collect()
    }

    /// The networks of `chain_id` ordered by id, for the reconciliation (WAL-27).
    ///
    /// # Errors
    /// A registry value out of range.
    pub fn recon_networks(&self, chain_id: i64) -> Result<Vec<ReconNetwork>, RegistryError> {
        self.on_chain_by_id(chain_id)
            .into_iter()
            .map(|(a, n)| {
                Ok(ReconNetwork {
                    network_id: n.id,
                    asset_id: a.id,
                    asset_code: a.code.clone(),
                    scale: small(a.scale)?,
                    decimals: small(n.decimals)?,
                    kind: kind(n, true)?,
                })
            })
            .collect()
    }

    /// What the signing path reads of network `network_id` (WAL-25).
    ///
    /// # Errors
    /// A registry value out of range.
    pub fn send_network(&self, network_id: Uuid) -> Result<Option<SendNetwork>, RegistryError> {
        let Some(n) = self
            .0
            .iter()
            .flat_map(|a| a.networks.iter())
            .find(|n| n.id == network_id)
        else {
            return Ok(None);
        };
        Ok(Some(SendNetwork {
            kind: kind(n, false)?,
            confirmations: u32::try_from(n.confirmations)
                .map_err(|_| RegistryError("negative confirmations".to_owned()))?,
        }))
    }

    /// The chain's coin: its native network with the lowest id (WAL-33).
    ///
    /// # Errors
    /// A registry value out of range.
    pub fn gas_asset(&self, chain_id: i64) -> Result<Option<GasAsset>, RegistryError> {
        self.on_chain_by_id(chain_id)
            .into_iter()
            .find(|(_, n)| n.kind == "native")
            .map(|(a, n)| {
                Ok(GasAsset {
                    network_id: n.id,
                    asset_id: a.id,
                    asset_code: a.code.clone(),
                    scale: small(a.scale)?,
                    decimals: small(n.decimals)?,
                })
            })
            .transpose()
    }

    /// The networks of `chain_id` with a hot wallet limit, ordered by id (WAL-34).
    ///
    /// # Errors
    /// A registry value out of range.
    pub fn hot_limits(&self, chain_id: i64) -> Result<Vec<HotLimit>, RegistryError> {
        self.on_chain_by_id(chain_id)
            .into_iter()
            .filter_map(|(a, n)| n.hot_wallet_max.as_deref().map(|max| (a, n, max)))
            .map(|(a, n, max)| {
                Ok(HotLimit {
                    network_id: n.id,
                    asset_id: a.id,
                    asset_code: a.code.clone(),
                    scale: small(a.scale)?,
                    decimals: small(n.decimals)?,
                    kind: kind(n, true)?,
                    hot_wallet_max: amount(max)?,
                })
            })
            .collect()
    }

    /// The networks of `chain_id` with a `sweep_min`, ordered by id (WAL-33).
    ///
    /// # Errors
    /// A registry value out of range.
    pub fn sweep_networks(&self, chain_id: i64) -> Result<Vec<SweepNetwork>, RegistryError> {
        self.on_chain_by_id(chain_id)
            .into_iter()
            .filter_map(|(a, n)| n.sweep_min.as_deref().map(|min| (a, n, min)))
            .map(|(a, n, min)| {
                Ok(SweepNetwork {
                    network_id: n.id,
                    asset_id: a.id,
                    asset_code: a.code.clone(),
                    scale: small(a.scale)?,
                    decimals: small(n.decimals)?,
                    kind: kind(n, true)?,
                    token: n.contract_address.as_deref().unwrap_or("").to_lowercase(),
                    sweep_min: amount(min)?,
                })
            })
            .collect()
    }
}
