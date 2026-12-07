# `evm.contract_not_found`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Contract is not in the compiler output.**

No deployable contract has this name in the compiled sources. Interfaces and abstract contracts have no bytecode. A name that exists in several files is ambiguous.

## What to do

Send the contract name as `Name`, or as `path/File.sol:Name` when two files declare the same name.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.contract_not_found",
    "docs": "https://snapfzz.com/docs/errors/evm.contract_not_found",
    "fix": "Send the contract name as `Name`, or as `path/File.sol:Name` when two files declare the same name.",
    "message": "Contract is not in the compiler output",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
