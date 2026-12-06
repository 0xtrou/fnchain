// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Stand-in for the OP-stack GasPriceOracle predeploy (and Scroll's
/// L1GasPriceOracle): `getL1Fee(bytes)` over the serialized transaction. The
/// formula is ours and simple so tests can check the API passes it through:
/// fee = 30 gwei * (16 * nonzeroBytes + 4 * zeroBytes + 188).
contract L1FeeOracleMock {
    function getL1Fee(bytes calldata data) external pure returns (uint256) {
        uint256 gas = 188;
        for (uint256 i = 0; i < data.length; i++) {
            gas += data[i] == 0 ? 4 : 16;
        }
        return gas * 30 gwei;
    }
}
