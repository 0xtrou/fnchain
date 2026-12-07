// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Test contract for evm.vm.execute (written for Snapfzz, not a third-party
/// contract). Storage layout is fixed so vectors can preset it:
/// slot 0 count, slot 1 owner, slot 2 cap, slot 3 bumps mapping.
contract VmCounter {
    uint256 public count;
    address public owner;
    uint256 public cap;
    mapping(address => uint256) public bumps;

    event Incremented(address indexed by, uint256 newCount);
    error CapReached(uint256 cap);

    constructor(uint256 cap_) payable {
        cap = cap_;
        owner = msg.sender;
    }

    function increment() external returns (uint256) {
        return _add(1);
    }

    function add(uint256 n) external returns (uint256) {
        return _add(n);
    }

    function _add(uint256 n) internal returns (uint256) {
        uint256 next = count + n;
        if (cap != 0 && next > cap) revert CapReached(cap);
        count = next;
        bumps[msg.sender] += 1;
        emit Incremented(msg.sender, next);
        return next;
    }

    function requireNonZero(uint256 n) external pure returns (uint256) {
        require(n != 0, "zero not allowed");
        return n;
    }

    function divide(uint256 a, uint256 b) external pure returns (uint256) {
        return a / b;
    }

    function context()
        external
        view
        returns (address sender, uint256 number, uint256 time, uint256 chain, address miner, uint256 fee, uint256 random)
    {
        return (msg.sender, block.number, block.timestamp, block.chainid, block.coinbase, block.basefee, block.prevrandao);
    }

    function deposit() external payable {
        bumps[msg.sender] += msg.value;
    }

    function callOther(address target, bytes calldata data) external returns (bool ok, bytes memory ret) {
        (ok, ret) = target.call(data);
    }

    function invalidOpcode() external pure {
        assembly {
            invalid()
        }
    }

    function loop(uint256 n) external pure returns (uint256 sum) {
        for (uint256 i = 0; i < n; i++) {
            sum += i;
        }
    }

    function hashIt(bytes calldata data) external pure returns (bytes32) {
        return keccak256(data);
    }

    function balanceOfAddress(address a) external view returns (uint256) {
        return a.balance;
    }
}
