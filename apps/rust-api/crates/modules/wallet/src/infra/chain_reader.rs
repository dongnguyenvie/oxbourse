//! [`ChainReader`] over `oxb_infra_chain` (WAL-1, WAL-11). The client connects on the first tick,
//! not at boot (`WalletModule::new` dials nothing), and verifies the node's chain id then.

use async_trait::async_trait;
use oxb_infra_chain::{Address, ChainClient, ChainConfig, ChainError, Hash, LogFilter};
use oxb_kernel_config::Chain;
use oxb_kernel_core::AppError;
use tokio::sync::OnceCell;

use crate::app::ChainReader;
use crate::domain::{ChainBlock, ChainTransfer};

/// The EVM node of `CHAIN_RPC_URL`; without one the watcher is off.
pub struct EvmChain {
    config: Option<ChainConfig>,
    client: OnceCell<ChainClient>,
}

impl EvmChain {
    /// Keeps the settings; connects on first use.
    pub fn new(chain: &Chain) -> Self {
        Self {
            config: chain.rpc_url.clone().map(|rpc_url| ChainConfig {
                rpc_url,
                chain_id: chain.chain_id,
                allow_mainnet: chain.allow_mainnet,
            }),
            client: OnceCell::new(),
        }
    }

    /// The verified chain id; `None` without `CHAIN_RPC_URL`.
    pub(super) async fn verified_chain_id(&self) -> Result<Option<u64>, AppError> {
        if self.config.is_none() {
            return Ok(None);
        }
        Ok(Some(self.client().await?.chain_id()))
    }

    pub(super) async fn client(&self) -> Result<&ChainClient, AppError> {
        let config = self
            .config
            .as_ref()
            .ok_or_else(|| AppError::internal("CHAIN_RPC_URL is not set"))?;
        self.client
            .get_or_try_init(|| async { ChainClient::connect(config).await.map_err(chain_err) })
            .await
    }
}

pub(super) fn chain_err(e: ChainError) -> AppError {
    AppError::internal(e)
}

#[async_trait]
impl ChainReader for EvmChain {
    async fn chain_id(&self) -> Result<Option<u64>, AppError> {
        self.verified_chain_id().await
    }

    async fn head(&self) -> Result<u64, AppError> {
        self.client().await?.block_number().await.map_err(chain_err)
    }

    async fn block(
        &self,
        number: u64,
        transfers: bool,
    ) -> Result<Option<(ChainBlock, Vec<ChainTransfer>)>, AppError> {
        let client = self.client().await?;
        if !transfers {
            return Ok(client
                .block(number)
                .await
                .map_err(chain_err)?
                .map(|b| (header(&b), Vec::new())));
        }
        let Some((b, txs)) = client
            .block_with_transfers(number)
            .await
            .map_err(chain_err)?
        else {
            return Ok(None);
        };
        let txs = txs
            .into_iter()
            .map(|t| ChainTransfer {
                token: None,
                from: t.from.to_hex(),
                to: t.to.to_hex(),
                value: t.value,
                block_number: t.block_number,
                block_hash: t.block_hash.to_hex(),
                tx_hash: t.tx_hash.to_hex(),
                log_index: None,
                position: None,
            })
            .collect();
        Ok(Some((header(&b), txs)))
    }

    async fn token_transfers(
        &self,
        token: &str,
        from: u64,
        to: u64,
    ) -> Result<Vec<ChainTransfer>, AppError> {
        let filter = LogFilter {
            from_block: from,
            to_block: to,
            token: Address::parse(token).map_err(chain_err)?,
            recipients: Vec::new(),
        };
        let logs = self
            .client()
            .await?
            .transfer_logs(&filter)
            .await
            .map_err(chain_err)?;
        Ok(logs
            .into_iter()
            .filter(|l| l.value > 0)
            .map(|l| ChainTransfer {
                token: Some(l.token.to_hex()),
                from: l.from.to_hex(),
                to: l.to.to_hex(),
                value: l.value,
                block_number: l.block_number,
                block_hash: l.block_hash.to_hex(),
                tx_hash: l.tx_hash.to_hex(),
                log_index: Some(l.log_index),
                position: None,
            })
            .collect())
    }

    async fn succeeded(&self, tx_hash: &str) -> Result<bool, AppError> {
        let hash = Hash::parse(tx_hash).map_err(chain_err)?;
        Ok(self
            .client()
            .await?
            .transaction_succeeded(&hash)
            .await
            .map_err(chain_err)?
            .unwrap_or(false))
    }
}

fn header(b: &oxb_infra_chain::Block) -> ChainBlock {
    ChainBlock {
        number: b.number,
        hash: b.hash.to_hex(),
        parent_hash: b.parent_hash.to_hex(),
    }
}
