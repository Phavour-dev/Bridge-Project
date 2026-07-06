use crate::types::ChainConfig;

pub fn supported_chains() -> Vec<ChainConfig> {
    vec![
        ChainConfig {
            chain_id: 31337,
            name: "Ethereum".to_string(),
            rpc_url: "http://localhost:8545".to_string(),
            bridge_address: "0x5FbDB2315678afecb367f032d93F642f64180aa3".to_string(),
            finality_blocks: 0,
            is_source: true,
            is_destination: true,
        },
        ChainConfig {
            chain_id: 31338,
            name: "Polygon".to_string(),
            rpc_url: "http://localhost:8546".to_string(),
            bridge_address: "0x5FbDB2315678afecb367f032d93F642f64180aa3".to_string(),
            finality_blocks: 0,
            is_source: true,
            is_destination: true,
        },
    ]
}