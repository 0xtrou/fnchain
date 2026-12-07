// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// A contract with known storage for eth_getProof tests.
/// slot 0: number, slot 1: owner, slot 2: base of the balances mapping.
contract StorageFixture {
    uint256 public number;
    address public owner;
    mapping(address => uint256) public balances;

    function set(uint256 n, address o) external {
        number = n;
        owner = o;
    }

    function setBalance(address who, uint256 amount) external {
        balances[who] = amount;
    }
}
