// Hex, addresses and the two deterministic deployment formulas (EIP-1014 CREATE2 and the CREATE3
// proxy scheme of solmate and Solady). Used to verify every salt a miner reports.
import { keccak256 } from "./keccak";

export const hex = (b: Uint8Array): string => `0x${Buffer.from(b).toString("hex")}`;

const strip = (s: string) => (s.startsWith("0x") || s.startsWith("0X") ? s.slice(2) : s);

/** Exactly `bytes` bytes of hex. */
export function fromHex(s: string, bytes: number, what: string): Uint8Array {
  const h = strip(s);
  if (!/^[0-9a-fA-F]*$/.test(h) || h.length !== bytes * 2) throw new Error(`${what} must be ${bytes} bytes of hex (${bytes * 2} characters after 0x).`);
  return Uint8Array.from(Buffer.from(h, "hex"));
}

/** Any non-empty, even-length hex string (init code). */
export function bytesFromHex(s: string, what: string): Uint8Array {
  const h = strip(s);
  if (h.length === 0 || h.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(h)) throw new Error(`${what} must be hex with an even number of characters.`);
  return Uint8Array.from(Buffer.from(h, "hex"));
}

/** EIP-55 mixed-case address. */
export function checksum(addr: Uint8Array): string {
  const lower = Buffer.from(addr).toString("hex");
  const h = keccak256(new TextEncoder().encode(lower));
  let out = "0x";
  for (let i = 0; i < 40; i++) {
    const nibble = (h[i >> 1]! >> (i % 2 === 0 ? 4 : 0)) & 0xf;
    out += nibble >= 8 ? lower[i]!.toUpperCase() : lower[i]!;
  }
  return out;
}

const cat = (...parts: Uint8Array[]): Uint8Array => {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let o = 0;
  for (const p of parts) {
    out.set(p, o);
    o += p.length;
  }
  return out;
};

/** keccak256(0xff ++ deployer ++ salt ++ initCodeHash)[12:] */
export function create2Address(deployer: Uint8Array, salt: Uint8Array, initCodeHash: Uint8Array): Uint8Array {
  return keccak256(cat(Uint8Array.of(0xff), deployer, salt, initCodeHash)).slice(12);
}

/** The CREATE address of a contract (RLP of [sender, nonce]) for nonces 0 to 127. */
export function createAddress(sender: Uint8Array, nonce: number): Uint8Array {
  if (!Number.isInteger(nonce) || nonce < 0 || nonce > 0x7f) throw new Error("nonce must be 0 to 127.");
  return keccak256(cat(Uint8Array.of(0xd6, 0x94), sender, Uint8Array.of(nonce === 0 ? 0x80 : nonce))).slice(12);
}

/** Init code of the CREATE3 proxy: it deploys the call data as the real contract's init code. */
export const CREATE3_PROXY_INITCODE = Uint8Array.from(Buffer.from("67363d3d37363d34f03d5260086018f3", "hex"));
export const CREATE3_PROXY_HASH = keccak256(CREATE3_PROXY_INITCODE);

/** CREATE3: the proxy is deployed with CREATE2, and the proxy deploys the contract with nonce 1. */
export function create3Address(deployer: Uint8Array, salt: Uint8Array): Uint8Array {
  return createAddress(create2Address(deployer, salt, CREATE3_PROXY_HASH), 1);
}
