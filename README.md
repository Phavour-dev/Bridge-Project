# EVM Token Bridge

A decentralized token bridge across EVM-compatible chains. Lock tokens on one chain, validators reach consensus via P2P gossip, and wrapped tokens are minted on the destination chain. Burn to reverse the process.

**Status:** Development:working locally, not production-ready.

---

## Architecture
User → lockTokens (Chain A) → TokensLocked event
→ Validators detect event
→ Validators sign + gossip via libp2p
→ Threshold reached (3/3 signatures)
→ mintTokens (Chain B) → Wrapped tokens minted

User → burnTokens (Chain B) → TokensBurned event
→ Validators detect event
→ Validators sign + gossip via libp2p
→ Threshold reached (3/3 signatures)
→ unlockTokens (Chain A) → Original tokens returned



## Tech Stack

| Layer | Technology |
| Smart Contracts | Solidity (Foundry) |
| Validator Network | Rust (alloy, libp2p, tokio, k256) |
| Frontend | React (ethers.js) |
| Local Chains | Anvil |

## Features

- Lock native ETH or ERC20 tokens on source chain
- Mint wrapped tokens on destination chain
- Burn wrapped tokens and unlock originals
- 3-node validator network with P2P gossip (libp2p gossipsub)
- ECDSA threshold signature verification
- React frontend with MetaMask integration
- Transaction history persisted in localStorage

## Quick Start

### Prerequisites

- [Foundry](https://book.getfoundry.sh/getting-started/installation)
- [Rust](https://rustup.rs/)
- [Node.js](https://nodejs.org/)
- [MetaMask](https://metamask.io/) browser extension

### 1. Start local chains

```bash
# Terminal 1 - Chain A (port 8545)
anvil --port 8545 --chain-id 31337

# Terminal 2 - Chain B (port 8546)
anvil --port 8546 --chain-id 31338

cd contracts
forge build

BYTECODE=$(cat out/Bridge.sol/Bridge.json | grep -o '"object":"0x[^"]*"' | head -1 | sed 's/"object":"//' | sed 's/"//')

# Deploy Bridge to Chain A
cast send --rpc-url http://localhost:8545 \
  --private-key 0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 \
  --create ${BYTECODE} \
  0x000000000000000000000000000000000000000000000000000000000000004000000000000000000000000000000000000000000000000000000000000000030000000000000000000000000000000000000000000000000000000000000005000000000000000000000000f39fd6e51aad88f6f4ce6ab8827279cfffb9226600000000000000000000000070997970c51812dc3a010C7d01b50e0d17dc79C80000000000000000000000003c44cdddb6a900fa2b585dd299e03d12fa4293bc00000000000000000000000090f79bf6eb2c4f870365e785982e1f101e93b90600000000000000000000000015d34aaf54267db7d7c367839aaf71a00a2c6a65

# Deploy Bridge to Chain B
cast send --rpc-url http://localhost:8546 \
  --private-key 0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 \
  --create ${BYTECODE} \
  0x000000000000000000000000000000000000000000000000000000000000004000000000000000000000000000000000000000000000000000000000000000030000000000000000000000000000000000000000000000000000000000000005000000000000000000000000f39fd6e51aad88f6f4ce6ab8827279cfffb9226600000000000000000000000070997970c51812dc3a010C7d01b50e0d17dc79C80000000000000000000000003c44cdddb6a900fa2b585dd299e03d12fa4293bc00000000000000000000000090f79bf6eb2c4f870365e785982e1f101e93b90600000000000000000000000015d34aaf54267db7d7c367839aaf71a00a2c6a65

# Deploy wrapped token & register
forge create --rpc-url http://localhost:8546 \
  --private-key 0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 \
  test/MockERC20.sol:MockERC20 \
  --broadcast

cast send --rpc-url http://localhost:8546 \
  --private-key 0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 \
  0x5FbDB2315678afecb367f032d93F642f64180aa3 \
  "registerWrappedToken(address,uint256,address)" \
  0x0000000000000000000000000000000000000000 \
  31337 \
  0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512


  # Validator 1 (port 9000, key #1)
cd validator && VALIDATOR_PORT=9000 VALIDATOR_KEY=59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d cargo run

# Validator 2 (port 9001, key #2)
cd validator && VALIDATOR_PORT=9001 VALIDATOR_KEY=5de4111afa1a4b94908f83103eb1f1706367c2e68ca870fc3fb9a804cdab365a cargo run

# Validator 3 (port 9002, key #3)
cd validator && VALIDATOR_PORT=9002 VALIDATOR_KEY=7c852118294e51e653712a81e05800f419141751be58f605c371e15141b007a6 cargo run


## Start frontend
cd frontend
npm install
npm start

Open http://localhost:3000, connect MetaMask, and bridge tokens.

## Add local networks to MetaMask
Network	RPC URL	Chain ID	Symbol
Chain A	http://localhost:8545	31337	ETH
Chain B	http://localhost:8546	31338	ETH
Import the Anvil test account using private key 0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80.


## Running Tests
cd contracts
forge test -vv

## License
MIT