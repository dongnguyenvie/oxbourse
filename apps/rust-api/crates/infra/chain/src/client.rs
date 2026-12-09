//! The wallet's read-only chain client.

use serde_json::{Value, json};

use crate::transport::{HttpTransport, RpcTransport};
use crate::types::{
    Address, Block, FeeQuote, Hash, LogFilter, NativeTransfer, Receipt, TransferLog,
};
use crate::{ChainError, hex};

/// Sepolia chain id (WAL-1).
pub const SEPOLIA_CHAIN_ID: u64 = 11_155_111;

/// `keccak256("Transfer(address,address,uint256)")`.
const TRANSFER_TOPIC: &str = "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";
/// Selector of `balanceOf(address)`.
const BALANCE_OF: [u8; 4] = [0x70, 0xa0, 0x82, 0x31];

/// Client settings.
#[derive(Clone, Debug)]
pub struct ChainConfig {
    /// `CHAIN_RPC_URL`.
    pub rpc_url: String,
    /// Chain id the deployment expects; anything but Sepolia needs `allow_mainnet` and the
    /// `mainnet` build feature (WAL-1).
    pub chain_id: u64,
    /// `WALLET_ALLOW_MAINNET`.
    pub allow_mainnet: bool,
}

/// Refuses every chain id but Sepolia unless `WALLET_ALLOW_MAINNET=true` **and** the `mainnet`
/// build feature are both set (WAL-1).
pub fn check_chain_id(chain_id: u64, allow_mainnet: bool) -> Result<(), ChainError> {
    if chain_id == SEPOLIA_CHAIN_ID {
        return Ok(());
    }
    if allow_mainnet && cfg!(feature = "mainnet") {
        return Ok(());
    }
    if allow_mainnet {
        return Err(ChainError::MainnetNotAllowed);
    }
    Err(ChainError::WrongChain {
        actual: chain_id,
        expected: SEPOLIA_CHAIN_ID,
    })
}

/// Reads blocks, logs and balances from one EVM node, bound to one verified chain id.
pub struct ChainClient<T: RpcTransport = HttpTransport> {
    transport: T,
    chain_id: u64,
}

impl ChainClient<HttpTransport> {
    /// Connects over HTTP and verifies the node's chain id (WAL-1).
    pub async fn connect(config: &ChainConfig) -> Result<Self, ChainError> {
        Self::with_transport(HttpTransport::new(&config.rpc_url)?, config).await
    }
}

impl<T: RpcTransport> ChainClient<T> {
    /// Builds a client on any transport; the guard runs before it is returned, so a client that
    /// exists is on an allowed chain.
    pub async fn with_transport(transport: T, config: &ChainConfig) -> Result<Self, ChainError> {
        check_chain_id(config.chain_id, config.allow_mainnet)?;
        let actual = hex::quantity(str_of(&transport.call("eth_chainId", json!([])).await?)?)?;
        if actual != config.chain_id {
            return Err(ChainError::WrongChain {
                actual,
                expected: config.chain_id,
            });
        }
        Ok(Self {
            transport,
            chain_id: actual,
        })
    }

    /// The verified chain id.
    pub fn chain_id(&self) -> u64 {
        self.chain_id
    }

    /// Height of the chain head.
    pub async fn block_number(&self) -> Result<u64, ChainError> {
        let v = self.transport.call("eth_blockNumber", json!([])).await?;
        hex::quantity(str_of(&v)?)
    }

    /// Header of block `number`, `None` when the node does not have it.
    pub async fn block(&self, number: u64) -> Result<Option<Block>, ChainError> {
        let v = self
            .transport
            .call(
                "eth_getBlockByNumber",
                json!([format!("0x{number:x}"), false]),
            )
            .await?;
        if v.is_null() {
            return Ok(None);
        }
        Ok(Some(Block {
            number: hex::quantity(field(&v, "number")?)?,
            hash: Hash::parse(field(&v, "hash")?)?,
            parent_hash: Hash::parse(field(&v, "parentHash")?)?,
            timestamp: hex::quantity(field(&v, "timestamp")?)?,
        }))
    }

