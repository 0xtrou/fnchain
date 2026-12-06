// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

/// MerkleDistributor-style claim contract for evm.merkle.distribution
/// (packages/evm/core/tests/jobs_onchain.rs). The leaf and the pair order are the
/// ones of OpenZeppelin's StandardMerkleTree and MerkleProof.verify, written here
/// so that the test depends on no third-party contract.
contract MerkleClaim {
    bytes32 public immutable root;
    mapping(address => bool) public claimed;
    uint256 public totalClaimed;

    event Claimed(address indexed account, uint256 amount);

    constructor(bytes32 root_) {
        root = root_;
    }

    function leafOf(address account, uint256 amount) public pure returns (bytes32) {
        return keccak256(bytes.concat(keccak256(abi.encode(account, amount))));
    }

    function verify(bytes32[] calldata proof, bytes32 leaf) public view returns (bool) {
        bytes32 computed = leaf;
        for (uint256 i = 0; i < proof.length; i++) {
            bytes32 p = proof[i];
            computed = computed <= p
                ? keccak256(abi.encodePacked(computed, p))
                : keccak256(abi.encodePacked(p, computed));
        }
        return computed == root;
    }

    function claim(address account, uint256 amount, bytes32[] calldata proof) external {
        require(!claimed[account], "already claimed");
        require(verify(proof, leafOf(account, amount)), "invalid proof");
        claimed[account] = true;
        totalClaimed += amount;
        emit Claimed(account, amount);
    }
}
