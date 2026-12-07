// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

/// Test contract for evm.logs.export (packages/evm/core/tests/jobs_onchain.rs).
/// It emits known events so that the export can be checked against what was sent.
contract LogsEmitter {
    event Transfer(address indexed from, address indexed to, uint256 value);
    event Note(uint256 indexed id, string text, bytes32 tag, bool flag);
    event Batch(address indexed sender, uint256[] amounts);

    function transfer(address to, uint256 value) external {
        emit Transfer(msg.sender, to, value);
    }

    function note(uint256 id, string calldata text, bytes32 tag, bool flag) external {
        emit Note(id, text, tag, flag);
    }

    function batch(uint256[] calldata amounts) external {
        emit Batch(msg.sender, amounts);
    }
}
