// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// Minimal EIP-1271 wallet for tests. One owner in slot 0. A signature is valid
/// when it is a 65-byte ECDSA signature by the owner; any other length reverts,
/// so tests cover "wallet accepts", "wallet rejects" and "wallet reverts".
contract Wallet1271 {
    address public owner;

    function setOwner(address newOwner) external {
        owner = newOwner;
    }

    function isValidSignature(bytes32 hash, bytes calldata signature) external view returns (bytes4) {
        require(signature.length == 65, "bad signature length");
        bytes32 r = bytes32(signature[0:32]);
        bytes32 s = bytes32(signature[32:64]);
        uint8 v = uint8(signature[64]);
        address signer = ecrecover(hash, v, r, s);
        return signer != address(0) && signer == owner ? bytes4(0x1626ba7e) : bytes4(0xffffffff);
    }
}
