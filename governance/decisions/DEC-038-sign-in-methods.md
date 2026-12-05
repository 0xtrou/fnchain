# DEC-038 · Sign-in methods: email link, Google, Apple, X and passkeys

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: DEC-005
- Depends on: DEC-037

## Decision
The founder asked: "the login page, allow google, apple, X, passkey signin". The buttons are "rounded square and compacted" and use each provider's official mark.

- **Email magic link** stays the base method. It also creates accounts.
- **Google, Apple and X** use OAuth 2.0 with PKCE on the auth Worker (`/v1/auth/social/{provider}/start` and `/callback`).
  - A sign-in needs a verified email from the provider.
  - That email finds or creates the account, the same way as the email link, so every method with the same email opens the same account.
  - The callback ends on the web's `/auth/callback` with a one-time token, like the email link.
  - A provider whose secrets are not set is hidden (`GET /v1/auth/providers`).
- **Passkeys** (WebAuthn, discoverable credentials) are added from Account → Security once signed in. They then sign in without an email. Attestation is `none`; no device data is kept beyond the public key.
- The sign-in page shows one row of square icon buttons (Google, Apple, X, passkey), then "or", then the email form. The marks are the official files in `packages/design-system/brand/providers/`.
- Wallet sign-in (SIWE/SIWS) from DEC-005 is not part of this decision.

## Consequences
- The founder creates OAuth apps at Google, Apple and X and sets their secrets on `snapfzz-identity-auth`. Redirect URIs: `https://auth.snapfzz.com/v1/auth/social/{google,apple,x}/callback`.
- An X account without a confirmed email cannot sign in with X.
