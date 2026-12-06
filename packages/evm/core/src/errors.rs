//! EVM domain error codes (ADR-020). Every client-visible EVM error is one of
//! these or a platform code from `snapfzz_shared_core::codes`.

snapfzz_shared_core::errors! {
    /// Domain: evm
    INVALID_HEX = "evm.invalid_hex", InvalidInput, retryable: false, since: "0.1.0",
        title: "Input is not valid hex",
        description: "A field that must be 0x-prefixed hex has other characters, an odd number of digits or the wrong length.",
        fix: "Send 0x-prefixed hex with an even number of digits and the length the field expects. The `field` property names it.";
    INVALID_ADDRESS = "evm.invalid_address", InvalidInput, retryable: false, since: "0.1.0",
        title: "Input is not a valid EVM address",
        description: "An address must be 20 bytes of 0x-prefixed hex. Mixed-case addresses must match their EIP-55 checksum.",
        fix: "Send a 0x-prefixed 40-digit address. Use all lowercase if you do not have the checksummed form.";
    INVALID_NUMBER = "evm.invalid_number", InvalidInput, retryable: false, since: "0.1.0",
        title: "Input is not a valid integer",
        description: "Amounts and other integers are strings: decimal digits, or 0x-prefixed hex. Floats, signs where none is allowed and values above the type's range are rejected.",
        fix: "Send the integer in the smallest unit (wei) as a decimal string, for example \"1000000000000000000\".";
    FORBIDDEN_SECRET = "evm.forbidden_secret", Forbidden, retryable: false, since: "0.1.0",
        title: "Input looks like a private key or recovery phrase",
        description: "Snapfzz never accepts private keys, seeds or mnemonics (ADR-006). A field meant for an address, signature or public data held a 32-byte secret-shaped value or a word list shaped like a recovery phrase. Nothing was stored or logged.",
        fix: "Remove the secret from the request and move the funds if the key was exposed. Send only public data: addresses, signatures, unsigned transactions.";
    INVALID_ABI = "evm.invalid_abi", InvalidInput, retryable: false, since: "0.1.0",
        title: "ABI or function signature is not valid",
        description: "The JSON ABI, ABI fragment or human-readable signature could not be parsed, or names a function that is not in it.",
        fix: "Send a JSON ABI array or one function fragment, or a signature such as \"transfer(address,uint256)\". Name the function when the ABI has several.";
    ABI_ARGS_MISMATCH = "evm.abi_args_mismatch", InvalidInput, retryable: false, since: "0.1.0",
        title: "Arguments do not match the function",
        description: "The number of arguments, or a value's type, does not match the function's inputs.",
        fix: "Send one JSON value per input, in order: integers as strings, addresses and bytes as 0x hex, tuples and arrays as JSON arrays.";
    CALLDATA_DECODE_FAILED = "evm.calldata_decode_failed", InvalidInput, retryable: false, since: "0.1.0",
        title: "Calldata does not match the ABI",
        description: "The selector is not in the ABI, or the bytes after it are not a valid ABI encoding of the function's inputs.",
        fix: "Check that the ABI belongs to the contract that received the call, and that the calldata is complete.";
    TX_DECODE_FAILED = "evm.tx_decode_failed", InvalidInput, retryable: false, since: "0.1.0",
        title: "Raw transaction could not be decoded",
        description: "The bytes are not a valid signed transaction: bad RLP, a missing field, extra bytes after the transaction, or an unknown type byte.",
        fix: "Send the signed transaction exactly as returned by eth_getRawTransactionByHash or by the signer, as 0x hex. Supported types: legacy, 0x01, 0x02, 0x03 and 0x04.";
    RLP_DECODE_FAILED = "evm.rlp_decode_failed", InvalidInput, retryable: false, since: "0.1.0",
        title: "Bytes are not valid RLP",
        description: "The data is truncated, uses a non-canonical length or single-byte form, or has bytes after the first item.",
        fix: "Send one complete, canonical RLP item as 0x hex.";
    INVALID_RLP_VALUE = "evm.invalid_rlp_value", InvalidInput, retryable: false, since: "0.1.0",
        title: "Value cannot be RLP encoded",
        description: "RLP encodes byte strings and lists. Each leaf must be 0x hex (bytes), a non-negative decimal string (an integer) or a JSON integer.",
        fix: "Use JSON arrays for lists and 0x hex or decimal strings for leaves.";
    INVALID_SIGNATURE = "evm.invalid_signature", InvalidInput, retryable: false, since: "0.1.0",
        title: "Signature is not valid",
        description: "The signature is not 65 bytes (r, s, v) or 64 bytes (EIP-2098), has an unknown v, or no public key can be recovered from it.",
        fix: "Send the 65-byte signature as 0x hex, with v as 0, 1, 27 or 28.";
    INVALID_TYPED_DATA = "evm.invalid_typed_data", InvalidInput, retryable: false, since: "0.1.0",
        title: "EIP-712 typed data is not valid",
        description: "The typed data must have `types`, `primaryType`, `domain` and `message`, and every value must match its declared type.",
        fix: "Send the same JSON object you passed to eth_signTypedData_v4.";
    INVALID_POOL_STATE = "evm.invalid_pool_state", InvalidInput, retryable: false, since: "0.1.0",
        title: "Pool state is not valid",
        description: "Reserves or liquidity are zero, a price is outside the Uniswap v3 range, the fee is out of range, or the price limit is on the wrong side of the current price.",
        fix: "Read the pool state again (reserves, or slot0 and liquidity) and send it unchanged.";
    INSUFFICIENT_LIQUIDITY = "evm.insufficient_liquidity", InvalidInput, retryable: false, since: "0.1.0",
        title: "Pool cannot fill this amount",
        description: "The requested output is equal to or larger than what the pool holds.",
        fix: "Ask for a smaller output, or split the trade across pools.";
    MATH_OVERFLOW = "evm.math_overflow", InvalidInput, retryable: false, since: "0.1.0",
        title: "Result does not fit in 256 bits",
        description: "The inputs produce an intermediate or final value larger than the contracts allow, so the swap would revert on chain.",
        fix: "Check the units of the inputs: amounts are integers in the smallest unit.";
    INVALID_HOOK_FLAGS = "evm.invalid_hook_flags", InvalidInput, retryable: false, since: "0.1.0",
        title: "Hook permission flags are not valid",
        description: "A flag name is unknown, or a return-delta flag is set without its base flag, which Uniswap v4 rejects.",
        fix: "Use the flag names from Hooks.sol, and set beforeSwap with beforeSwapReturnDelta (and the same for the other return-delta flags).";
    SALT_NOT_FOUND = "evm.salt_not_found", InvalidInput, retryable: false, since: "0.1.0",
        title: "No salt found within the iteration limit",
        description: "None of the salts tried gives an address with the requested flags. Each try has a 1 in 16,384 chance.",
        fix: "Send the returned `next_salt` as `start_salt` to continue the search.";
    TOO_MANY_AUTHORIZATIONS = "evm.too_many_authorizations", InvalidInput, retryable: false, since: "0.1.0",
        title: "Transaction has too many EIP-7702 authorizations",
        description: "Every authorization needs its own signature recovery, so one call decodes at most 32 of them.",
        fix: "Decode a transaction with 32 authorizations or fewer, or split the list across several transactions.";
    TYPE_TOO_COMPLEX = "evm.type_too_complex", InvalidInput, retryable: false, since: "0.1.0",
        title: "ABI or typed-data type is nested too deeply or is too large",
        description: "Type text is at most 4,096 characters and types nest at most 32 levels (arrays and tuples together). EIP-712 typed data has at most 64 struct types, 64 fields each. Real contracts stay far below these.",
        fix: "Flatten the type, or send the part of the ABI or typed data that the call needs.";
    INVALID_POSITION = "evm.invalid_position", InvalidInput, retryable: false, since: "0.1.0",
        title: "Position is not valid",
        description: "Collateral, debt or a threshold is zero or out of range, so no liquidation price exists.",
        fix: "Send non-zero collateral and debt, and a liquidation threshold between 1 and 10000 basis points.";
    DUPLICATE_RECIPIENT = "evm.duplicate_recipient", InvalidInput, retryable: false, since: "0.1.0",
        title: "A recipient appears more than once",
        description: "Each address may have one row in a distribution. Two rows for one address would let it claim twice with different proofs.",
        fix: "Add up the amounts of the repeated address into one row and send the list again.";
    EMPTY_INPUT = "evm.empty_input", InvalidInput, retryable: false, since: "0.1.0",
        title: "The input has no rows",
        description: "The job needs at least one row (or one price point) to work on.",
        fix: "Send at least one row.";
    TOO_MANY_ROWS = "evm.too_many_rows", InvalidInput, retryable: false, since: "0.1.0",
        title: "The input has more rows than one job accepts",
        description: "A Merkle distribution takes up to 500,000 rows and a price series up to 100,000 points per job, so that the work fits in a Worker's memory and time.",
        fix: "Split the input into several jobs.";
    INVALID_CSV = "evm.invalid_csv", InvalidInput, retryable: false, since: "0.1.0",
        title: "The uploaded CSV is not valid",
        description: "Every line must be `address,amount` (a header line is allowed). The `row` property gives the line number.",
        fix: "Fix the named line. Addresses are 0x hex, amounts are non-negative integers in the smallest unit.";
    INVALID_SERIES = "evm.invalid_series", InvalidInput, retryable: false, since: "0.1.0",
        title: "The price series is not valid",
        description: "Prices must be positive decimal numbers, volumes non-negative decimals, and a series needs at least two points.",
        fix: "Send prices and volumes as decimal strings, one point per period, oldest first.";
    INVALID_RANGE = "evm.invalid_range", InvalidInput, retryable: false, since: "0.1.0",
        title: "The price range is not valid",
        description: "The lower price must be above zero and below the upper price.",
        fix: "Send a positive `lower` and an `upper` above it, in the same price unit as the series.";
    INVALID_EVENT = "evm.invalid_event", InvalidInput, retryable: false, since: "0.1.0",
        title: "The event definition is not valid",
        description: "The event must be a Solidity event signature with its parameter names, for example `Transfer(address indexed from, address indexed to, uint256 value)`.",
        fix: "Send the full event signature. Mark indexed parameters with `indexed`.";
    RANGE_TOO_LARGE = "evm.range_too_large", InvalidInput, retryable: false, since: "0.1.0",
        title: "The block range is too large for one job",
        description: "One export covers at most 5,000,000 blocks and at most 800 node requests. The `to_block` must not be before `from_block`.",
        fix: "Export the range in several jobs, or narrow it with the contract address.";
    RANGE_TOO_DENSE = "evm.range_too_dense", UpstreamUnavailable, retryable: false, since: "0.1.0",
        title: "The node refuses even a one-block range",
        description: "The node keeps answering that the result is too large, even for a single block, or the export would need more than 800 node requests.",
        fix: "Use a node plan that allows larger results, or split the export by contract address.";
    WORK_TOO_LARGE = "evm.work_too_large", InvalidInput, retryable: false, since: "0.1.0",
        title: "The job would simulate too much",
        description: "One optimization simulates at most 200,000,000 steps (paths times periods times candidate ranges).",
        fix: "Lower the number of paths, periods or candidate ranges.";
    EXPORT_TOO_LARGE = "evm.export_too_large", InvalidInput, retryable: false, since: "0.1.0",
        title: "The export has too many logs",
        description: "One export holds at most 2,000,000 logs.",
        fix: "Export a shorter block range.";
}

#[cfg(test)]
mod tests {
    #[test]
    fn registry_is_valid() {
        snapfzz_shared_core::error::check_registry(super::ALL).unwrap();
        assert!(super::ALL.iter().all(|d| d.code.starts_with("evm.")));
    }
}
