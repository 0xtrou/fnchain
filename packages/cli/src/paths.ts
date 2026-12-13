// Per-user folders for files that hold nothing secret: the refresh lock and the cache of public
// documents. They are created private (0700) and, on Linux and macOS, used only when this user owns
// them and no one else can write to them, so another account on the machine cannot plant or hold them.
import { lstatSync, mkdirSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";

export type Env = NodeJS.ProcessEnv;

/** The cache folder: XDG_CACHE_HOME, ~/Library/Caches, %LOCALAPPDATA% or ~/.cache. */
export function cacheDir(env: Env = process.env, platform: NodeJS.Platform = process.platform, home = homedir()): string {
  if (env.FNCHAIN_CACHE_DIR) return env.FNCHAIN_CACHE_DIR;
  if (platform === "win32") return join(env.LOCALAPPDATA || join(home, "AppData", "Local"), "fnchain", "cache");
  if (platform === "darwin") return join(home, "Library", "Caches", "fnchain");
  return join(env.XDG_CACHE_HOME || join(home, ".cache"), "fnchain");
}

/** The folder for the refresh lock: XDG_RUNTIME_DIR when set, else inside the cache folder. */
export function lockDir(env: Env = process.env, platform: NodeJS.Platform = process.platform, home = homedir()): string {
  if (env.XDG_RUNTIME_DIR && platform !== "win32") return join(env.XDG_RUNTIME_DIR, "fnchain");
  return join(cacheDir(env, platform, home), "locks");
}

/** Create `dir` (0700) and check it is ours and private. Returns false when it cannot be trusted. */
export function privateDir(dir: string, uid: number | undefined = process.getuid?.()): boolean {
  try {
    mkdirSync(dir, { recursive: true, mode: 0o700 });
    const st = lstatSync(dir);
    if (!st.isDirectory() || st.isSymbolicLink()) return false;
    if (uid === undefined) return true;
    return st.uid === uid && (st.mode & 0o022) === 0;
  } catch {
    return false;
  }
}

/** A last resort for the lock when the cache folder is not usable (read-only home, CI). */
export const fallbackLockDir = () => join(tmpdir(), `fnchain-${process.getuid?.() ?? "user"}`);
