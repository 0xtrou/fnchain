//! `evm.fee.l2`: what a transaction costs on a rollup. Execution gas is priced
//! like on L1; the data posted to L1 is priced by an oracle that only the chain
//! can answer, so this API reads it with `Ctx::rpc`:
//!
//! - OP stack (Optimism, Base, Blast) and Scroll: the oracle's `getL1Fee(bytes)`.
//! - Arbitrum: NodeInterface `gasEstimateL1Component`, in L2 gas units.

use crate::{abi, errors, node, util};
use alloy_primitives::{Address, U256};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use snapfzz_contracts::{Contract, evm};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::{Api, Ctx};

/// Longest data accepted, in bytes. Larger than any real transaction.
const MAX_DATA: usize = 131_072;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stack {
    Op,
    Scroll,
    Arbitrum,
}

impl Stack {
    /// The contract that prices L1 data on this stack (packages/contracts/evm): the
    /// OP-stack GasPriceOracle predeploy, Scroll's L1GasPriceOracle predeploy, or
    /// Arbitrum's NodeInterface (a virtual contract the node answers for).
    fn oracle(self) -> &'static Contract {
        match self {
            Stack::Op => &evm::OP_GAS_PRICE_ORACLE,
            Stack::Scroll => &evm::SCROLL_L1_GAS_PRICE_ORACLE,
            Stack::Arbitrum => &evm::ARBITRUM_NODE_INTERFACE,
        }
    }
    /// The stack whose oracle lists the chain in packages/contracts.
    fn of(network: &str) -> Option<Stack> {
        let chain = network.strip_prefix("evm:")?;
        [Stack::Op, Stack::Scroll, Stack::Arbitrum]
            .into_iter()
            .find(|s| s.oracle().lists_chain(chain))
    }
    /// The oracle's address on `network`, EIP-55.
    fn oracle_address(self, network: &str) -> ApiResult<String> {
        network
            .strip_prefix("evm:")
            .and_then(|chain| self.oracle().address(chain))
            .map(|a| abi::checksum(&a))
            .ok_or_else(|| ApiError::internal(format!("No oracle address for {network}.")))
    }
    fn name(self) -> &'static str {
        match self {
            Stack::Op => "op_stack",
            Stack::Scroll => "scroll",
            Stack::Arbitrum => "arbitrum",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FeeInput {
    /// A rollup: `evm:10` (Optimism), `evm:8453` (Base), `evm:81457` (Blast), `evm:534352` (Scroll), `evm:42161` (Arbitrum One) or the testnets `evm:84532` and `evm:421614`.
    pub network: String,
    /// The transaction's calldata, 0x hex. Empty (`0x`) for a plain transfer.
    pub data: String,
    /// Where the transaction goes. Without it the transaction is a deployment and `gas_limit` is needed for the execution fee.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// Sender, used only to estimate execution gas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Value in wei, used only to estimate execution gas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Execution gas you already know. Without it, and with `to`, the node estimates it. On Arbitrum this is the L2 execution gas, without the L1 component.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gas_limit: Option<String>,
    /// OP stack and Scroll price the whole unsigned, RLP-serialized transaction. Send it here for an exact L1 fee; without it `data` is priced alone, which is lower.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsigned_tx: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FeeOutput {
    pub network: String,
    /// `op_stack`, `scroll` or `arbitrum`.
    pub stack: String,
    /// Cost of posting the data to L1, in wei.
    pub l1_data_fee_wei: String,
    /// Arbitrum only: the L1 component in L2 gas units (it is already compressed by the chain).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub l1_gas_units: Option<String>,
    /// L2 gas price in wei (`eth_gasPrice`).
    pub l2_gas_price_wei: String,
    /// Execution gas, given or estimated. Absent when it was not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub l2_gas_limit: Option<String>,
    /// `l2_gas_limit` times `l2_gas_price_wei`. Absent when the gas was not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub l2_execution_fee_wei: Option<String>,
    /// L1 data fee plus execution fee. Only the L1 data fee when execution gas was not known.
    pub total_fee_wei: String,
    /// Whether `total_fee_wei` includes the execution fee.
    pub includes_execution: bool,
    /// Size of `data` in bytes.
    pub data_bytes: u64,
    pub zero_bytes: u64,
    pub nonzero_bytes: u64,
    /// L1 calldata gas of `data` at 4 per zero byte and 16 per non-zero byte (EIP-2028), before any compression.
    pub l1_calldata_gas: u64,
    pub summary: String,
}

fn count(data: &[u8]) -> (u64, u64) {
    let zero = data.iter().filter(|b| **b == 0).count() as u64;
    (zero, data.len() as u64 - zero)
}

async fn eth_call(ctx: &Ctx, network: &str, to: &str, call: Vec<u8>) -> ApiResult<Vec<u8>> {
    let params = json!([{ "to": to, "data": util::hex0x(&call) }, "latest"]);
    let v = ctx.rpc(network, "eth_call", params).await?;
    node::data("eth_call", &v)
}

async fn l1_fee_oracle(ctx: &Ctx, network: &str, stack: Stack, tx: &[u8]) -> ApiResult<U256> {
    let f = abi::contract_function(stack.oracle(), "getL1Fee(bytes)")?;
    let call = abi::encode_call(&f, &[json!(util::hex0x(tx))], "args")?;
    let out = eth_call(ctx, network, &stack.oracle_address(network)?, call).await?;
    node::word("eth_call", &out, 0)
}

/// Arbitrum: (gasEstimateForL1, baseFee, l1BaseFeeEstimate).
async fn arbitrum_l1(
    ctx: &Ctx,
    network: &str,
    to: Option<&Address>,
    data: &[u8],
) -> ApiResult<(U256, U256)> {
    let f = abi::contract_function(
        Stack::Arbitrum.oracle(),
        "gasEstimateL1Component(address,bool,bytes)",
    )?;
    let target = to.map_or_else(|| abi::checksum(&Address::ZERO), abi::checksum);
    let args = [json!(target), json!(to.is_none()), json!(util::hex0x(data))];
    let call = abi::encode_call(&f, &args, "args")?;
    let oracle = Stack::Arbitrum.oracle_address(network)?;
    let out = eth_call(ctx, network, &oracle, call).await?;
    Ok((
        node::word("eth_call", &out, 0)?,
        node::word("eth_call", &out, 1)?,
    ))
}

pub async fn l2(input: FeeInput, ctx: Ctx) -> ApiResult<FeeOutput> {
    node::check_network("network", &input.network)?;
    let stack = Stack::of(&input.network).ok_or_else(|| {
        ApiError::new(
            &errors::UNSUPPORTED_NETWORK,
            "L2 fees are available on evm:10, evm:8453, evm:81457, evm:534352, evm:42161 and the testnets evm:84532 and evm:421614.",
        )
        .with_field("network")
    })?;
    let data = util::hex_bytes("data", &input.data)?;
    if data.len() > MAX_DATA {
        return Err(ApiError::invalid(
            "data",
            format!("At most {MAX_DATA} bytes of data."),
        ));
    }
    let tx = match input.unsigned_tx.as_deref() {
        Some(t) => {
            let b = util::hex_bytes("unsigned_tx", t)?;
            if b.len() > MAX_DATA {
                return Err(ApiError::invalid(
                    "unsigned_tx",
                    format!("At most {MAX_DATA} bytes."),
                ));
            }
            b
        }
        None => data.clone(),
    };
    let to = input
        .to
        .as_deref()
        .map(|a| util::address("to", a))
        .transpose()?;
    let from = input
        .from
        .as_deref()
        .map(|a| util::address("from", a))
        .transpose()?;
    let value = input
        .value
        .as_deref()
        .map(|v| util::u256("value", v))
        .transpose()?;
    let given_gas = input
        .gas_limit
        .as_deref()
        .map(|g| util::u256("gas_limit", g))
        .transpose()?;
    let net = input.network.as_str();

    let (l1_fee, l1_units) = match stack {
        Stack::Op | Stack::Scroll => (l1_fee_oracle(&ctx, net, stack, &tx).await?, None),
        Stack::Arbitrum => {
            let (units, base) = arbitrum_l1(&ctx, net, to.as_ref(), &data).await?;
            (units.saturating_mul(base), Some(units))
        }
    };
    let price = node::quantity(
        "eth_gasPrice",
        &ctx.rpc(net, "eth_gasPrice", json!([])).await?,
    )?;

    let gas = match (given_gas, to) {
        (Some(g), _) => Some(g),
        (None, Some(t)) => {
            let mut call = json!({ "to": abi::checksum(&t), "data": util::hex0x(&data) });
            if let Some(f) = from {
                call["from"] = json!(abi::checksum(&f));
            }
            if let Some(v) = value {
                call["value"] = json!(node::qty_hex(v));
            }
            let est = node::quantity(
                "eth_estimateGas",
                &ctx.rpc(net, "eth_estimateGas", json!([call])).await?,
            )?;
            // Arbitrum's estimate already includes the L1 component.
            Some(est.saturating_sub(l1_units.unwrap_or(U256::ZERO)))
        }
        (None, None) => None,
    };
    let exec = gas.map(|g| g.saturating_mul(price));
    let total = l1_fee.saturating_add(exec.unwrap_or(U256::ZERO));
    let (zero, nonzero) = count(&data);
    let summary = match exec {
        Some(e) => format!(
            "{} wei in total on {}: {} for the L1 data and {} for execution.",
            total, input.network, l1_fee, e
        ),
        None => format!(
            "{} wei for the L1 data on {}. Execution gas was not known, so it is not included.",
            l1_fee, input.network
        ),
    };
    Ok(FeeOutput {
        network: input.network.clone(),
        stack: stack.name().into(),
        l1_data_fee_wei: node::dec(l1_fee),
        l1_gas_units: l1_units.map(node::dec),
        l2_gas_price_wei: node::dec(price),
        l2_gas_limit: gas.map(node::dec),
        l2_execution_fee_wei: exec.map(node::dec),
        total_fee_wei: node::dec(total),
        includes_execution: exec.is_some(),
        data_bytes: data.len() as u64,
        zero_bytes: zero,
        nonzero_bytes: nonzero,
        l1_calldata_gas: zero * 4 + nonzero * 16,
        summary,
    })
}

/// `evm.fee.l2` 1.0.0.
pub fn l2_v1() -> Api {
    Api::builder::<FeeInput, FeeOutput>("evm.fee.l2", "1.0.0")
        .summary("Estimate an L2 transaction fee")
        .description("Prices a transaction on Optimism, Base, Blast, Scroll or Arbitrum: the L1 data fee read from the chain's own oracle (GasPriceOracle, L1GasPriceOracle or NodeInterface), plus the L2 execution fee at the node's gas price. All amounts are integer wei strings with the breakdown. Send `unsigned_tx` on OP stack and Scroll for an exact L1 fee. Needs a node for the network.")
        .errors(&[
            &errors::INVALID_HEX,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_NUMBER,
            &errors::UNSUPPORTED_NETWORK,
            &errors::BAD_NODE_RESPONSE,
            &errors::FORBIDDEN_SECRET,
            &errors::ABI_ARGS_MISMATCH,
            &errors::INVALID_ABI,
        ])
        .vectors(include_str!("../../vectors/evm.fee.l2.v1.json"))
        .handler_async(l2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_bytes() {
        assert_eq!(count(&[0, 0, 1, 2]), (2, 2));
        assert_eq!(count(&[]), (0, 0));
    }

    #[test]
    fn every_rollup_has_a_stack() {
        for n in snapfzz_shared_core::networks::NETWORKS {
            let known = matches!(
                n,
                "evm:10"
                    | "evm:8453"
                    | "evm:81457"
                    | "evm:84532"
                    | "evm:534352"
                    | "evm:42161"
                    | "evm:421614"
            );
            assert_eq!(Stack::of(n).is_some(), known, "{n}");
        }
    }

    #[test]
    fn oracle_addresses_are_the_ones_called_before_the_contracts_package() {
        for (n, want) in [
            ("evm:10", "0x420000000000000000000000000000000000000F"),
            ("evm:81457", "0x420000000000000000000000000000000000000F"),
            ("evm:534352", "0x5300000000000000000000000000000000000002"),
            ("evm:421614", "0x00000000000000000000000000000000000000C8"),
        ] {
            let s = Stack::of(n).expect("stack");
            assert_eq!(s.oracle_address(n).expect("address"), want, "{n}");
        }
    }
}