    /// Header of block `number` and its native-coin value transfers (transactions with a
    /// recipient and a value above zero), `None` when the node does not have it. Contract
    /// creations and zero-value calls are skipped; a reverted transaction is still listed (check
    /// [`Self::transaction_succeeded`]).
    pub async fn block_with_transfers(
        &self,
        number: u64,
    ) -> Result<Option<(Block, Vec<NativeTransfer>)>, ChainError> {
        let v = self
            .transport
            .call(
                "eth_getBlockByNumber",
                json!([format!("0x{number:x}"), true]),
            )
            .await?;
        if v.is_null() {
            return Ok(None);
        }
        let block = Block {
            number: hex::quantity(field(&v, "number")?)?,
            hash: Hash::parse(field(&v, "hash")?)?,
            parent_hash: Hash::parse(field(&v, "parentHash")?)?,
            timestamp: hex::quantity(field(&v, "timestamp")?)?,
        };
        let txs = v
            .get("transactions")
            .and_then(Value::as_array)
            .ok_or_else(|| ChainError::Malformed("block without transactions".into()))?;
        let mut out = Vec::new();
        for tx in txs {
            let Some(to) = tx.get("to").and_then(Value::as_str) else {
                continue;
            };
            let value = hex::amount(&hex::decode(&even(field(tx, "value")?))?)?;
            if value == 0 {
                continue;
            }
            out.push(NativeTransfer {
                from: Address::parse(field(tx, "from")?)?,
                to: Address::parse(to)?,
                value,
                block_number: block.number,
                block_hash: block.hash,
                tx_hash: Hash::parse(field(tx, "hash")?)?,
            });
        }
        Ok(Some((block, out)))
    }

    /// Whether a mined transaction succeeded (receipt `status` 1); `None` when the node has no
    /// receipt for it.
    pub async fn transaction_succeeded(&self, tx_hash: &Hash) -> Result<Option<bool>, ChainError> {
        let v = self
            .transport
            .call("eth_getTransactionReceipt", json!([tx_hash.to_hex()]))
            .await?;
        if v.is_null() {
            return Ok(None);
        }
        Ok(Some(hex::quantity(field(&v, "status")?)? == 1))
    }

    /// The receipt of a mined transaction (block and status); `None` while it is not mined.
    pub async fn receipt(&self, tx_hash: &Hash) -> Result<Option<Receipt>, ChainError> {
        let v = self
            .transport
            .call("eth_getTransactionReceipt", json!([tx_hash.to_hex()]))
            .await?;
        if v.is_null() {
            return Ok(None);
        }
        Ok(Some(Receipt {
            tx_hash: *tx_hash,
            block_number: hex::quantity(field(&v, "blockNumber")?)?,
            block_hash: Hash::parse(field(&v, "blockHash")?)?,
            success: hex::quantity(field(&v, "status")?)? == 1,
            gas_used: hex::quantity(field(&v, "gasUsed")?)?,
            effective_gas_price: match v.get("effectiveGasPrice").and_then(Value::as_str) {
                Some(p) => Some(hex::amount(&hex::decode(&even(p))?)?),
                None => None,
            },
        }))
    }

    /// The nonce of the next transaction of `address`: mined transactions only, or with the ones
    /// the node holds in its pool when `pending`.
    pub async fn transaction_count(
        &self,
        address: &Address,
        pending: bool,
    ) -> Result<u64, ChainError> {
        let tag = if pending { "pending" } else { "latest" };
        let v = self
            .transport
            .call("eth_getTransactionCount", json!([address.to_hex(), tag]))
            .await?;
        hex::quantity(str_of(&v)?)
    }

    /// What an EIP-1559 transaction pays now: the head's base fee and the node's suggested tip,
    /// wei per gas.
    pub async fn fees(&self) -> Result<FeeQuote, ChainError> {
        let head = self
            .transport
            .call("eth_getBlockByNumber", json!(["latest", false]))
            .await?;
        if head.is_null() {
            return Err(ChainError::Malformed("no latest block".into()));
        }
        let base_fee = hex::amount(&hex::decode(&even(field(&head, "baseFeePerGas")?))?)?;
        let tip = self
            .transport
            .call("eth_maxPriorityFeePerGas", json!([]))
            .await?;
        Ok(FeeQuote {
            base_fee_per_gas: base_fee,
            max_priority_fee_per_gas: hex::amount(&hex::decode(&even(str_of(&tip)?))?)?,
        })
    }

    /// The gas a call from `from` would use at the head (`eth_estimateGas`).
    pub async fn estimate_gas(
        &self,
        from: &Address,
        to: &Address,
        value: u128,
        data: &[u8],
    ) -> Result<u64, ChainError> {
        let v = self
            .transport
            .call(
                "eth_estimateGas",
                json!([{
                    "from": from.to_hex(),
                    "to": to.to_hex(),
                    "value": format!("0x{value:x}"),
                    "data": hex::encode(data),
                }]),
            )
            .await?;
        hex::quantity(str_of(&v)?)
    }

