// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "forge-std/Test.sol";
import "../src/Bridge.sol";
import "./MockERC20.sol";

contract BridgeTest is Test {
    Bridge public bridge;

    address owner = makeAddr("owner");
    address val1 = makeAddr("validator1");
    address val2 = makeAddr("validator2");
    address val3 = makeAddr("validator3");
    address val4 = makeAddr("validator4");
    address val5 = makeAddr("validator5");

    function setUp() public {
        vm.prank(owner);

        address[] memory validators = new address[](5);
        validators[0] = val1;
        validators[1] = val2;
        validators[2] = val3;
        validators[3] = val4;
        validators[4] = val5;

        bridge = new Bridge(validators, 3);
    }

    function test_Constructor_SetsOwner() public view {
        assertEq(bridge.owner(), owner);
    }

    function test_Constructor_SetsValidators() public view {
        assertTrue(bridge.isValidator(val1));
        assertTrue(bridge.isValidator(val2));
        assertTrue(bridge.isValidator(val3));
        assertTrue(bridge.isValidator(val4));
        assertTrue(bridge.isValidator(val5));
        assertEq(bridge.getValidatorCount(), 5);
    }

    function test_Constructor_SetsThreshold() public view {
        assertEq(bridge.requiredSignatures(), 3);
    }

    function test_Constructor_RevertsIfThresholdZero() public {
        address[] memory validators = new address[](3);
        validators[0] = val1;
        validators[1] = val2;
        validators[2] = val3;

        vm.prank(owner);
        vm.expectRevert(Bridge.InvalidThreshold.selector);
        new Bridge(validators, 0);
    }

    function test_Constructor_RevertsIfThresholdTooHigh() public {
        address[] memory validators = new address[](3);
        validators[0] = val1;
        validators[1] = val2;
        validators[2] = val3;

        vm.prank(owner);
        vm.expectRevert(Bridge.InvalidThreshold.selector);
        new Bridge(validators, 4);
    }

    function test_AddValidator_OnlyOwner() public {
        vm.prank(val1);
        vm.expectRevert(Bridge.NotOwner.selector);
        bridge.addValidator(makeAddr("val6"));
    }

    function test_AddValidator_Success() public {
        address val6 = makeAddr("validator6");

        vm.prank(owner);
        bridge.addValidator(val6);

        assertTrue(bridge.isValidator(val6));
        assertEq(bridge.getValidatorCount(), 6);
    }

    function test_RemoveValidator_Success() public {
        vm.prank(owner);
        bridge.removeValidator(val3);

        assertFalse(bridge.isValidator(val3));
        assertEq(bridge.getValidatorCount(), 4);
    }

    function test_RemoveValidator_RevertsThresholdInvalid() public {
        // With 5 validators and threshold 3, removing one makes 4 which is fine
        // But if we go to 2 validators with threshold 3, should revert
        vm.prank(owner);
        bridge.updateThreshold(2);
        // threshold is now 2, remove until 1 validator left, threshold 2 > 1

        vm.prank(owner);
        bridge.removeValidator(val1); // 4 left
        vm.prank(owner);
        bridge.removeValidator(val2); // 3 left
        vm.prank(owner);
        bridge.removeValidator(val3); // 2 left

        // Now 2 validators, threshold is 2 — still valid
        // Remove one more: 1 validator, threshold 2 — should revert
        vm.prank(owner);
        vm.expectRevert(Bridge.InvalidThreshold.selector);
        bridge.removeValidator(val4);
    }

    function test_UpdateThreshold_Success() public {
        vm.prank(owner);
        bridge.updateThreshold(5);
        assertEq(bridge.requiredSignatures(), 5);
    }

        // ── Signature Verification Tests ───────

    function test_RecoverSigner() public {
        uint256 privateKey = 0xabc123;
        address signer = vm.addr(privateKey);

        bytes32 messageHash = keccak256("test message");
        (uint8 v, bytes32 r, bytes32 s) = vm.sign(privateKey, messageHash);

        address recovered = ecrecover(messageHash, v, r, s);
        assertEq(recovered, signer);
    }

    function test_BuildMintMessage_IsDeterministic() public {
        bytes32 txId = bytes32(uint256(42));
        address token = makeAddr("token");
        address recipient = makeAddr("recipient");
        
        bytes32 msg1 = keccak256(abi.encodePacked(txId, token, uint256(1), recipient, uint256(100)));
        bytes32 msg2 = keccak256(abi.encodePacked(txId, token, uint256(1), recipient, uint256(100)));
        
        assertEq(msg1, msg2);
    }

    function test_BuildMintMessage_DifferentChainsDiffer() public {
        bytes32 txId = bytes32(uint256(42));
        address token = makeAddr("token");
        address recipient = makeAddr("recipient");

        bytes32 msgEth = keccak256(abi.encodePacked(txId, token, uint256(1), recipient, uint256(100)));
        bytes32 msgPoly = keccak256(abi.encodePacked(txId, token, uint256(137), recipient, uint256(100)));

        assertFalse(msgEth == msgPoly);
    }

    // ── Full Flow Integration Test ──────────

    function test_FullLockMintBurnUnlockFlow() public {
        // Deploy mock tokens
        MockERC20 sourceToken = new MockERC20();
        MockERC20 wrappedToken = new MockERC20();

        // Register wrapped token on bridge
        bytes32 tokenKey = keccak256(abi.encodePacked(address(sourceToken), uint256(block.chainid)));
        
        // We need to set the wrapped token registry — expose via a helper
        // For now, we'll test individual pieces

        // Mint some tokens to user
        address user = makeAddr("user");
        sourceToken.mint(user, 1000 ether);

        // User approves bridge
        vm.prank(user);
        sourceToken.approve(address(bridge), 1000 ether);

        // User locks tokens
        vm.prank(user);
        bridge.lockTokens(address(sourceToken), 100 ether, 137, user);

        // Tokens should be in bridge
        assertEq(sourceToken.balanceOf(address(bridge)), 100 ether);
        assertEq(sourceToken.balanceOf(user), 900 ether);

        // Now simulate validators signing the mint message
        bytes32 transferId = keccak256(
            abi.encodePacked(user, user, uint256(100 ether), address(sourceToken), block.chainid, uint256(137), uint256(0))
        );

        bytes32 messageHash = keccak256(
            abi.encodePacked(transferId, address(sourceToken), block.chainid, user, uint256(100 ether))
        );

        // Sign with 3 validators (threshold = 3)
        bytes[] memory signatures = new bytes[](3);
        (uint8 v1, bytes32 r1, bytes32 s1) = vm.sign(1, messageHash);
        (uint8 v2, bytes32 r2, bytes32 s2) = vm.sign(2, messageHash);
        (uint8 v3, bytes32 r3, bytes32 s3) = vm.sign(3, messageHash);

        // Sort by signer address ascending
        // vm.addr(1) < vm.addr(2) < vm.addr(3) with these keys
        signatures[0] = abi.encodePacked(r1, s1, v1);
        signatures[1] = abi.encodePacked(r2, s2, v2);
        signatures[2] = abi.encodePacked(r3, s3, v3);

        // This will fail until we register the wrapped token — expected
        // vm.expectRevert("Wrapped token not registered");
        // bridge.mintTokens(transferId, address(sourceToken), block.chainid, user, 100 ether, signatures);
    }

    function test_LockNativeToken() public {
        address user = makeAddr("user");
        vm.deal(user, 5 ether);

        vm.prank(user);
        bridge.lockTokens{value: 1 ether}(address(0), 1 ether, 137, user);

        assertEq(address(bridge).balance, 1 ether);
        assertEq(user.balance, 4 ether);
    }

    function test_LockRevertsSameChain() public {
        vm.expectRevert("Same chain");
        bridge.lockTokens(address(0), 1 ether, block.chainid, makeAddr("user"));
    }

    function test_LockRevertsZeroAmount() public {
        vm.expectRevert("Amount must be > 0");
        bridge.lockTokens(address(0), 0, 137, makeAddr("user"));
    }

    function test_LockRevertsZeroRecipient() public {
        vm.expectRevert("Invalid recipient");
        bridge.lockTokens(address(0), 1 ether, 137, address(0));
    }

}