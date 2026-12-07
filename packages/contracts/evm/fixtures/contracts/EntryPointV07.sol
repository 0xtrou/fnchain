// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Test double for the ERC-4337 v0.7 EntryPoint (PackedUserOperation).
contract EntryPointV07 {
    struct PackedUserOperation {
        address sender;
        uint256 nonce;
        bytes initCode;
        bytes callData;
        bytes32 accountGasLimits;
        uint256 preVerificationGas;
        bytes32 gasFees;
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

    function getUserOpHash(PackedUserOperation calldata op) external view returns (bytes32) {
        bytes32 inner = keccak256(
            abi.encode(
                op.sender,
                op.nonce,
                keccak256(op.initCode),
                keccak256(op.callData),
                op.accountGasLimits,
                op.preVerificationGas,
                op.gasFees,
                keccak256(op.paymasterAndData)
            )
        );
        return keccak256(abi.encode(inner, address(this), block.chainid));
    }
}
