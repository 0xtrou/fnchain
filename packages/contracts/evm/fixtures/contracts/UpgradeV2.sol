// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Safe upgrade of Vault: the old variables keep their slots and offsets, and
/// new variables are appended at the end.
contract Vault {
    address public owner;
    uint128 public fee;
    uint128 public limit;
    mapping(address => uint256) public deposits;
    uint256[] public history;
    bool public paused;
    address public treasury;
    uint64 public lastUpdate;

    function setFee(uint128 fee_) external {
        fee = fee_;
        lastUpdate = uint64(block.timestamp);
    }
}
