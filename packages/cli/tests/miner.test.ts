// The local salt miners: known answers for the hash and the address formulas, the search loop, the
// thread pool, and the commands end to end. Deterministic: fixed salt prefixes, one thread where the
// first hit matters, and every result is checked with the plain formulas.
import { describe, expect, test } from "bun:test";
import { EXIT } from "../src/errors";
import { checksum, create2Address, create3Address, createAddress, fromHex, hex } from "../src/miner/hex";
import { keccak256 } from "../src/miner/keccak";
import { compile, matches, pattern } from "../src/miner/pattern";
import { startPool } from "../src/miner/pool";
import { mine, saltOf } from "../src/miner/search";
import { cli } from "./helpers";

const ZERO = new Uint8Array(20);
const text = (s: string) => new TextEncoder().encode(s);
const b = (h: string) => Uint8Array.from(Buffer.from(h, "hex"));
const FACTORY = "0x4e59b44847b379578588920cA78FbF26c0B4956C";
const HASH0 = hex(keccak256(Uint8Array.of(0)));

describe("keccak256", () => {
  test("known answers", () => {
    expect(hex(keccak256(new Uint8Array()))).toBe("0xc5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470");
    expect(hex(keccak256(text("abc")))).toBe("0x4e03657aea45a94fc7d47ba826c8d667c0d1e6e33a64a036ec44f58fa12d6c45");
    expect(hex(keccak256(text("The quick brown fox jumps over the lazy dog")))).toBe("0x4d741b6f1eb29cb2a9b9911c82f56fa8d73b04959d3d9d222895df6c0b28aa15");
  });
  test("inputs longer than one block still hash (the CREATE2 vectors above cover the single block)", () => {
    expect(keccak256(new Uint8Array(200)).length).toBe(32);
    expect(hex(keccak256(new Uint8Array(136)))).not.toBe(hex(keccak256(new Uint8Array(135))));
  });
});

describe("address formulas", () => {
  test("CREATE2 vectors from EIP-1014", () => {
    expect(checksum(create2Address(ZERO, new Uint8Array(32), keccak256(b("00"))))).toBe("0x4D1A2e2bB4F88F0250f26Ffff098B0b30B26BF38");
    const dead = fromHex("0xdeadbeef00000000000000000000000000000000", 20, "d");
    expect(checksum(create2Address(dead, new Uint8Array(32), keccak256(b("00"))))).toBe("0xB928f69Bb1D91Cd65274e3c79d8986362984fDA3");
    const salt = fromHex("0x000000000000000000000000feed000000000000000000000000000000000000", 32, "s");
    expect(checksum(create2Address(dead, salt, keccak256(b("00"))))).toBe("0xD04116cDd17beBE565EB2422F2497E06cC1C9833");
    expect(checksum(create2Address(ZERO, new Uint8Array(32), keccak256(b("deadbeef"))))).toBe("0x70f2b2914A2a4b783FaEFb75f459A580616Fcb5e");
  });
  test("CREATE address, nonce 0 and 1", () => {
    const sender = fromHex("0x6ac7ea33f8831ea9dcc53393aaa88b25a785dbf0", 20, "s");
    expect(checksum(createAddress(sender, 0)).toLowerCase()).toBe("0xcd234a471b72ba2f1ccf0a70fcaba648a5eecd8d");
    expect(checksum(createAddress(sender, 1)).toLowerCase()).toBe("0x343c43a37d37dff08ae8c4a11544c718abb4fcf8");
  });
  test("CREATE3 is the nonce-1 address of the CREATE2 proxy", () => {
    const salt = saltOf(new Uint8Array(24), 7);
    const proxy = create2Address(ZERO, salt, keccak256(b("67363d3d37363d34f03d5260086018f3")));
    expect(hex(create3Address(ZERO, salt))).toBe(hex(createAddress(proxy, 1)));
    expect(hex(create3Address(ZERO, salt))).toBe("0x09c77ece6448d1da93c04a82693dd3b90bcd6a8b");
  });
  test("EIP-55 checksum", () => {
    expect(checksum(fromHex("0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed", 20, "a"))).toBe("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed");
  });
});

