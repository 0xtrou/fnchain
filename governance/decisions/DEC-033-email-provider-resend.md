# DEC-033 · Sign-in emails through Resend

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: DEC-029

## Decision
Production sign-in links are sent with Resend from `updates.gumpbox.com` (its DKIM record is already in the zone). The auth Worker uses `EMAIL_API_URL=https://api.resend.com/emails`, `EMAIL_FROM="Gumpbox <no-reply@updates.gumpbox.com>"` and the secret `EMAIL_API_KEY`.
