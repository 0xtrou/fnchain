// Golden vectors of the live EVM APIs (packages/evm/vectors). Posts build their request and response examples from
// them, so every example is one the release gate runs against the code. A renamed vector fails the build.
import amm from "../../../evm/vectors/evm.amm.quote.v1.json";
import calldata from "../../../evm/vectors/evm.calldata.encode.v1.json";
import codec from "../../../evm/vectors/evm.codec.rlp-ssz.v1.json";
import liquidation from "../../../evm/vectors/evm.liquidation.price.v1.json";
import sig from "../../../evm/vectors/evm.sig.verify.v1.json";
import storage from "../../../evm/vectors/evm.storage.slot.v1.json";
import batch from "../../../evm/vectors/evm.tx.batch.v1.json";
import decode from "../../../evm/vectors/evm.tx.decode.v1.json";
import hook from "../../../evm/vectors/evm.uniswap-v4.hook-salt.v1.json";

export type Vector = {
  name: string;
  input: Record<string, unknown>;
  output?: Record<string, unknown>;
  error?: string;
  source?: string;
  rpc?: unknown[];
};

const files = {
  "evm.amm.quote": amm,
  "evm.calldata.encode": calldata,
  "evm.codec.rlp-ssz": codec,
  "evm.liquidation.price": liquidation,
  "evm.sig.verify": sig,
  "evm.storage.slot": storage,
  "evm.tx.batch": batch,
  "evm.tx.decode": decode,
  "evm.uniswap-v4.hook-salt": hook,
} as unknown as Record<string, Vector[]>;

export type VectorApi = keyof typeof files;

export const vectorApis = Object.keys(files);

export function vectors(api: string): Vector[] {
  const v = files[api];
  if (!v) throw new Error(`No vectors for ${api}`);
  return v;
}

export function vec(api: string, name: string): Vector & { output: Record<string, unknown> } {
  const v = vectors(api).find((x) => x.name === name);
  if (!v?.output) throw new Error(`Vector ${api} / ${name} not found or has no output`);
  return v as Vector & { output: Record<string, unknown> };
}

export function failing(api: string, name: string): Vector & { error: string } {
  const v = vectors(api).find((x) => x.name === name);
  if (!v?.error) throw new Error(`Error vector ${api} / ${name} not found`);
  return v as Vector & { error: string };
}
