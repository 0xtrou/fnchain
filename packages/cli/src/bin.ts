#!/usr/bin/env node
// The `snapfzz` binary.
import { run } from "./main";

const code = await run(process.argv.slice(2), {
  env: process.env,
  out: (s) => process.stdout.write(`${s}\n`),
  err: (s) => process.stderr.write(`${s}\n`),
  isTTY: Boolean(process.stdout.isTTY),
  onSignal: (fn) => {
    process.on("SIGINT", fn);
    return () => process.off("SIGINT", fn);
  },
});
process.exitCode = code;
