// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

interface IERC20 {
    function transferFrom(address sender, address recipient, uint256 amount) external returns (bool);
    function transfer(address recipient, uint256 amount) external returns (bool);
    function mint(address to, uint256 amount) external;
    function burn(address from, uint256 amount) external;
}

contract Bridge {
    // ── Errors ─────────────────────────────
    error NotOwner();
    error ValidatorAlreadyExists();
    error ValidatorNotFound();
    error InvalidThreshold();
    error DuplicateValidator();
    error InsufficientSignatures();

    // ── State ──────────────────────────────
    address public owner;

    mapping(bytes32 => bool) public processedTransactions;

    address[] public validators;
    mapping(address => bool) public isValidator;

    uint256 public requiredSignatures;

    mapping(bytes32 => address) public wrappedTokenRegistry;
    address public wrappedTokenTemplate;

    mapping(bytes32 => bool) public processedUnlocks;

    uint256 public nonce;

    // ── Events ─────────────────────────────
    event TokensLocked(
        bytes32 indexed transferId,
        address indexed token,
        address indexed sender,
        address recipient,
        uint256 amount,
        uint256 sourceChainId,
        uint256 destinationChainId
    );

    event TokensUnlocked(
        bytes32 indexed transferId,
        address indexed token,
        address indexed recipient,
        uint256 amount
    );

    event TokensMinted(
        bytes32 indexed transferId,
        address indexed wrappedToken,
        address indexed recipient,
        uint256 amount
    );

    event TokensBurned(
        bytes32 indexed transferId,
        address indexed wrappedToken,
        address indexed burner,
        address recipient,
        uint256 amount,
        uint256 destinationChainId
    );

    event ValidatorAdded(address indexed validator);
    event ValidatorRemoved(address indexed validator);
    event ThresholdUpdated(uint256 newThreshold);

    // ── Modifiers ──────────────────────────
    modifier onlyOwner() {
        if (msg.sender != owner) revert NotOwner();
        _;
    }

    // ── Constructor ────────────────────────
    constructor(address[] memory _validators, uint256 _requiredSignatures) {
        owner = msg.sender;

        uint256 len = _validators.length;
        if (_requiredSignatures == 0 || _requiredSignatures > len) {
            revert InvalidThreshold();
        }

        for (uint256 i = 0; i < len; i++) {
            address v = _validators[i];
            if (isValidator[v]) revert DuplicateValidator();
            isValidator[v] = true;
            validators.push(v);
        }

        requiredSignatures = _requiredSignatures;
    }

    // ── Validator Management ───────────────
    function addValidator(address _validator) external onlyOwner {
        if (isValidator[_validator]) revert ValidatorAlreadyExists();
        isValidator[_validator] = true;
        validators.push(_validator);
        emit ValidatorAdded(_validator);
    }

    function removeValidator(address _validator) external onlyOwner {
        if (!isValidator[_validator]) revert ValidatorNotFound();

        uint256 len = validators.length;
        for (uint256 i = 0; i < len; i++) {
            if (validators[i] == _validator) {
                validators[i] = validators[len - 1];
                validators.pop();
                break;
            }
        }

        isValidator[_validator] = false;

        if (requiredSignatures > validators.length) {
            revert InvalidThreshold();
        }

        emit ValidatorRemoved(_validator);
    }

    function updateThreshold(uint256 _newThreshold) external onlyOwner {
        if (_newThreshold == 0 || _newThreshold > validators.length) {
            revert InvalidThreshold();
        }
        requiredSignatures = _newThreshold;
        emit ThresholdUpdated(_newThreshold);
    }


function registerWrappedToken(
    address originalToken,
    uint256 sourceChainId,
    address wrappedToken
) external onlyOwner {
    bytes32 key = keccak256(abi.encodePacked(originalToken, sourceChainId));
    require(wrappedTokenRegistry[key] == address(0), "Already registered");
    wrappedTokenRegistry[key] = wrappedToken;
}


    function getValidatorCount() external view returns (uint256) {
        return validators.length;
    }

    // ── Signature Verification ───────────────

    function _verifySignatures(
        bytes32 messageHash,
        bytes[] memory signatures
    ) internal view returns (bool) {
        uint256 sigCount = signatures.length;
        if (sigCount < requiredSignatures) revert InsufficientSignatures();

        address lastSigner = address(0);

        for (uint256 i = 0; i < sigCount; i++) {
            address signer = _recoverSigner(messageHash, signatures[i]);

            if (!isValidator[signer]) revert ValidatorNotFound();

            if (signer <= lastSigner) revert DuplicateValidator();
            lastSigner = signer;
        }

        return true;
    }

    function _recoverSigner(
        bytes32 messageHash,
        bytes memory signature
    ) internal pure returns (address) {
        require(signature.length == 65, "Invalid signature length");

        bytes32 r;
        bytes32 s;
        uint8 v;

        assembly {
            r := mload(add(signature, 32))
            s := mload(add(signature, 64))
            v := byte(0, mload(add(signature, 96)))
        }

        if (v < 27) {
            v += 27;
        }

        return ecrecover(messageHash, v, r, s);
    }

    function _buildMintMessage(
        bytes32 transferId,
        address originalToken,
        uint256 sourceChainId,
        address recipient,
        uint256 amount
    ) internal pure returns (bytes32) {
        return keccak256(
            abi.encodePacked(transferId, originalToken, sourceChainId, recipient, amount)
        );
    }

    function _buildUnlockMessage(
        bytes32 transferId,
        address token,
        address recipient,
        uint256 amount
    ) internal pure returns (bytes32) {
        return keccak256(
            abi.encodePacked(transferId, token, recipient, amount)
        );
    }

    // ── Bridge Functions ────────────────────

    function lockTokens(
        address token,
        uint256 amount,
        uint256 destinationChainId,
        address recipient
    ) external payable {
        require(amount > 0, "Amount must be > 0");
        require(recipient != address(0), "Invalid recipient");
        require(destinationChainId != block.chainid, "Same chain");

        bytes32 transferId = keccak256(
            abi.encodePacked(msg.sender, recipient, amount, token, block.chainid, destinationChainId, nonce++)
        );

        if (token == address(0)) {
            require(msg.value == amount, "Wrong native amount");
        } else {
            require(msg.value == 0, "ETH not accepted for ERC20");
            bool success = IERC20(token).transferFrom(msg.sender, address(this), amount);
require(success, "Transfer failed");
        }

        emit TokensLocked(
            transferId,
            token,
            msg.sender,
            recipient,
            amount,
            block.chainid,
            destinationChainId
        );
    }

function mintTokens(
    bytes32 transferId,
    address originalToken,
    uint256 sourceChainId,
    address recipient,
    uint256 amount,
    bytes[] memory signatures
) external {
    require(!processedTransactions[transferId], "Already processed");
    require(recipient != address(0), "Invalid recipient");
    require(amount > 0, "Amount must be > 0");

    // Build the message validators signed
    bytes32 messageHash = _buildMintMessage(
        transferId,
        originalToken,
        sourceChainId,
        recipient,
        amount
    );

    // Verify threshold of validator signatures
    _verifySignatures(messageHash, signatures);

    // Mark as processed BEFORE minting (reentrancy protection)
    processedTransactions[transferId] = true;

    // Get or deploy wrapped token
    bytes32 tokenKey = keccak256(abi.encodePacked(originalToken, sourceChainId));
    address wrappedToken = wrappedTokenRegistry[tokenKey];

    // For now, require wrapped token to exist
    // (deployment logic comes later)
    require(wrappedToken != address(0), "Wrapped token not registered");

    // Mint wrapped tokens to recipient
    IERC20(wrappedToken).mint(recipient, amount);

    emit TokensMinted(transferId, wrappedToken, recipient, amount);
}

  function burnTokens(
    address wrappedToken,
    uint256 amount,
    uint256 destinationChainId,
    address recipient
) external {
    require(amount > 0, "Amount must be > 0");
    require(recipient != address(0), "Invalid recipient");
    require(destinationChainId != block.chainid, "Same chain");

    bytes32 transferId = keccak256(
        abi.encodePacked(msg.sender, recipient, amount, wrappedToken, block.chainid, destinationChainId, nonce++)
    );

    // Burn the wrapped tokens
    IERC20(wrappedToken).burn(msg.sender, amount);

    emit TokensBurned(
        transferId,
        wrappedToken,
        msg.sender,
        recipient,
        amount,
        destinationChainId
    );
}

   function unlockTokens(
    bytes32 transferId,
    address token,
    address recipient,
    uint256 amount,
    bytes[] memory signatures
) external {
    require(!processedUnlocks[transferId], "Already processed");
    require(recipient != address(0), "Invalid recipient");
    require(amount > 0, "Amount must be > 0");

    bytes32 messageHash = _buildUnlockMessage(
        transferId,
        token,
        recipient,
        amount
    );

    _verifySignatures(messageHash, signatures);

    processedUnlocks[transferId] = true;

    if (token == address(0)) {
        payable(recipient).transfer(amount);
    } else {
        bool success = IERC20(token).transfer(recipient, amount);
        require(success, "Transfer failed");
    }

    emit TokensUnlocked(transferId, token, recipient, amount);
}

}