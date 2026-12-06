// The CLI token lives in the operating system's credential store, never in a file (ADR-036).
//   macOS:   Keychain, through /usr/bin/security
//   Windows: Credential Manager, through PowerShell and advapi32 CredWrite/CredRead/CredDelete
//   Linux:   Secret Service (GNOME Keyring, KWallet), through secret-tool from libsecret
// The secret never appears in a command line: it goes through stdin or is read from stdout.
import { spawnSync } from "node:child_process";

export const SERVICE = "snapfzz-cli";

export type RunResult = { code: number | null; stdout: string; stderr: string; missing?: boolean };
export type Runner = (cmd: string, args: string[], input?: string) => RunResult;

export interface CredentialStore {
  /** Shown in `snapfzz auth status`. */
  readonly name: string;
  get(account: string): string | null;
  set(account: string, secret: string): void;
  delete(account: string): boolean;
}

export class KeychainError extends Error {}

/** Tokens and keys we store use URL-safe characters only, so they never need quoting. */
const SAFE = /^[A-Za-z0-9._~+/=-]{8,4096}$/;
const ACCOUNT = /^[A-Za-z0-9._@-]{1,128}$/;

function check(account: string, secret?: string): void {
  if (!ACCOUNT.test(account)) throw new KeychainError("Invalid credential account name.");
  if (secret !== undefined && !SAFE.test(secret)) throw new KeychainError("The credential has characters the CLI does not store.");
}

export const defaultRunner: Runner = (cmd, args, input) => {
  const r = spawnSync(cmd, args, { input, encoding: "utf8", windowsHide: true, timeout: 30_000, maxBuffer: 1 << 20 });
  const err = r.error as NodeJS.ErrnoException | undefined;
  return { code: r.status, stdout: r.stdout ?? "", stderr: r.stderr ?? "", missing: err?.code === "ENOENT" };
};

/** macOS Keychain. `security -i` reads commands from stdin, so the secret is not in argv. */
export function macosStore(run: Runner = defaultRunner): CredentialStore {
  return {
    name: "macOS Keychain",
    get(account) {
      check(account);
      const r = run("/usr/bin/security", ["find-generic-password", "-a", account, "-s", SERVICE, "-w"]);
      if (r.code === 44) return null;
      if (r.code !== 0) throw new KeychainError(`Keychain read failed: ${r.stderr.trim() || `exit ${r.code}`}`);
      return r.stdout.replace(/\r?\n$/, "");
    },
    set(account, secret) {
      check(account, secret);
      const line = `add-generic-password -U -a ${account} -s ${SERVICE} -l "Snapfzz CLI" -w ${secret}\n`;
      const r = run("/usr/bin/security", ["-i"], line);
      if (r.code !== 0 || /error/i.test(r.stderr)) throw new KeychainError(`Keychain write failed: ${r.stderr.trim() || `exit ${r.code}`}`);
    },
    delete(account) {
      check(account);
      const r = run("/usr/bin/security", ["delete-generic-password", "-a", account, "-s", SERVICE]);
      if (r.code === 44) return false;
      if (r.code !== 0) throw new KeychainError(`Keychain delete failed: ${r.stderr.trim() || `exit ${r.code}`}`);
      return true;
    },
  };
}

/** Linux Secret Service. `secret-tool store` reads the secret from stdin. */
export function linuxStore(run: Runner = defaultRunner): CredentialStore {
  const attrs = (account: string) => ["service", SERVICE, "account", account];
  const unavailable = (r: RunResult) =>
    new KeychainError(
      r.missing
        ? "secret-tool is not installed. Install libsecret-tools (Debian, Ubuntu) or libsecret (Fedora, Arch), or set SNAPFZZ_TOKEN."
        : `The Secret Service is not available (${r.stderr.trim() || `exit ${r.code}`}). Start a keyring such as GNOME Keyring or KWallet, or set SNAPFZZ_TOKEN.`,
    );
  return {
    name: "Secret Service",
    get(account) {
      check(account);
      const r = run("secret-tool", ["lookup", ...attrs(account)]);
      if (r.missing) throw unavailable(r);
      if (r.code === 0) return r.stdout.replace(/\r?\n$/, "") || null;
      if (r.code === 1 && !r.stderr.trim()) return null;
      throw unavailable(r);
    },
    set(account, secret) {
      check(account, secret);
      const r = run("secret-tool", ["store", "--label=Snapfzz CLI", ...attrs(account)], secret);
      if (r.code !== 0) throw unavailable(r);
    },
    delete(account) {
      check(account);
      const had = this.get(account) !== null;
      const r = run("secret-tool", ["clear", ...attrs(account)]);
      if (r.missing || (r.code !== 0 && had)) throw unavailable(r);
      return had;
    },
  };
}

