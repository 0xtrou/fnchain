//! Contract data from `packages/contracts` (ADR-051), as typed constants.
//!
//! `build.rs` reads every `evm/<id>/meta.json` and `abi.json` and the
//! well-known signatures in `evm/signatures.json`, checks them, and generates
//! one constant per contract in [`evm`]. Nothing is parsed at run time, and a
//! constant that no code uses is left out of the binary.

pub use alloy_primitives::Address;

/// A function in a contract's ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Function {
    /// Canonical signature, for example `transfer(address,uint256)`.
    pub signature: &'static str,
    /// First 4 bytes of the keccak256 of `signature`, computed at build time.
    pub selector: [u8; 4],
    /// The ABI fragment, minified JSON.
    pub json: &'static str,
}

/// An event in a contract's ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub signature: &'static str,
    /// keccak256 of `signature` (topic 0 of a non-anonymous event).
    pub topic: [u8; 32],
    pub json: &'static str,
}

/// A custom error in a contract's ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomError {
    pub signature: &'static str,
    pub selector: [u8; 4],
    pub json: &'static str,
}

/// One contract folder: `evm/<id>/meta.json` and its optional `abi.json`.
#[derive(Debug, Clone, Copy)]
pub struct Contract {
    pub id: &'static str,
    pub name: &'static str,
    /// `contract`, `interface`, `predeploy` or `library`.
    pub kind: &'static str,
    /// The EIP or ERC it implements, when there is one.
    pub standard: Option<&'static str>,
    pub version: &'static str,
    /// The `"*"` address: the same on every chain where it is deployed.
    pub everywhere: Option<Address>,
    /// Chains (decimal chain id) with their own address.
    pub addresses: &'static [(&'static str, Address)],
    pub functions: &'static [Function],
    pub events: &'static [Event],
    pub errors: &'static [CustomError],
    /// The whole ABI, minified JSON; `[]` when the folder has none.
    pub abi: &'static str,
}

impl Contract {
    /// The address on `chain_id` (decimal): the chain's own entry, else the `"*"` one.
    pub fn address(&self, chain_id: &str) -> Option<Address> {
        self.addresses
            .iter()
            .find(|(c, _)| *c == chain_id)
            .map(|(_, a)| *a)
            .or(self.everywhere)
    }

    /// Whether `chain_id` has its own entry in `addresses`.
    pub fn lists_chain(&self, chain_id: &str) -> bool {
        self.addresses.iter().any(|(c, _)| *c == chain_id)
    }

    /// A function by canonical signature.
    pub fn function(&self, signature: &str) -> Option<&'static Function> {
        self.functions.iter().find(|f| f.signature == signature)
    }

    /// An event by canonical signature.
    pub fn event(&self, signature: &str) -> Option<&'static Event> {
        self.events.iter().find(|e| e.signature == signature)
    }
}

/// A signature `evm.bytecode.decompile` names without an ABI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Known {
    pub signature: &'static str,
    /// A contract folder whose ABI holds the signature, or a key of `sources` in signatures.json.
    pub from: &'static str,
}

/// A well-known proxy storage slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub name: &'static str,
    /// 32 bytes, 0x hex.
    pub slot: &'static str,
    /// The contract folder of the standard that defines it.
    pub from: &'static str,
    /// The string whose keccak256 gives the slot.
    pub preimage: &'static str,
    /// Whether the slot is that hash minus one (ERC-1967).
    pub minus_one: bool,
}

/// EVM contracts, one constant per folder in `packages/contracts/evm`.
pub mod evm {
    use super::{Address, Contract, CustomError, Event, Function, Known, Slot};
    include!(concat!(env!("OUT_DIR"), "/evm.rs"));
}

#[cfg(test)]
mod tests;
