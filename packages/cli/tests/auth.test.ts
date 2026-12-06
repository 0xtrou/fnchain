import { describe, expect, test } from "bun:test";
import { mkdtempSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { KeychainError, type RunResult, type Runner, linuxStore, macosStore, osStore, windowsStore } from "../src/auth/keychain";
import { authorizeUrl, codeFrom, loopback, pkce } from "../src/auth/oauth";
import { TokenStore, decode, encode, envToken, needsRefresh } from "../src/auth/tokens";
import { origins } from "../src/config";
import { createHash } from "node:crypto";
import { memoryStore, tokens } from "./helpers";

const SECRET = "eyJhY2Nlc3MiOiJzbmFwZnp6b19hYmMifQ";

function recorder(reply: (cmd: string, args: string[], input?: string) => Partial<RunResult> = () => ({})) {
  const calls: { cmd: string; args: string[]; input?: string }[] = [];
  const run: Runner = (cmd, args, input) => {
    calls.push({ cmd, args, input });
    return { code: 0, stdout: "", stderr: "", ...reply(cmd, args, input) };
  };
  return { run, calls };
}

describe("credential stores keep the secret out of the command line", () => {
  test("macOS: written through security -i on stdin, read from stdout", () => {
    const r = recorder((_c, args) => (args.includes("-w") && args[0] === "find-generic-password" ? { stdout: `${SECRET}\n` } : {}));
    const s = macosStore(r.run);
    s.set("token@auth.snapfzz.com", SECRET);
    expect(r.calls[0]!.args).toEqual(["-i"]);
    expect(r.calls[0]!.input).toContain(SECRET);
    expect(s.get("token@auth.snapfzz.com")).toBe(SECRET);
    for (const c of r.calls) expect(c.args.join(" ")).not.toContain(SECRET);
  });
  test("macOS: not found is null, other failures throw", () => {
    expect(macosStore(recorder(() => ({ code: 44 })).run).get("a@b")).toBeNull();
    expect(macosStore(recorder(() => ({ code: 44 })).run).delete("a@b")).toBe(false);
    expect(() => macosStore(recorder(() => ({ code: 51, stderr: "denied" })).run).get("a@b")).toThrow(KeychainError);
  });
  test("Linux: secret-tool store reads the secret on stdin", () => {
    const r = recorder();
    linuxStore(r.run).set("a@b", SECRET);
    expect(r.calls[0]!.args).toEqual(["store", "--label=Snapfzz CLI", "service", "snapfzz-cli", "account", "a@b"]);
    expect(r.calls[0]!.input).toBe(SECRET);
  });
  test("Linux: missing secret-tool and a locked keyring say what to do", () => {
    expect(() => linuxStore(recorder(() => ({ code: null, missing: true })).run).get("a@b")).toThrow(/libsecret/);
    expect(() => linuxStore(recorder(() => ({ code: 1, stderr: "Cannot autolaunch D-Bus" })).run).get("a@b")).toThrow(/SNAPFZZ_TOKEN/);
    expect(linuxStore(recorder(() => ({ code: 1 })).run).get("a@b")).toBeNull();
  });
  test("Windows: the script carries no secret; the value goes through stdin", () => {
    const r = recorder();
    windowsStore(r.run).set("a@b", SECRET);
    const call = r.calls[0]!;
    expect(call.cmd).toBe("powershell.exe");
    const script = Buffer.from(call.args.at(-1)!, "base64").toString("utf16le");
    expect(script).toContain("CredWriteW");
    expect(script).not.toContain(SECRET);
    expect(call.input).toBe(SECRET);
  });
  test("Windows: Credential Manager's size limit is checked before writing", () => {
    expect(() => windowsStore(recorder().run).set("a@b", "x".repeat(1300))).toThrow(/too large/);
  });
  test("names and secrets with unsafe characters are refused", () => {
    const s = linuxStore(recorder().run);
    expect(() => s.get("a b")).toThrow(KeychainError);
    expect(() => s.set("a@b", "has space 1234")).toThrow(KeychainError);
    expect(() => s.set("a@b", 'quote"injection')).toThrow(KeychainError);
  });
  test("the store matches the platform", () => {
    expect(osStore("darwin").name).toBe("macOS Keychain");
    expect(osStore("win32").name).toBe("Windows Credential Manager");
    expect(osStore("linux").name).toBe("Secret Service");
    expect(() => osStore("aix")).toThrow(KeychainError);
  });
});

describe("tokens", () => {
  test("round trip and validation", () => {
    const t = tokens();
    expect(decode(encode(t))).toEqual(t);
    expect(decode(encode({ ...t, access: "sk_live_x" }))).toBeNull();
    expect(decode(encode({ ...t, refresh: "nope" }))).toBeNull();
    expect(decode("not base64 json")).toBeNull();
  });
  test("the encoded sign-in fits every store", () => {
    const long = tokens({ access: `snapfzzo_${"a".repeat(64)}`, refresh: `snapfzzr_${"b".repeat(64)}` });
    expect(encode(long).length).toBeLessThan(1280);
    expect(encode(long)).toMatch(/^[A-Za-z0-9_-]+$/);
  });
  test("SNAPFZZ_TOKEN only counts with the access prefix", () => {
    expect(envToken({ SNAPFZZ_TOKEN: "snapfzzo_x" })).toBe("snapfzzo_x");
    expect(envToken({ SNAPFZZ_TOKEN: "sk_live_x" })).toBeNull();
  });
  test("refresh a minute early", () => {
    expect(needsRefresh(tokens({ expires_at: Date.now() + 30_000 }))).toBe(true);
    expect(needsRefresh(tokens({ expires_at: Date.now() + 600_000 }))).toBe(false);
  });
  test("one command reads the store once", () => {
    const m = memoryStore({ acct: encode(tokens()) });
    const ts = new TokenStore(m, "acct", mkdtempSync(join(tmpdir(), "sfz-")));
    ts.load();
    ts.load();
    expect(m.reads).toBe(1);
    ts.load(true);
    expect(m.reads).toBe(2);
  });
  test("the refresh lock serializes processes and takes over a stale lock", async () => {
    const dir = mkdtempSync(join(tmpdir(), "sfz-"));
    const ts = new TokenStore(memoryStore(), "acct", dir);
    const order: string[] = [];
    const slow = (name: string) => ts.locked(async () => {
      order.push(`${name}+`);
      await new Promise((r) => setTimeout(r, 30));
      order.push(`${name}-`);
    });
    await Promise.all([slow("a"), slow("b")]);
    expect(order).toEqual(["a+", "a-", "b+", "b-"]);
    const lock = join(dir, "acct.lock");
    writeFileSync(lock, "");
    const old = Date.now() / 1000 - 120;
    utimesSync(lock, old, old);
    expect(await ts.locked(async () => "ran")).toBe("ran");
  });
});

describe("OAuth login", () => {
  test("PKCE uses S256 of the verifier", () => {
    const p = pkce();
    expect(p.challenge).toBe(createHash("sha256").update(p.verifier).digest("base64url"));
    expect(p.verifier.length).toBeGreaterThanOrEqual(43);
  });
  test("the authorize link goes to the website with the built-in client", () => {
    const u = new URL(authorizeUrl(origins({}), { verifier: "v", challenge: "c", state: "s" }, "http://127.0.0.1:5000/callback"));
    expect(u.origin).toBe("https://platform.snapfzz.com");
    expect(Object.fromEntries(u.searchParams)).toMatchObject({ client_id: "snapfzz-cli", scope: "apis usage console", code_challenge_method: "S256", state: "s" });
  });
  test("codeFrom checks state and errors", () => {
    expect(codeFrom("http://127.0.0.1:1/callback?code=abc&state=s", "s")).toBe("abc");
    expect(() => codeFrom("http://127.0.0.1:1/callback?code=abc&state=x", "s")).toThrow(/does not belong/);
    expect(() => codeFrom("http://127.0.0.1:1/callback?error=access_denied&state=s", "s")).toThrow(/declined/);
    expect(() => codeFrom("garbage", "s")).toThrow();
  });
  test("the loopback server ignores answers for other logins and escapes its page", async () => {
    const lb = await loopback("good-state", 5_000);
    try {
      expect(lb.redirectUri).toMatch(/^http:\/\/127\.0\.0\.1:\d+\/callback$/);
      const bad = await fetch(`${lb.redirectUri}?code=evil&state=other`);
      expect(bad.status).toBe(400);
      const xss = await fetch(`${lb.redirectUri}?error=<script>x</script>&state=other`);
      expect(await xss.text()).not.toContain("<script>");
      expect((await fetch(lb.redirectUri.replace("/callback", "/other"))).status).toBe(404);
      const ok = await fetch(`${lb.redirectUri}?code=real&state=good-state`);
      expect(ok.status).toBe(200);
      expect(ok.headers.get("cache-control")).toBe("no-store");
      expect(await lb.code).toBe("real");
    } finally {
      lb.close();
    }
  });
  test("a provider error with our state ends the login, escaped", async () => {
    const lb = await loopback("st", 5_000);
    const failed = lb.code.catch((e: Error) => e.message);
    const r = await fetch(`${lb.redirectUri}?error=<b>bad</b>&state=st`);
    expect(r.status).toBe(400);
    expect(await r.text()).toContain("&#60;b&#62;bad");
    expect(await failed).toContain("<b>bad</b>");
  });
});