// Windows Credential Manager through advapi32. The script holds no secret; the value goes through stdin
// and comes back on stdout. Generic credentials, persisted for the local machine, UTF-16 blob like
// Credential Manager writes itself. Exit 3 means not found.
const PS_PRELUDE = `
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class SnapfzzCred {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  public struct CREDENTIAL { public int Flags; public int Type; public string TargetName; public string Comment;
    public System.Runtime.InteropServices.ComTypes.FILETIME LastWritten; public int CredentialBlobSize; public IntPtr CredentialBlob;
    public int Persist; public int AttributeCount; public IntPtr Attributes; public string TargetAlias; public string UserName; }
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CredWriteW(ref CREDENTIAL c, int flags);
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CredReadW(string target, int type, int flags, out IntPtr c);
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CredDeleteW(string target, int type, int flags);
  [DllImport("advapi32.dll")] static extern void CredFree(IntPtr p);
  public static int Write(string target, string user, string secret) {
    byte[] b = Encoding.Unicode.GetBytes(secret); IntPtr p = Marshal.AllocHGlobal(b.Length);
    try { Marshal.Copy(b, 0, p, b.Length);
      var c = new CREDENTIAL { Type = 1, TargetName = target, UserName = user, CredentialBlobSize = b.Length, CredentialBlob = p, Persist = 2 };
      return CredWriteW(ref c, 0) ? 0 : Marshal.GetLastWin32Error(); } finally { Marshal.FreeHGlobal(p); } }
  public static string Read(string target) {
    IntPtr p; if (!CredReadW(target, 1, 0, out p)) return null;
    try { var c = (CREDENTIAL)Marshal.PtrToStructure(p, typeof(CREDENTIAL)); return Marshal.PtrToStringUni(c.CredentialBlob, c.CredentialBlobSize / 2); }
    finally { CredFree(p); } }
  public static bool Delete(string target) { return CredDeleteW(target, 1, 0); }
}
'@
`;

function encoded(script: string): string {
  return Buffer.from(PS_PRELUDE + script, "utf16le").toString("base64");
}

export function windowsStore(run: Runner = defaultRunner): CredentialStore {
  const target = (account: string) => `${SERVICE}:${account}`;
  const ps = (script: string, input?: string) => {
    const r = run("powershell.exe", ["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", encoded(script)], input);
    if (r.missing) throw new KeychainError("PowerShell was not found, so Credential Manager cannot be used. Set SNAPFZZ_TOKEN instead.");
    return r;
  };
  return {
    name: "Windows Credential Manager",
    get(account) {
      check(account);
      const r = ps(`$v = [SnapfzzCred]::Read('${target(account)}'); if ($null -eq $v) { exit 3 }; [Console]::Out.Write($v)`);
      if (r.code === 3) return null;
      if (r.code !== 0) throw new KeychainError(`Credential Manager read failed: ${r.stderr.trim() || `exit ${r.code}`}`);
      return r.stdout;
    },
    set(account, secret) {
      check(account, secret);
      // A generic credential holds at most 2,560 bytes, and the blob is UTF-16.
      if (secret.length > 1280) throw new KeychainError("The sign-in is too large for Credential Manager. Set SNAPFZZ_TOKEN instead.");
      const r = ps(`$s = [Console]::In.ReadToEnd(); $e = [SnapfzzCred]::Write('${target(account)}', '${account}', $s); exit $e`, secret);
      if (r.code !== 0) throw new KeychainError(`Credential Manager write failed: ${r.stderr.trim() || `error ${r.code}`}`);
    },
    delete(account) {
      check(account);
      const r = ps(`if ([SnapfzzCred]::Delete('${target(account)}')) { exit 0 } else { exit 3 }`);
      if (r.code === 3) return false;
      if (r.code !== 0) throw new KeychainError(`Credential Manager delete failed: ${r.stderr.trim() || `exit ${r.code}`}`);
      return true;
    },
  };
}

/** The store for this machine. */
export function osStore(platform: NodeJS.Platform = process.platform, run: Runner = defaultRunner): CredentialStore {
  if (platform === "darwin") return macosStore(run);
  if (platform === "win32") return windowsStore(run);
  if (platform === "linux" || platform === "freebsd" || platform === "openbsd") return linuxStore(run);
  throw new KeychainError(`No supported credential store on ${platform}. Set SNAPFZZ_TOKEN instead.`);
}
