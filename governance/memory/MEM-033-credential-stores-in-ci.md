# MEM-033 · Credential stores: CI recipe and limits

- Date: 2026-12-06 (run in this container; Windows limit from the CREDENTIAL struct docs, CRED_MAX_CREDENTIAL_BLOB_SIZE = 5 × 512 bytes).
- Linux without a desktop: `secret-tool` fails with "Cannot autolaunch D-Bus without X11 $DISPLAY". Running `gnome-keyring-daemon --unlock` with an empty password opens a prompter (gcr-prompter), which fails without a display. What works headless:
  ```bash
  dbus-run-session -- sh -c 'printf ci-pass | gnome-keyring-daemon --unlock --components=secrets >/dev/null; <command>'
  ```
  It needs a non-empty password on stdin and a writable HOME. Packages: `gnome-keyring libsecret-tools dbus-x11`.
- `secret-tool lookup` exits 1 with an empty stderr when the item is missing, and exits 1 with a message when the service is unavailable.
- macOS `security find-generic-password` exits 44 when the item is missing.
- Windows generic credentials hold at most 2,560 bytes. The CLI writes UTF-16, so at most 1,280 characters. An encoded CLI sign-in is about 300.
- Guard: `packages/cli/tests/keychain.real.test.ts` runs with `SNAPFZZ_REAL_KEYCHAIN=1` in the CI `cli` job on all three systems.
- Related: ADR-036, ADR-037.
