import { useState, useEffect, useCallback } from 'react';
import { ethers } from 'ethers';
import './App.css';

const BRIDGE_ABI = [
  "function lockTokens(address token, uint256 amount, uint256 destinationChainId, address recipient) external payable",
  "function burnTokens(address wrappedToken, uint256 amount, uint256 destinationChainId, address recipient) external",
  "function nonce() external view returns (uint256)",
  "event TokensLocked(bytes32 indexed transferId, address indexed token, address indexed sender, address recipient, uint256 amount, uint256 sourceChainId, uint256 destinationChainId)",
  "event TokensBurned(bytes32 indexed transferId, address indexed wrappedToken, address indexed burner, address recipient, uint256 amount, uint256 destinationChainId)"
];

const ERC20_ABI = [
  "function balanceOf(address) view returns (uint256)",
  "function approve(address spender, uint256 amount) external returns (bool)"
];

const CHAIN_A = 31337;
const CHAIN_B = 31338;

const CHAINS = {
  [CHAIN_A]: { name: "Chain A", rpc: "http://localhost:8545", bridge: "0x5FbDB2315678afecb367f032d93F642f64180aa3", wrapped: null, letter: "A" },
  [CHAIN_B]: { name: "Chain B", rpc: "http://localhost:8546", bridge: "0x5FbDB2315678afecb367f032d93F642f64180aa3", wrapped: "0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512", letter: "B" }
};

const ArrowIcon = () => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" className="arrow">
    <line x1="5" y1="12" x2="19" y2="12" />
    <polyline points="12 5 19 12 12 19" />
  </svg>
);

const LockIcon = () => <span style={{ color: '#627eea' }}>&#9654;</span>;
const BurnIcon = () => <span style={{ color: '#8247e5' }}>&#9664;</span>;

