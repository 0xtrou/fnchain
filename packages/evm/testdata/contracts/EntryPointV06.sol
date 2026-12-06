// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Test double for the ERC-4337 v0.6 EntryPoint: the userOpHash and nonce rules
/// of the specification, written independently of the Rust code under test.
contract EntryPointV06 {
    struct UserOperation {
        address sender;
        uint256 nonce;
        bytes initCode;
        bytes callData;
        uint256 callGasLimit;
        uint256 verificationGasLimit;
        uint256 preVerificationGas;
        uint256 maxFeePerGas;
        uint256 maxPriorityFeePerGas;
        bytes paymasterAndData;
        bytes signature;
    }

    mapping(address => mapping(uint192 => uint256)) public nonceSequenceNumber;

    function setNonce(address sender, uint192 key, uint256 sequence) external {
        nonceSequenceNumber[sender][key] = sequence;
    }

    function getNonce(address sender, uint192 key) external view returns (uint256) {
        return nonceSequenceNumber[sender][key] | (uint256(key) << 64);
    }

    function getUserOpHash(UserOperation calldata op) external view returns (bytes32) {
        bytes32 inner = keccak256(
            abi.encode(
                op.sender,
                op.nonce,
                keccak256(op.initCode),
                keccak256(op.callData),
                op.callGasLimit,
                op.verificationGasLimit,
                op.preVerificationGas,
                op.maxFeePerGas,
                op.maxPriorityFeePerGas,
                keccak256(op.paymasterAndData)
            )
        );
        return keccak256(abi.encode(inner, address(this), block.chainid));
    }
}
