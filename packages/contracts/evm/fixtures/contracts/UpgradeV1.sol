// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Test implementation for evm.storage.diff: the version that is live.
contract Vault {
    address public owner;
    uint128 public fee;
    uint128 public limit;
    mapping(address => uint256) public deposits;
    uint256[] public history;
    bool public paused;

    function setFee(uint128 fee_) external {
        fee = fee_;
    }
}
