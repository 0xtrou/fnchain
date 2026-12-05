# DEC-048 · Magic links keep working across devices

- Status: Decided
- Date: 2026-12-05
- Decided by: founder ("Đồng ý em nhé", agreeing to keep magic links as they are)
- Supersedes: none
- Depends on: the identity pentest of 2026-12-05

## Decision
1. A magic link is not bound to the browser that requested it. A person can request a link on a laptop and open it on a phone.
2. We accept the known trade-off: a link requested for an attacker's own address and sent to someone else signs that person into the attacker's account (login CSRF). Today nothing in an account is worth that attack.

## Consequences
- Revisit before accounts hold anything an attacker could gain from a victim working inside their account, such as stored payment methods or free credits on sign-up.
- Email scanners that open links ahead of the person can use a link up; the person requests a new one.
