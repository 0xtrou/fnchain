// Compiles LogsEmitter.sol and MerkleClaim.sol with Foundry (`forge`) and writes
// artifacts/<Name>.json ({ abi, bytecode }), which the on-chain tests deploy to a
// local anvil chain. The artifacts are committed, so the tests need only `anvil`.
//
//   bun packages/contracts/evm/fixtures/build-jobs-contracts.ts
import { cpSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const here = import.meta.dir;
const names = ['LogsEmitter', 'MerkleClaim'];
const work = mkdtempSync(join(tmpdir(), 'fnchain-contracts-'));
mkdirSync(join(work, 'src'));
for (const n of names) cpSync(join(here, 'contracts', `${n}.sol`), join(work, 'src', `${n}.sol`));
writeFileSync(
  join(work, 'foundry.toml'),
  '[profile.default]\nsrc = "src"\nout = "out"\nsolc = "0.8.28"\nevm_version = "cancun"\nbytecode_hash = "none"\ncbor_metadata = false\n',
);
const build = Bun.spawnSync(['forge', 'build', '--root', work], { stdout: 'inherit', stderr: 'inherit' });
if (build.exitCode !== 0) process.exit(build.exitCode ?? 1);
mkdirSync(join(here, 'artifacts'), { recursive: true });
for (const n of names) {
  const a = JSON.parse(readFileSync(join(work, 'out', `${n}.sol`, `${n}.json`), 'utf8'));
  const out = { abi: a.abi, bytecode: a.bytecode.object };
  writeFileSync(join(here, 'artifacts', `${n}.json`), `${JSON.stringify(out, null, 2)}\n`);
  console.log(`wrote artifacts/${n}.json (${(out.bytecode.length - 2) / 2} bytes of init code)`);
}
