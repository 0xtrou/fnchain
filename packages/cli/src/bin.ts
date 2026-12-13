#!/usr/bin/env node
// The `fnchain` binary.
import { run } from "./main";

// `fnchain logs tail | head` closes the pipe early: stop quietly instead of throwing EPIPE.
for (const s of [process.stdout, process.stderr]) {
  s.on("error", (e: NodeJS.ErrnoException) => {
    if (e.code === "EPIPE") process.exit(0);
    throw e;
  });
}

const code = await run(process.argv.slice(2), {
  env: process.env,
  out: (s) => process.stdout.write(`${s}\n`),
  err: (s) => process.stderr.write(`${s}\n`),
  write: (chunk) => process.stdout.write(chunk),
  isTTY: Boolean(process.stdout.isTTY),
  onSignal: (fn) => {
    process.on("SIGINT", fn);
    return () => process.off("SIGINT", fn);
  },
});
process.exitCode = code;
