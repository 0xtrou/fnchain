// A round trip through this machine's real credential store. Runs only with SNAPFZZ_REAL_KEYCHAIN=1:
// CI sets it on Linux (GNOME Keyring), macOS (Keychain) and Windows (Credential Manager).
import { describe, expect, test } from "bun:test";
import { osStore } from "../src/auth/keychain";
import { encode } from "../src/auth/tokens";
import { tokens } from "./helpers";

const real = process.env.SNAPFZZ_REAL_KEYCHAIN === "1";

describe.skipIf(!real)(`real credential store on ${process.platform}`, () => {
  test("write, read, overwrite, delete", () => {
    const store = osStore();
    const account = `test@ci-${process.pid}`;
    const first = encode(tokens());
    const second = encode(tokens({ access: "snapfzzo_second" }));
    try {
      expect(store.get(account)).toBeNull();
      store.set(account, first);
      expect(store.get(account)).toBe(first);
      store.set(account, second);
      expect(store.get(account)).toBe(second);
      expect(store.delete(account)).toBe(true);
      expect(store.get(account)).toBeNull();
      expect(store.delete(account)).toBe(false);
    } finally {
      store.delete(account);
    }
  }, 60_000);
});