describe("patterns", () => {
  test("prefix, suffix and zero bytes compile to byte checks", () => {
    const cs = compile(pattern({ prefix: "0xab1", suffix: "ef" }));
    expect(matches(b(`ab1${"0".repeat(35)}ef`), cs)).toBe(true);
    expect(matches(b(`ab2${"0".repeat(35)}ef`), cs)).toBe(false);
    expect(matches(b(`ab1${"0".repeat(35)}ee`), cs)).toBe(false);
    expect(pattern({ zeroBytes: 2 })).toEqual({ prefix: "0000", suffix: "" });
    expect(pattern({ pattern: "dead...beef" })).toEqual({ prefix: "dead", suffix: "beef" });
  });
  test("bad patterns are refused", () => {
    expect(() => pattern({})).toThrow();
    expect(() => pattern({ prefix: "xyz" })).toThrow();
    expect(() => pattern({ prefix: "a".repeat(21), suffix: "b".repeat(20) })).toThrow();
    expect(() => compile(pattern({ prefix: "a".repeat(40), suffix: "b" }))).toThrow();
  });
});

describe("search loop", () => {
  const base = { deployer: ZERO, initCodeHash: keccak256(b("00")), saltPrefix: new Uint8Array(24), start: 0, step: 1, maxAttempts: 100_000 };
  test("mines a one-character prefix for CREATE2 and the answer checks out", () => {
    const hit = mine({ ...base, kind: "create2", constraints: compile(pattern({ prefix: "a" })) }, () => true);
    expect(hit).not.toBeNull();
    expect(hex(create2Address(ZERO, hit!.salt, base.initCodeHash))).toMatch(/^0xa/);
    expect(hit!.salt.slice(0, 24)).toEqual(new Uint8Array(24));
  });
  test("the same job gives the same salt", () => {
    const job = { ...base, kind: "create2" as const, constraints: compile(pattern({ prefix: "ab" })) };
    expect(hex(mine(job, () => true)!.salt)).toBe(hex(mine(job, () => true)!.salt));
  });
  test("mines CREATE3 and stops at the budget", () => {
    const hit = mine({ ...base, kind: "create3", constraints: compile(pattern({ prefix: "0" })) }, () => true);
    expect(hit!.counter).toBe(7);
    expect(hex(hit!.salt)).toBe("0x0000000000000000000000000000000000000000000000000000000000000007");
    expect(mine({ ...base, kind: "create2", maxAttempts: 50, constraints: compile(pattern({ prefix: "ffffffffff" })) }, () => true)).toBeNull();
  });
  test("a step skips the other threads' counters", () => {
    const hit = mine({ ...base, kind: "create3", start: 3, step: 4, constraints: compile(pattern({ prefix: "0" })) }, () => true);
    expect(hit!.counter % 4).toBe(3);
  });
});

describe("thread pool", () => {
  const job = { kind: "create2" as const, deployer: ZERO, initCodeHash: keccak256(b("00")), saltPrefix: new Uint8Array(24), constraints: compile(pattern({ prefix: "ab" })) };
  test("finds a salt on several threads", async () => {
    const r = await startPool({ job, threads: 3 }).result;
    expect(r.stop).toBe("found");
    expect(hex(create2Address(ZERO, r.hit!.salt, job.initCodeHash))).toMatch(/^0xab/);
    expect(r.attempts).toBeGreaterThan(0);
  });
  test("max attempts and timeout end the search", async () => {
    const hard = { ...job, constraints: compile(pattern({ prefix: "ffffffffff" })) };
    const a = await startPool({ job: hard, threads: 2, maxAttempts: 20_000 }).result;
    expect(a.stop).toBe("max_attempts");
    expect(a.hit).toBeNull();
    expect(a.attempts).toBeGreaterThanOrEqual(20_000);
    const t = await startPool({ job: hard, threads: 2, timeoutMs: 300 }).result;
    expect(t.stop).toBe("timeout");
  });
});

