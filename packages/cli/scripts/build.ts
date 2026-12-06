// Build dist/ for npm: one bundled, minified ES module per entry point (the CLI has no runtime
// dependencies), the bin with its shebang and execute bit, and type declarations under dist/types.
import { spawnSync } from "node:child_process";
import { chmodSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dir, "..");
const dist = join(root, "dist");
rmSync(dist, { recursive: true, force: true });

const entries: Record<string, string> = {
  bin: "src/bin.ts",
  index: "src/index.ts",
  auth: "src/auth/index.ts",
  builder: "src/builder.ts",
  approvals: "src/approvals.ts",
  tui: "src/tui/index.ts",
  "miner-worker": "src/miner/worker.ts",
};

for (const [name, entry] of Object.entries(entries)) {
  const r = await Bun.build({ entrypoints: [join(root, entry)], outdir: dist, naming: `${name}.js`, target: "node", format: "esm", minify: true, sourcemap: "none" });
  if (!r.success) {
    for (const log of r.logs) console.error(log);
    process.exit(1);
  }
}

const bin = join(dist, "bin.js");
const code = readFileSync(bin, "utf8").replace(/^#!.*\n/, "");
writeFileSync(bin, `#!/usr/bin/env node\n${code}`);
chmodSync(bin, 0o755);

const tsc = spawnSync("bunx", ["tsc", "-p", "tsconfig.build.json"], { cwd: root, stdio: "inherit" });
if (tsc.status !== 0) process.exit(tsc.status ?? 1);
console.log("dist/ built.");
