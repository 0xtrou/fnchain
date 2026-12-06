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
    // evm RPC APIs (fee.l2, proof.verify, abi.openapi, aa.userop)
    UNSUPPORTED_NETWORK = "evm.unsupported_network", InvalidInput, retryable: false, since: "0.1.0",
        title: "Network is not supported by this API",
        description: "The network is a supported EVM network, but this API has no way to read what it needs there: `evm.fee.l2` needs a network with a known L1 data fee oracle (OP stack, Scroll or Arbitrum).",
        fix: "Send a network the API lists in its description, for example `evm:10`, `evm:8453` or `evm:42161`.";
    UNSUPPORTED_PROOF_TYPE = "evm.unsupported_proof_type", InvalidInput, retryable: false, since: "0.1.0",
        title: "Proof type is not supported",
        description: "`evm.proof.verify` checks Merkle-Patricia proofs: `account` and `storage` proofs from eth_getProof, and a generic `trie` proof. Zero-knowledge proofs are not verified.",
        fix: "Set `proof_type` to `account`, `storage` or `trie`.";
    BAD_NODE_RESPONSE = "evm.bad_node_response", UpstreamUnavailable, retryable: true, since: "0.1.0",
        title: "The node answered with something unexpected",
        description: "The node returned a result that does not have the shape the JSON-RPC method promises, for example a call result that is not hex or a block without a state root. This usually means the URL points at a node on another network or at a non-standard endpoint.",
        fix: "Retry. If it keeps failing, the node configured for this network is not a standard EVM JSON-RPC endpoint.";
    INVALID_USER_OP = "evm.invalid_user_op", InvalidInput, retryable: false, since: "0.1.0",
        title: "UserOperation is not valid",
        description: "The UserOperation mixes fields of two EntryPoint versions, has a paymaster field without its parts, has a field of the wrong size, or lacks a value that was not filled in.",
        fix: "Send the fields of one version: v0.6 uses `init_code` and `paymaster_and_data`; v0.7 uses `factory`, `factory_data` and the `paymaster_*` fields. Send every gas and fee value, or list it in `fill`.";
    // evm pure APIs (vm, bls, route, diagram, sdk, natspec)
    INVALID_SOURCE = "evm.invalid_source", InvalidInput, retryable: false, since: "0.1.0",
        title: "Solidity source could not be read",
        description: "The source is empty, larger than 512 KiB, has braces that do not match, or holds no contract, interface or library.",
        fix: "Send the Solidity source text of one or more files, with each contract body in braces. Imports are not followed: paste the files you want drawn or documented.";
    INVALID_NATSPEC = "evm.invalid_natspec", InvalidInput, retryable: false, since: "0.1.0",
        title: "NatSpec JSON is not valid",
        description: "`userdoc` and `devdoc` must be the JSON objects solc writes: `methods`, `events`, `errors` and `stateVariables` are objects keyed by signature or name.",
        fix: "Send the `userdoc` and `devdoc` objects from solc's output unchanged.";
    INVALID_BLS_POINT = "evm.invalid_bls_point", InvalidInput, retryable: false, since: "0.1.0",
        title: "BLS key or signature is not a valid point",
        description: "A BLS12-381 public key (48 bytes) or signature (96 bytes) is not a compressed point on the curve in the prime-order subgroup, or a public key is the point at infinity.",
        fix: "Send the compressed encoding exactly as Ethereum clients produce it: 48-byte public keys and 96-byte signatures as 0x hex, with the compression flag set.";
    VM_LIMIT_EXCEEDED = "evm.vm_limit_exceeded", InvalidInput, retryable: false, since: "0.1.0",
        title: "EVM call is over a limit",
        description: "The call asks for more than one request may use: gas above 30,000,000, code above 49,152 bytes, calldata above 128 KiB, more than 64 accounts or 4,096 storage slots.",
        fix: "Send less state: only the accounts and slots the call reads, and a lower gas limit. The `field` property names the limit.";
    VM_INVALID_TRANSACTION = "evm.vm_invalid_transaction", InvalidInput, retryable: false, since: "0.1.0",
        title: "EVM call cannot start",
        description: "The EVM refused the call before running any code: the gas limit does not cover the intrinsic gas of the calldata, the caller cannot pay `value`, the nonce does not match, or the init code is too large for the hardfork.",
        fix: "Raise `gas_limit`, give the caller (`from`) a balance in `state`, or shorten the code and calldata. The message says which rule failed.";
    // evm container APIs (compile, decompile, source.verify, storage.diff)
    UNSUPPORTED_COMPILER = "evm.unsupported_compiler", InvalidInput, retryable: false, since: "0.1.0",
        title: "Compiler version is not available",
        description: "Compilers are fixed when the toolchain image is built; a version that is not in the image cannot be used. The error lists the versions that are.",
        fix: "Send `compiler_version` as one of the versions in the `supported` property, for example \"0.8.28\".";
    COMPILATION_FAILED = "evm.compilation_failed", InvalidInput, retryable: false, since: "0.1.0",
        title: "The compiler reported errors in the sources",
        description: "The sources do not compile with the chosen compiler version and settings: a syntax or type error, a missing import, or a feature the version does not have. The `errors` property holds the compiler's messages with their locations.",
        fix: "Fix the errors listed in `errors`, include every imported file in `sources`, and pick the compiler version the sources were written for.";
    COMPILE_TIMEOUT = "evm.source.compile_timeout", JobFailed, retryable: false, since: "0.1.0",
        title: "Compilation took too long",
        description: "The compiler did not finish within 20 seconds, so it was stopped. Very large projects and the Yul IR pipeline (`via_ir`) can exceed this.",
        fix: "Send fewer or smaller files, turn `via_ir` off, or compile with the optimizer off.";
    COMPILE_OUTPUT_TOO_LARGE = "evm.source.compile_output_too_large", JobFailed, retryable: false, since: "0.1.0",
        title: "Compiler output is too large",
        description: "The compiler produced more than 16 MiB of output, which is more than one response can carry.",
        fix: "Compile fewer contracts in one request.";
    CONTRACT_NOT_FOUND = "evm.contract_not_found", InvalidInput, retryable: false, since: "0.1.0",
        title: "Contract is not in the compiler output",
        description: "No deployable contract has this name in the compiled sources. Interfaces and abstract contracts have no bytecode. A name that exists in several files is ambiguous.",
        fix: "Send the contract name as `Name`, or as `path/File.sol:Name` when two files declare the same name.";
    NO_CODE_AT_ADDRESS = "evm.no_code_at_address", InvalidInput, retryable: false, since: "0.1.0",
        title: "No contract code at this address",
        description: "The node returned empty code for the address: it is an account without code, a contract that was destroyed, or the wrong network.",
        fix: "Check the address and the `network`. Send `bytecode` instead if you have the runtime code.";
    BYTECODE_TOO_LARGE = "evm.bytecode_too_large", InvalidInput, retryable: false, since: "0.1.0",
        title: "Bytecode is too large",
        description: "Runtime bytecode is at most 49,152 bytes (twice the EIP-170 limit of 24,576, for init code and future limits). The input is empty or larger.",
        fix: "Send the runtime bytecode of one contract, as returned by eth_getCode.";
    INVALID_STORAGE_LAYOUT = "evm.invalid_storage_layout", InvalidInput, retryable: false, since: "0.1.0",
        title: "Storage layout is not valid",
        description: "The value is not a solc `storageLayout` object: it needs `storage` (a list of variables with `label`, `slot`, `offset` and `type`) and `types`. Slots and offsets are decimal strings or numbers, and every variable's type must be in `types`.",
        fix: "Send the `storageLayout` from the solc output for each version, or the `storage_layout` field of an `evm.source.compile` result.";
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
