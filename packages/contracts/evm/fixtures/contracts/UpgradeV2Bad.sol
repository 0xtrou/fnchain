// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Unsafe upgrade of Vault: `treasury` is inserted after `owner`, which moves
/// `fee` and `limit`; `deposits` changes its value type; `paused` is removed.
contract Vault {
    address public owner;
    address public treasury;
    uint128 public fee;
    uint128 public limit;
    mapping(address => uint128) public deposits;
    uint256[] public history;
}
