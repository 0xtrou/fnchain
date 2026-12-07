// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Same name and interface as VerifyToken, with one changed rule: mint has no
/// cap check. Compiles to different runtime code, so verification must fail.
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
