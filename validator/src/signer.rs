use alloy::{
    primitives::{keccak256, Address, U256},
    signers::local::PrivateKeySigner,
    signers::SignerSync,
};
use anyhow::Result;
use k256::ecdsa::SigningKey;
use std::str::FromStr;

use crate::types::{LockEvent, BurnEvent, ValidatorSignature, TransferId};

/// Build the message hash that validators sign for a mint
/// Must match Solidity: keccak256(abi.encodePacked(transferId, originalToken, sourceChainId, recipient, amount))
pub fn build_mint_message_hash(event: &LockEvent) -> [u8; 32] {
    let transfer_id: [u8; 32] = event.transfer_id;
    let original_token = Address::from_str(&event.token).unwrap_or(Address::ZERO);
    let recipient = Address::from_str(&event.recipient).unwrap_or(Address::ZERO);
    let amount = U256::from_str_radix(&event.amount, 10).unwrap_or(U256::ZERO);
    let source_chain_id = U256::from(event.source_chain_id);

    let mut data = Vec::new();
    data.extend_from_slice(&transfer_id);
    data.extend_from_slice(original_token.as_slice());
    data.extend_from_slice(&source_chain_id.to_be_bytes::<32>());
    data.extend_from_slice(recipient.as_slice());
    data.extend_from_slice(&amount.to_be_bytes::<32>());

    keccak256(&data).into()
}

/// Build the message hash that validators sign for an unlock
/// Must match Solidity: keccak256(abi.encodePacked(transferId, token, recipient, amount))
pub fn build_unlock_message_hash(event: &BurnEvent) -> [u8; 32] {
    let transfer_id: [u8; 32] = event.transfer_id;
    let token = Address::ZERO; // native ETH
    let recipient = Address::from_str(&event.recipient).unwrap_or(Address::ZERO);
    let amount = U256::from_str_radix(&event.amount, 10).unwrap_or(U256::ZERO);

    let mut data = Vec::new();
    data.extend_from_slice(&transfer_id);
    data.extend_from_slice(token.as_slice());
    data.extend_from_slice(recipient.as_slice());
    data.extend_from_slice(&amount.to_be_bytes::<32>());

    keccak256(&data).into()
}
/// Sign a message hash with the validator's private key
pub fn sign_message(
    signer: &PrivateKeySigner,
    message_hash: [u8; 32],
    transfer_id: TransferId,
) -> Result<ValidatorSignature> {
    let signature = signer.sign_hash_sync(&message_hash.into())?;
    
    let mut sig_bytes = vec![];
    sig_bytes.extend_from_slice(&signature.r().to_be_bytes::<32>());
    sig_bytes.extend_from_slice(&signature.s().to_be_bytes::<32>());
    sig_bytes.push(signature.v() as u8);

    Ok(ValidatorSignature {
        transfer_id,
        validator_address: signer.address().to_string(),
        signature: sig_bytes,
    })
}

/// Initialize a signer from a hex private key
pub fn signer_from_key(hex_key: &str) -> Result<PrivateKeySigner> {
    let key = hex_key.strip_prefix("0x").unwrap_or(hex_key);
    let signing_key = SigningKey::from_slice(&hex::decode(key)?)?;
    Ok(PrivateKeySigner::from_signing_key(signing_key))
}