describe("commands", () => {
  test("salt create2 --json gives a verifiable salt", async () => {
    const r = await cli(["salt", "create2", "--deployer", FACTORY, "--init-code-hash", HASH0, "--prefix", "ab", "--threads", "1", "--salt-prefix", "00", "--json"]);
    expect(r.code).toBe(0);
    const o = JSON.parse(r.out);
    expect(o.method).toBe("create2");
    expect(o.address).toMatch(/^0x[0-9a-fA-F]{40}$/);
    expect(o.address.toLowerCase().startsWith("0xab")).toBe(true);
    expect(hex(create2Address(fromHex(FACTORY, 20, "f"), fromHex(o.salt, 32, "s"), fromHex(HASH0, 32, "h"))).toLowerCase()).toBe(o.address.toLowerCase());
    expect(o.pattern).toEqual({ prefix: "ab", suffix: "" });
    expect(o.attempts).toBeGreaterThan(0);
    expect(o.init_code_hash).toBe(HASH0);
  });
  test("--init-code is hashed and gives the same address as --init-code-hash", async () => {
    const args = ["--deployer", FACTORY, "--prefix", "a", "--threads", "1", "--salt-prefix", "01", "--json"];
    const a = JSON.parse((await cli(["salt", "create2", ...args, "--init-code", "0x00"])).out);
    const c = JSON.parse((await cli(["salt", "create2", ...args, "--init-code-hash", HASH0])).out);
    expect(a.salt).toBe(c.salt);
    expect(a.address).toBe(c.address);
  });
  test("salt create3 and vanity agree", async () => {
    const a = JSON.parse((await cli(["salt", "create3", "--deployer", FACTORY, "--suffix", "7", "--threads", "1", "--salt-prefix", "02", "--json"])).out);
    const v = JSON.parse((await cli(["vanity", "--deployer", FACTORY, "--pattern", "...7", "--threads", "1", "--salt-prefix", "02", "--json"])).out);
    expect(a.method).toBe("create3");
    expect(v.salt).toBe(a.salt);
    expect(a.address.toLowerCase().endsWith("7")).toBe(true);
    expect(a.init_code_hash).toBeUndefined();
    expect(JSON.stringify(a)).not.toMatch(/private|secret|mnemonic|seed/i);
  });
  test("text output and --quiet", async () => {
    const r = await cli(["vanity", "--deployer", FACTORY, "--prefix", "c", "--threads", "1", "--salt-prefix", "03"]);
    expect(r.out).toContain("Address");
    expect(r.out).toContain("CREATE3");
    const q = await cli(["vanity", "--deployer", FACTORY, "--prefix", "c", "--threads", "1", "--salt-prefix", "03", "--quiet"]);
    expect(q.out).toMatch(/^0x[0-9a-f]{64}$/);
  });
  test("--max-attempts gives up with a code and exit 1", async () => {
    const r = await cli(["salt", "create3", "--deployer", FACTORY, "--prefix", "ffffffff", "--threads", "2", "--max-attempts", "2000", "--json"]);
    expect(r.code).toBe(EXIT.other);
    expect(JSON.parse(r.err || r.out).error.code).toBe("cli.search_exhausted");
  });
  test("--timeout gives up", async () => {
    const r = await cli(["salt", "create3", "--deployer", FACTORY, "--prefix", "ffffffffff", "--threads", "1", "--timeout", "0.3", "--json"]);
    expect(r.code).toBe(EXIT.other);
    expect(JSON.parse(r.err || r.out).error.code).toBe("cli.search_exhausted");
  });
  test("bad input exits 2", async () => {
    for (const argv of [
      ["salt", "create2", "--deployer", "0x12", "--init-code-hash", HASH0, "--prefix", "a"],
      ["salt", "create2", "--deployer", FACTORY, "--prefix", "a"],
      ["salt", "create2", "--deployer", FACTORY, "--init-code-hash", HASH0, "--init-code", "00", "--prefix", "a"],
      ["salt", "create3", "--deployer", FACTORY],
      ["salt", "create3", "--deployer", FACTORY, "--prefix", "zz"],
      ["salt", "create3", "--deployer", FACTORY, "--prefix", "a", "--threads", "0"],
      ["vanity", "--deployer", FACTORY, "--method", "create9", "--prefix", "a"],
    ]) expect((await cli(argv)).code).toBe(EXIT.invalidInput);
  });
  test("zk prove says it is not available yet", async () => {
    const r = await cli(["zk", "prove", "--json"]);
    expect(r.code).toBe(EXIT.other);
    expect(JSON.parse(r.err || r.out).error.code).toBe("cli.zk_prove_unavailable");
  });
});
