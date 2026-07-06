use alloy::{
    primitives::Address,
    providers::{Provider, ProviderBuilder},
    rpc::types::Filter,
    sol,
};
use anyhow::Result;
use std::str::FromStr;
use tracing::info;

use crate::types::{ChainConfig, LockEvent, BurnEvent, TransferId};

sol! {
    #[allow(missing_docs)]
    #[sol(rpc)]
    contract Bridge {
        event TokensLocked(
            bytes32 indexed transferId,
            address indexed token,
            address indexed sender,
            address recipient,
            uint256 amount,
            uint256 sourceChainId,
            uint256 destinationChainId
        );

        event TokensBurned(
            bytes32 indexed transferId,
            address indexed wrappedToken,
            address indexed burner,
            address recipient,
            uint256 amount,
            uint256 destinationChainId
        );
    }
}

pub async fn watch_chain(
    config: ChainConfig,
    lock_tx: tokio::sync::mpsc::UnboundedSender<LockEvent>,
    burn_tx: tokio::sync::mpsc::UnboundedSender<BurnEvent>,
) -> Result<()> {
    let rpc_url = config.rpc_url.parse()?;
    let provider = ProviderBuilder::new().on_http(rpc_url);

    let bridge_address = Address::from_str(&config.bridge_address)?;

    info!("Watching chain {} ({})", config.name, config.chain_id);

    let filter = Filter::new()
        .address(bridge_address)
        .from_block(0);

    let mut latest_block = provider.get_block_number().await?;

    loop {
        let current_block = provider.get_block_number().await?;

        if current_block > latest_block {
            let logs = provider
                .get_logs(
                    &filter
                        .clone()
                        .from_block(latest_block + 1)
                        .to_block(current_block),
                )
                .await?;

            for log in &logs {
                if let Ok(decoded) = log.log_decode::<Bridge::TokensLocked>() {
                    let event = decoded.data();
                    let transfer_id: TransferId = event.transferId.into();

                    let lock_event = LockEvent {
                        transfer_id,
                        token: event.token.to_string(),
                        sender: event.sender.to_string(),
                        recipient: event.recipient.to_string(),
                        amount: event.amount.to_string(),
                        source_chain_id: event.sourceChainId.try_into().unwrap_or(0),
                        destination_chain_id: event.destinationChainId.try_into().unwrap_or(0),
                    };

                    info!(
                        "Lock event on {}: sender={} amount={} -> chain {}",
                        config.name, lock_event.sender, lock_event.amount, lock_event.destination_chain_id
                    );

                    let _ = lock_tx.send(lock_event);
                }

                if let Ok(decoded) = log.log_decode::<Bridge::TokensBurned>() {
                    let event = decoded.data();
                    let transfer_id: TransferId = event.transferId.into();

                    let burn_event = BurnEvent {
                        transfer_id,
                        wrapped_token: event.wrappedToken.to_string(),
                        burner: event.burner.to_string(),
                        recipient: event.recipient.to_string(),
                        amount: event.amount.to_string(),
                        destination_chain_id: event.destinationChainId.try_into().unwrap_or(0),
                    };

                    info!(
                        "Burn event on {}: burner={} amount={}",
                        config.name, burn_event.burner, burn_event.amount
                    );

                    let _ = burn_tx.send(burn_event);
                }
            }

            latest_block = current_block;
        }

        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
    }
}