    /// Sends a transaction signed elsewhere (`eth_sendRawTransaction`, the signer of WAL-30) and
    /// returns its hash. A node that already holds it answers with an error
    /// [`ChainError::is_known_transaction`] recognises: the same bytes sent twice are one
    /// transaction (WAL-25).
    pub async fn send_raw_transaction(&self, raw: &[u8]) -> Result<Hash, ChainError> {
        let v = self
            .transport
            .call("eth_sendRawTransaction", json!([hex::encode(raw)]))
            .await?;
        Hash::parse(str_of(&v)?)
    }

    /// Native balance in wei at the chain head.
    pub async fn native_balance(&self, address: &Address) -> Result<u128, ChainError> {
        let v = self
            .transport
            .call("eth_getBalance", json!([address.to_hex(), "latest"]))
            .await?;
        hex::amount(&hex::decode(&even(str_of(&v)?))?)
    }

    /// ERC-20 `balanceOf(holder)` of `token` at the chain head.
    pub async fn erc20_balance(
        &self,
        token: &Address,
        holder: &Address,
    ) -> Result<u128, ChainError> {
        let mut data = BALANCE_OF.to_vec();
        data.extend_from_slice(&[0u8; 12]);
        data.extend_from_slice(&holder.0);
        let v = self
            .transport
            .call(
                "eth_call",
                json!([{ "to": token.to_hex(), "data": hex::encode(&data) }, "latest"]),
            )
            .await?;
        hex::amount(&hex::decode(str_of(&v)?)?)
    }

    /// ERC-20 `Transfer` logs of one token in a block range, decoded; logs that are not a plain
    /// three-topic transfer (for example ERC-721) are skipped.
    pub async fn transfer_logs(&self, filter: &LogFilter) -> Result<Vec<TransferLog>, ChainError> {
        let mut topics = vec![json!(TRANSFER_TOPIC), Value::Null];
        if !filter.recipients.is_empty() {
            let to: Vec<String> = filter
                .recipients
                .iter()
                .map(|a| format!("0x{:0>64}", &a.to_hex()[2..]))
                .collect();
            topics.push(json!(to));
        }
        let v = self
            .transport
            .call(
                "eth_getLogs",
                json!([{
                    "fromBlock": format!("0x{:x}", filter.from_block),
                    "toBlock": format!("0x{:x}", filter.to_block),
                    "address": filter.token.to_hex(),
                    "topics": topics,
                }]),
            )
            .await?;
        let logs = v
            .as_array()
            .ok_or_else(|| ChainError::Malformed("logs is not an array".into()))?;
        let mut out = Vec::with_capacity(logs.len());
        for log in logs {
            if log.get("removed").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let topics = log
                .get("topics")
                .and_then(Value::as_array)
                .ok_or_else(|| ChainError::Malformed("log without topics".into()))?;
            if topics.len() != 3 {
                continue;
            }
            let topic_addr = |i: usize| -> Result<Address, ChainError> {
                let t: [u8; 32] = hex::decode_fixed(str_of(&topics[i])?)?;
                let mut a = [0u8; 20];
                a.copy_from_slice(&t[12..]);
                Ok(Address(a))
            };
            out.push(TransferLog {
                token: Address::parse(field(log, "address")?)?,
                from: topic_addr(1)?,
                to: topic_addr(2)?,
                value: hex::amount(&hex::decode(field(log, "data")?)?)?,
                block_number: hex::quantity(field(log, "blockNumber")?)?,
                block_hash: Hash::parse(field(log, "blockHash")?)?,
                tx_hash: Hash::parse(field(log, "transactionHash")?)?,
                log_index: hex::quantity(field(log, "logIndex")?)?,
            });
        }
        Ok(out)
    }
}

fn str_of(v: &Value) -> Result<&str, ChainError> {
    v.as_str()
        .ok_or_else(|| ChainError::Malformed(format!("expected a string, got {v}")))
}

fn field<'a>(v: &'a Value, name: &str) -> Result<&'a str, ChainError> {
    str_of(
        v.get(name)
            .ok_or_else(|| ChainError::Malformed(format!("missing `{name}`")))?,
    )
}

/// Pads a quantity (`0x1`) to whole bytes (`0x01`).
fn even(s: &str) -> String {
    match s.strip_prefix("0x") {
        Some(b) if b.len() % 2 == 1 => format!("0x0{b}"),
        _ => s.to_owned(),
    }
}
