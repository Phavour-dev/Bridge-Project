use anyhow::Result;
use futures::StreamExt;
use libp2p::{
    gossipsub::{self, MessageAuthenticity, ValidationMode},
    identity, noise, tcp, yamux, PeerId, Swarm, SwarmBuilder,
};
use tokio::sync::mpsc;
use tracing::{error, info};

use crate::types::ValidatorSignature;

const MAX_MESSAGE_SIZE: usize = 1024 * 1024;

pub async fn create_swarm(port: u16) -> Result<Swarm<gossipsub::Behaviour>> {
    let id_keys = identity::Keypair::generate_ed25519();
    let peer_id = PeerId::from(id_keys.public());
    info!("Local peer id: {:?}", peer_id);

    let gossipsub_config = gossipsub::ConfigBuilder::default()
        .max_transmit_size(MAX_MESSAGE_SIZE)
        .validation_mode(ValidationMode::Strict)
        .build()
        .expect("valid gossipsub config");

    let mut swarm = SwarmBuilder::with_existing_identity(id_keys)
        .with_tokio()
        .with_tcp(
            tcp::Config::default(),
            noise::Config::new,
            yamux::Config::default,
        )?
        .with_behaviour(|key| {
            gossipsub::Behaviour::new(
                MessageAuthenticity::Signed(key.clone()),
                gossipsub_config,
            )
            .expect("valid gossipsub behaviour")
        })?
        .with_swarm_config(|c| c.with_idle_connection_timeout(std::time::Duration::from_secs(60)))
        .build();

    let topic = gossipsub::IdentTopic::new("bridge-signatures");
    swarm.behaviour_mut().subscribe(&topic)?;

    swarm.listen_on(format!("/ip4/0.0.0.0/tcp/{}", port).parse()?)?;

    Ok(swarm)
}

pub async fn run_network(
    mut swarm: Swarm<gossipsub::Behaviour>,
    mut sig_rx: mpsc::UnboundedReceiver<ValidatorSignature>,
    sig_tx: mpsc::UnboundedSender<ValidatorSignature>,
) -> Result<()> {
    let topic = gossipsub::IdentTopic::new("bridge-signatures");

    // Bootstrap: try to connect to other validators on known ports
    for port in 9000..9003 {
        let addr = format!("/ip4/127.0.0.1/tcp/{}", port);
        if let Ok(addr) = addr.parse::<libp2p::Multiaddr>() {
            let _ = swarm.dial(addr);
        }
    }

    loop {
        tokio::select! {
            swarm_event = swarm.select_next_some() => {
                if let libp2p::swarm::SwarmEvent::Behaviour(gossipsub::Event::Message {
                    propagation_source: peer_id,
                    message_id: _,
                    message,
                }) = swarm_event {
                    if let Ok(sig) = serde_json::from_slice::<ValidatorSignature>(&message.data) {
                        info!(
                            "Received signature from {:?} for tx {:?}",
                            peer_id, sig.transfer_id
                        );
                        let _ = sig_tx.send(sig);
                    }
                }
            }
            Some(sig) = sig_rx.recv() => {
                let data = serde_json::to_vec(&sig)?;
                if let Err(e) = swarm.behaviour_mut().publish(topic.clone(), data) {
                    error!("Failed to publish signature: {:?}", e);
                } else {
                    info!("Broadcast signature for tx {:?}", sig.transfer_id);
                }
            }
        }
    }
}