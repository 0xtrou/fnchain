import path from "node:path";
import type { NextConfig } from "next";

const root = path.join(import.meta.dirname, "../..");

const config: NextConfig = {
  // The pricing and catalog JSON live in sibling workspace packages.
  outputFileTracingRoot: root,
  turbopack: { root },
  poweredByHeader: false,
  // The local stack (scripts/dev.ts) serves the site on 127.0.0.1 as well as localhost.
  allowedDevOrigins: ["127.0.0.1", "localhost"],
};

export default config;
