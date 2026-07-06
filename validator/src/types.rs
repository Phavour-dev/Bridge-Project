use serde::{Deserialize, Serialize};

pub type TransferId = [u8; 32];

pub type ChainId = u64;

#[derive(Debug, Clone)]
pub struct ChainConfig {
    pub chain_id: ChainId,
    pub name: String,
    pub rpc_url: String,
    pub bridge_address: String,
    #[allow(dead_code)]
    pub finality_blocks: u64,
    #[allow(dead_code)]
    pub is_source: bool,
    #[allow(dead_code)]
    pub is_destination: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockEvent {
    pub transfer_id: TransferId,
    pub token: String,
    pub sender: String,
    pub recipient: String,
    pub amount: String,
    pub source_chain_id: ChainId,
    pub destination_chain_id: ChainId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurnEvent {
    pub transfer_id: TransferId,
    pub wrapped_token: String,
    pub burner: String,
    pub recipient: String,
    pub amount: String,
    pub destination_chain_id: ChainId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidatorSignature {
    pub transfer_id: TransferId,
    pub validator_address: String,
    pub signature: Vec<u8>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MintMessage {
    pub transfer_id: TransferId,
    pub original_token: String,
    pub source_chain_id: ChainId,
    pub recipient: String,
    pub amount: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockMessage {
    pub transfer_id: TransferId,
    pub token: String,
    pub recipient: String,
    pub amount: String,
}