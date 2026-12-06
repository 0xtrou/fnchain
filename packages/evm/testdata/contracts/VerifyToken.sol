// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Test contract for evm.compile, evm.decompile and evm.source.verify.
/// Written for Snapfzz tests only. It has an immutable, a mapping, an event
/// and a payable function, so each part of the analysis has something to find.
contract VerifyToken {
    event Transfer(address indexed from, address indexed to, uint256 value);

    address public immutable owner;
    uint256 public immutable cap;
    uint256 public totalSupply;
    mapping(address => uint256) public balanceOf;

    constructor(uint256 cap_) {
        owner = msg.sender;
        cap = cap_;
    }

    function mint(address to, uint256 amount) external {
        require(msg.sender == owner, "not owner");
        require(totalSupply + amount <= cap, "cap");
        totalSupply += amount;
        balanceOf[to] += amount;
        emit Transfer(address(0), to, amount);
    }

    function transfer(address to, uint256 amount) external returns (bool) {
        balanceOf[msg.sender] -= amount;
        balanceOf[to] += amount;
        emit Transfer(msg.sender, to, amount);
        return true;
    }

    function donate() external payable {}
}
