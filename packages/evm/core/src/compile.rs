//! `evm.source.compile`: compile Solidity or Vyper sources with a pinned compiler in
//! the toolchain container and return the ABI, bytecode and storage layout.

use crate::errors;
use crate::toolchain::{self, Compiled, CompilerInfo, Diagnostic, Job};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::ApiResult;
use snapfzz_shared_engine::{Api, Ctx};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CompileOutput {
    pub compiler: CompilerInfo,
    /// Every contract with bytecode, sorted by source file and name. Interfaces and abstract contracts are left out.
    pub contracts: Vec<Compiled>,
    /// Compiler warnings. Errors fail the call instead.
    pub warnings: Vec<Diagnostic>,
    pub summary: String,
}

pub async fn compile(input: Job, ctx: Ctx) -> ApiResult<CompileOutput> {
    let done = toolchain::compile(&ctx, &input).await?;
    let names: Vec<&str> = done.contracts.iter().map(|c| c.name.as_str()).collect();
    let summary = format!(
        "Compiled {} contract(s) with {} {}: {}.",
        done.contracts.len(),
        done.compiler.language,
        done.compiler.version,
        names.join(", ")
    );
    Ok(CompileOutput {
        compiler: done.compiler,
        contracts: done.contracts,
        warnings: done
            .diagnostics
            .into_iter()
            .filter(|d| d.severity != "error")
            .collect(),
        summary,
    })
}

/// `evm.source.compile` 1.0.0.
pub fn compile_v1() -> Api {
    Api::builder::<Job, CompileOutput>("evm.source.compile", "1.0.0")
        .summary("Compile Solidity or Vyper")
        .description("Compiles the given sources with one pinned compiler version and returns each contract's ABI, creation and runtime bytecode, function selectors, storage layout (Solidity), immutable and library references and the decoded metadata trailer. The compiler runs in a container with no network; imports must be in `sources`. Compiler versions are fixed in the image: Solidity 0.5.17 to 0.8.39 (13 versions) and Vyper 0.3.10 and 0.4.3. A compile stops after 20 seconds.")
        .errors(&[
            &errors::UNSUPPORTED_COMPILER,
            &errors::COMPILATION_FAILED,
            &errors::COMPILE_TIMEOUT,
            &errors::COMPILE_OUTPUT_TOO_LARGE,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_HEX,
        ])
        .vectors(include_str!("../../vectors/evm.source.compile.v1.json"))
        .handler_async(compile)
}
