// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// @title Minimal token interface
/// @notice The calls every token supports.
interface IToken {
    /// @notice Emitted when tokens move.
    /// @param from sender
    /// @param to receiver
    /// @param value amount moved
    event Transfer(address indexed from, address indexed to, uint256 value);

    /// @notice Move tokens to another account.
    /// @param to receiver
    /// @param value amount to move
    /// @return ok true when the transfer worked
    function transfer(address to, uint256 value) external returns (bool ok);

    /// @notice Balance of an account.
    /// @param owner the account
    /// @return balance tokens held
    function balanceOf(address owner) external view returns (uint256 balance);
}

abstract contract Ownable {
    address public owner;
    error NotOwner(address caller);

    modifier onlyOwner() {
        if (msg.sender != owner) revert NotOwner(msg.sender);
        _;
    }

    constructor() {
        owner = msg.sender;
    }

    function _checkOwner() internal view returns (bool) {
        return msg.sender == owner;
    }
}

/// @title Simple token
/// @author Snapfzz tests
/// @notice A token with a fixed supply.
/// @dev Balances are plain mappings. No allowances.
contract DocsToken is IToken, Ownable {
    /// @notice Total supply.
    uint256 public constant TOTAL = 1_000_000;
    mapping(address => uint256) public balances;
    error Insufficient(uint256 have, uint256 want);

    constructor() {
        balances[msg.sender] = TOTAL;
    }

    /// @inheritdoc IToken
    function transfer(address to, uint256 value) external returns (bool ok) {
        _move(msg.sender, to, value);
        return true;
    }

    /// @notice Balance of an account.
    /// @param owner_ the account
    /// @return balance tokens held
    function balanceOf(address owner_) external view returns (uint256 balance) {
        return balances[owner_];
    }

    /// @notice Burn tokens held by the owner.
    /// @dev Only the owner may call. Reverts with Insufficient.
    /// @param value amount to burn
    function burn(uint256 value) external onlyOwner {
        _move(msg.sender, address(0), value);
    }

    function undocumented() external pure returns (uint256) {
        return 1;
    }

    function _move(address from, address to, uint256 value) internal {
        if (balances[from] < value) revert Insufficient(balances[from], value);
        balances[from] -= value;
        balances[to] += value;
        emit Transfer(from, to, value);
    }
}
