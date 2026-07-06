use alloy::{
    primitives::{Address, U256},
    providers::ProviderBuilder,
    sol,
};
use anyhow::Result;
use std::collections::HashMap;
use std::str::FromStr;
use tokio::sync::mpsc;
use tracing::{error, info};

use crate::types::{ValidatorSignature, TransferId, LockEvent, BurnEvent};

sol! {
    #[allow(missing_docs)]
    #[sol(rpc)]
    contract Bridge {
        function mintTokens(
            bytes32 transferId,
            address originalToken,
            uint256 sourceChainId,
            address recipient,
            uint256 amount,
            bytes[] calldata signatures
        ) external;

        function unlockTokens(
            bytes32 transferId,
            address token,
            address recipient,
            uint256 amount,
            bytes[] calldata signatures
        ) external;
    }
}

pub struct SignatureAggregator {
    threshold: usize,
    #[allow(dead_code)]
    validators: Vec<String>,
    mint_sigs: HashMap<TransferId, Vec<ValidatorSignature>>,
    unlock_sigs: HashMap<TransferId, Vec<ValidatorSignature>>,
}

impl SignatureAggregator {
    pub fn new(threshold: usize, validators: Vec<String>) -> Self {
        Self {
            threshold,
            validators,
            mint_sigs: HashMap::new(),
            unlock_sigs: HashMap::new(),
        }
    }

    pub fn add_mint_signature(&mut self, sig: ValidatorSignature) -> Option<Vec<ValidatorSignature>> {
        let entry = self.mint_sigs.entry(sig.transfer_id).or_default();
        if entry.iter().any(|s| s.validator_address == sig.validator_address) {
            return None;
        }
        entry.push(sig);
        if entry.len() >= self.threshold {
            entry.sort_by(|a, b| a.validator_address.cmp(&b.validator_address));
            Some(entry.clone())
        } else {
            None
        }
    }

    pub fn add_unlock_signature(&mut self, sig: ValidatorSignature) -> Option<Vec<ValidatorSignature>> {
        let entry = self.unlock_sigs.entry(sig.transfer_id).or_default();
        if entry.iter().any(|s| s.validator_address == sig.validator_address) {
            return None;
        }
        entry.push(sig);
        if entry.len() >= self.threshold {
            entry.sort_by(|a, b| a.validator_address.cmp(&b.validator_address));
            Some(entry.clone())
        } else {
            None
        }
    }
}

pub async fn submit_mint(
    rpc_url: &str,
    bridge_address: &str,
    event: &LockEvent,
    signatures: Vec<ValidatorSignature>,
) -> Result<()> {
    use alloy::primitives::Bytes;
    let provider = ProviderBuilder::new().on_http(rpc_url.parse()?);
    let bridge = Address::from_str(bridge_address)?;
    let original_token = Address::from_str(&event.token)?;
    let recipient = Address::from_str(&event.recipient)?;
    let amount = U256::from_str_radix(&event.amount, 10)?;
    let sig_bytes: Vec<Bytes> = signatures.iter().map(|s| Bytes::from(s.signature.clone())).collect();
    let contract = Bridge::new(bridge, provider);

    info!("Submitting mint: tx={:?} to={}", event.transfer_id, event.recipient);
    let tx = contract
        .mintTokens(event.transfer_id.into(), original_token, U256::from(event.source_chain_id), recipient, amount, sig_bytes)
        .send().await;

    match tx {
        Ok(tx) => info!("Mint tx submitted: {:?}", tx.tx_hash()),
        Err(e) => error!("Mint tx failed: {:?}", e),
    }
    Ok(())
}

pub async fn submit_unlock(
    rpc_url: &str,
    bridge_address: &str,
    event: &BurnEvent,
    signatures: Vec<ValidatorSignature>,
) -> Result<()> {
    use alloy::primitives::Bytes;
    let provider = ProviderBuilder::new().on_http(rpc_url.parse()?);
    let bridge = Address::from_str(bridge_address)?;
    // For native ETH unlocks, original token is address(0)
let token = Address::ZERO;
    let recipient = Address::from_str(&event.recipient)?;
    let amount = U256::from_str_radix(&event.amount, 10)?;
    let sig_bytes: Vec<Bytes> = signatures.iter().map(|s| Bytes::from(s.signature.clone())).collect();
    let contract = Bridge::new(bridge, provider);

    info!("Submitting unlock: tx={:?} to={}", event.transfer_id, event.recipient);
    let tx = contract
        .unlockTokens(event.transfer_id.into(), token, recipient, amount, sig_bytes)
        .send().await;

    match tx {
        Ok(tx) => info!("Unlock tx submitted: {:?}", tx.tx_hash()),
        Err(e) => error!("Unlock tx failed: {:?}", e),
    }
    Ok(())
}

pub async fn run_aggregator(
    mut sig_rx: mpsc::UnboundedReceiver<ValidatorSignature>,
    mut lock_rx: mpsc::UnboundedReceiver<LockEvent>,
    mut burn_rx: mpsc::UnboundedReceiver<BurnEvent>,
    threshold: usize,
    validator_set: Vec<String>,
) -> Result<()> {
    let mut aggregator = SignatureAggregator::new(threshold, validator_set);
    let mut pending_mints: HashMap<TransferId, LockEvent> = HashMap::new();
    let mut pending_burns: HashMap<TransferId, BurnEvent> = HashMap::new();

    let mint_rpc = "http://localhost:8546";
    let unlock_rpc = "http://localhost:8545";
    let bridge_address = "0x5FbDB2315678afecb367f032d93F642f64180aa3";

    loop {
        tokio::select! {
            Some(sig) = sig_rx.recv() => {
                info!("Aggregator received sig from {} for tx {:?}", sig.validator_address, sig.transfer_id);

                if let Some(sigs) = aggregator.add_mint_signature(sig.clone()) {
                    if let Some(event) = pending_mints.get(&sig.transfer_id) {
                        info!("Threshold reached for mint: {:?}", sig.transfer_id);
                        let _ = submit_mint(mint_rpc, bridge_address, event, sigs).await;
                    }
                }

                if let Some(sigs) = aggregator.add_unlock_signature(sig.clone()) {
                    if let Some(event) = pending_burns.get(&sig.transfer_id) {
                        info!("Threshold reached for unlock: {:?}", sig.transfer_id);
                        let _ = submit_unlock(unlock_rpc, bridge_address, event, sigs).await;
                    }
                }
            }
            Some(event) = lock_rx.recv() => {
                info!("Aggregator received lock event: {:?}", event.transfer_id);
                pending_mints.insert(event.transfer_id, event);
            }
            Some(event) = burn_rx.recv() => {
                info!("Aggregator received burn event: {:?}", event.transfer_id);
                pending_burns.insert(event.transfer_id, event);
            }
        }
    }
}