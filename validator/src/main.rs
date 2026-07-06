mod aggregator;
mod config;
mod network;
mod signer;
mod types;
mod watcher;

use std::collections::HashMap;
use tokio::sync::mpsc;
use tracing::{error, info};
use tracing_subscriber;

use crate::types::{LockEvent, BurnEvent, TransferId};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    info!("Bridge validator starting...");

    let private_key = std::env::var("VALIDATOR_KEY")
        .unwrap_or_else(|_| "ac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80".to_string());
    let signer = signer::signer_from_key(&private_key)?;
    info!("Validator address: {}", signer.address());

    let chains = config::supported_chains();

    let (lock_tx, mut lock_rx) = mpsc::unbounded_channel();
    let (burn_tx, mut burn_rx) = mpsc::unbounded_channel();

    let (outgoing_sig_tx, outgoing_sig_rx) = mpsc::unbounded_channel();
    let (incoming_sig_tx, incoming_sig_rx) = mpsc::unbounded_channel();
    let self_sig_tx = incoming_sig_tx.clone();

    let (agg_lock_tx, agg_lock_rx) = mpsc::unbounded_channel();
    let (agg_burn_tx, agg_burn_rx) = mpsc::unbounded_channel();

    let validator_set = vec![
        "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266".to_string(),
        "0x70997970C51812dc3A010C7d01b50e0d17dc79C8".to_string(),
        "0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC".to_string(),
        "0x90F79bf6EB2c4f870365E785982E1f101E93b906".to_string(),
        "0x15d34AAf54267DB7D7c367839AAf71A00a2C6A65".to_string(),
    ];

    for chain in chains {
        let lock_tx = lock_tx.clone();
        let burn_tx = burn_tx.clone();
        tokio::spawn(async move {
            if let Err(e) = watcher::watch_chain(chain, lock_tx, burn_tx).await {
                error!("Watcher error: {}", e);
            }
        });
    }

    let port: u16 = std::env::var("VALIDATOR_PORT")
        .unwrap_or_else(|_| "9000".to_string())
        .parse()?;
    let swarm = network::create_swarm(port).await?;
    tokio::spawn(async move {
        if let Err(e) = network::run_network(swarm, outgoing_sig_rx, incoming_sig_tx).await {
            error!("Network error: {}", e);
        }
    });

    tokio::spawn(aggregator::run_aggregator(
        incoming_sig_rx,
        agg_lock_rx,
        agg_burn_rx,
        3,
        validator_set,
    ));

    let mut lock_events: HashMap<TransferId, LockEvent> = HashMap::new();
    let mut burn_events: HashMap<TransferId, BurnEvent> = HashMap::new();

    loop {
        tokio::select! {
            Some(event) = lock_rx.recv() => {
                info!("Lock event: sender={}", event.sender);
                lock_events.insert(event.transfer_id, event.clone());
                let _ = agg_lock_tx.send(event.clone());

                let message_hash = signer::build_mint_message_hash(&event);
                if let Ok(sig) = signer::sign_message(&signer, message_hash, event.transfer_id) {
                    let _ = outgoing_sig_tx.send(sig.clone());
                    let _ = self_sig_tx.send(sig);
                }
            }
            Some(event) = burn_rx.recv() => {
                info!("Burn event: burner={}", event.burner);
                burn_events.insert(event.transfer_id, event.clone());
                let _ = agg_burn_tx.send(event.clone());

                let message_hash = signer::build_unlock_message_hash(&event);
                if let Ok(sig) = signer::sign_message(&signer, message_hash, event.transfer_id) {
                    let _ = outgoing_sig_tx.send(sig.clone());
                    let _ = self_sig_tx.send(sig);
                }
            }
        }
    }
}