function App() {
  const [account, setAccount] = useState('');
  const [chainA, setChainA] = useState({ provider: null, signer: null });
  const [chainB, setChainB] = useState({ provider: null, signer: null });
  const [amount, setAmount] = useState('1');
  const [status, setStatus] = useState('');
  const [statusType, setStatusType] = useState('');
  const [balances, setBalances] = useState({ eth: '0', wrapped: '0' });
  const [direction, setDirection] = useState('aToB'); // 'aToB' or 'bToA'
  const [txLog, setTxLog] = useState([]);

  // Load tx log from localStorage
  useEffect(() => {
    const saved = localStorage.getItem('bridge_tx_log');
    if (saved) setTxLog(JSON.parse(saved));
  }, []);

  const saveTx = (tx) => {
    const updated = [tx, ...txLog].slice(0, 10);
    setTxLog(updated);
    localStorage.setItem('bridge_tx_log', JSON.stringify(updated));
  };

  const refreshBalances = useCallback(async (pA, pB, addr) => {
    if (!pA || !pB || !addr) return;
    const ethBal = await pA.getBalance(addr);
    let wrappedBal = '0';
    if (CHAINS[CHAIN_B].wrapped) {
      const wrapped = new ethers.Contract(CHAINS[CHAIN_B].wrapped, ERC20_ABI, pB);
      wrappedBal = await wrapped.balanceOf(addr);
    }
    setBalances({
      eth: ethers.utils.formatEther(ethBal),
      wrapped: ethers.utils.formatEther(wrappedBal)
    });
  }, []);

  const connect = async () => {
    if (!window.ethereum) return alert('Install MetaMask');
    const accounts = await window.ethereum.request({ method: 'eth_requestAccounts' });
    setAccount(accounts[0]);

    const providerA = new ethers.providers.JsonRpcProvider(CHAINS[CHAIN_A].rpc);
    const signerA = providerA.getSigner(accounts[0]);
    setChainA({ provider: providerA, signer: signerA });

    const providerB = new ethers.providers.JsonRpcProvider(CHAINS[CHAIN_B].rpc);
    const signerB = providerB.getSigner(accounts[0]);
    setChainB({ provider: providerB, signer: signerB });

    refreshBalances(providerA, providerB, accounts[0]);
  };

  // Auto-refresh balances every 15 seconds
  useEffect(() => {
    if (!account) return;
    const interval = setInterval(() => {
      refreshBalances(chainA.provider, chainB.provider, account);
    }, 15000);
    return () => clearInterval(interval);
  }, [account, chainA.provider, chainB.provider, refreshBalances]);

  const lockTokens = async () => {
    if (!chainA.signer) return;
    setStatus('Confirm transaction in MetaMask...');
    setStatusType('pending');
    try {
      const bridge = new ethers.Contract(CHAINS[CHAIN_A].bridge, BRIDGE_ABI, chainA.signer);
      const tx = await bridge.lockTokens(
        '0x0000000000000000000000000000000000000000',
        ethers.utils.parseEther(amount),
        CHAIN_B,
        account,
        { value: ethers.utils.parseEther(amount) }
      );
      saveTx({ type: 'Lock', amount: amount, hash: tx.hash, status: 'pending', time: Date.now() });
      setStatus('Validators signing...');
      await tx.wait();
      setStatus('Lock complete. Tokens minted on Chain B.');
      setStatusType('success');
      saveTx({ type: 'Lock', amount: amount, hash: tx.hash, status: 'completed', time: Date.now() });
      setTimeout(() => refreshBalances(chainA.provider, chainB.provider, account), 3000);
    } catch (e) {
      setStatus(e.message);
      setStatusType('error');
    }
  };

  const burnTokens = async () => {
    if (!chainB.signer) return;
    setStatus('Confirm transaction in MetaMask...');
    setStatusType('pending');
    try {
      const wrapped = new ethers.Contract(CHAINS[CHAIN_B].wrapped, ERC20_ABI, chainB.signer);
      const bridge = new ethers.Contract(CHAINS[CHAIN_B].bridge, BRIDGE_ABI, chainB.signer);

      const approveTx = await wrapped.approve(CHAINS[CHAIN_B].bridge, ethers.utils.parseEther(amount));
      await approveTx.wait();

      const tx = await bridge.burnTokens(
        CHAINS[CHAIN_B].wrapped,
        ethers.utils.parseEther(amount),
        CHAIN_A,
        account
      );
      saveTx({ type: 'Burn', amount: amount, hash: tx.hash, status: 'pending', time: Date.now() });
      setStatus('Validators signing...');
      await tx.wait();
      setStatus('Burn complete. ETH unlocked on Chain A.');
      setStatusType('success');
      saveTx({ type: 'Burn', amount: amount, hash: tx.hash, status: 'completed', time: Date.now() });
      setTimeout(() => refreshBalances(chainA.provider, chainB.provider, account), 3000);
    } catch (e) {
      setStatus(e.message);
      setStatusType('error');
    }
  };

  const handleMax = () => {
    if (direction === 'aToB') {
      const max = Math.max(0, parseFloat(balances.eth) - 0.01);
      setAmount(max.toFixed(4));
    } else {
      setAmount(balances.wrapped);
    }
  };

  const toggleDirection = () => {
    setDirection(d => d === 'aToB' ? 'bToA' : 'aToB');
    setStatus('');
    setStatusType('');
  };

  const isSource = (chainId) => {
    if (direction === 'aToB') return chainId === CHAIN_A;
    return chainId === CHAIN_B;
  };

  const sourceChain = direction === 'aToB' ? CHAIN_A : CHAIN_B;
  const destChain = direction === 'aToB' ? CHAIN_B : CHAIN_A;

  return (
    <div className="app">
      <div className="header">
        <div className="logo">Bridge</div>
        <button className={`connect-btn ${account ? 'connected' : ''}`} onClick={connect}>
          {account ? `Connected: ${account.slice(0,6)}...${account.slice(-4)}` : 'Connect Wallet'}
        </button>
      </div>

      {account && (
        <>
          <div className="chain-cards">
            <div
              className={`chain-card ${isSource(CHAIN_A) ? 'source' : isSource(CHAIN_B) ? 'destination' : ''}`}
              onClick={() => setDirection('aToB')}
            >
              <div className="chain-label">Chain A</div>
              <div className="chain-name">{balances.eth} ETH</div>
              <div className="chain-balance">Native token</div>
              <div className="chain-status">
                <span className="status-dot" />
                Connected
              </div>
            </div>

            <div className="arrow-container" onClick={toggleDirection}>
              <ArrowIcon />
            </div>

            <div
              className={`chain-card ${isSource(CHAIN_B) ? 'source' : isSource(CHAIN_A) ? 'destination' : ''}`}
              onClick={() => setDirection('bToA')}
            >
              <div className="chain-label">Chain B</div>
              <div className="chain-name">{balances.wrapped} WETH</div>
              <div className="chain-balance">Wrapped token</div>
              <div className="chain-status">
                <span className="status-dot" />
                Connected
              </div>
            </div>
          </div>

          <div className="action-panel">
            <div className="amount-row">
              <input
                type="number"
                className="amount-input"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                step="0.01"
                min="0"
                placeholder="0.0"
              />
              <button className="max-btn" onClick={handleMax}>MAX</button>
            </div>

            <button
              className="action-btn"
              onClick={direction === 'aToB' ? lockTokens : burnTokens}
              disabled={!account || amount <= 0}
            >
              {direction === 'aToB' ? (
                <><LockIcon /> Lock: Chain A &rarr; Chain B</>
              ) : (
                <><BurnIcon /> Burn: Chain B &rarr; Chain A</>
              )}
            </button>

            {status && (
              <div className={`status-bar ${statusType}`}>
                <span className="status-dot" style={{ background: statusType === 'success' ? '#00d4aa' : statusType === 'error' ? '#ff4444' : '#f0b90b' }} />
                {status}
              </div>
            )}
          </div>

          <div className="tx-log">
            <div className="tx-log-title">Recent Transfers</div>
            {txLog.length === 0 ? (
              <div className="empty-log">No transfers yet</div>
            ) : (
              txLog.map((tx, i) => (
                <div key={i} className="tx-item">
                  <div className={`tx-icon ${tx.type.toLowerCase()}`}>
                    {tx.type === 'Lock' ? <LockIcon /> : <BurnIcon />}
                  </div>
                  <div className="tx-info">
                    <div className="tx-type">{tx.type} {tx.amount} ETH</div>
                    <div className="tx-hash" title={tx.hash} onClick={() => navigator.clipboard.writeText(tx.hash)}>
                      {tx.hash}
                    </div>
                  </div>
                  <div className={`tx-status ${tx.status}`}>
                    {tx.status === 'completed' ? 'Done' : 'Pending'}
                  </div>
                </div>
              ))
            )}
          </div>
        </>
      )}
    </div>
  );
}

export default App;