// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Stand-in for Arbitrum's NodeInterface (a virtual contract at 0xC8).
/// gasEstimateForL1 = 2000 + 3 * data.length (+ 500 for a deployment), in L2
/// gas units; the L2 base fee is 0.1 gwei.
contract NodeInterfaceMock {
    function gasEstimateL1Component(address, bool contractCreation, bytes calldata data)
        external
        pure
        returns (uint64 gasEstimateForL1, uint256 baseFee, uint256 l1BaseFeeEstimate)
    {
        gasEstimateForL1 = uint64(2000 + 3 * data.length + (contractCreation ? 500 : 0));
        baseFee = 0.1 gwei;
        l1BaseFeeEstimate = 20 gwei;
    }
}
