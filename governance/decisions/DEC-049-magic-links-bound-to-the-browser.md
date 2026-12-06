# DEC-049 · Sign-in links work only in the browser that asked for them

- Status: Decided
- Date: 2026-12-05
- Decided by: founder ("anh đồng ý với giải pháp gợi ý của em chứ k phải giữ nguyên")
- Supersedes: DEC-048 (recorded from a misread reply)
- Depends on: the identity pentest of 2026-12-05

## Decision
1. When the web app asks for a sign-in link it keeps a random value in an HttpOnly cookie (`snapfzz_link_browser`, path `/auth`, 15 minutes). The auth Worker stores only its hash with the link.
2. The link signs in only when the callback presents the same value. Otherwise it answers `identity.magic_link_other_browser` and the sign-in page asks the person to open the link where they asked for it, or request a new one.
3. Social sign-in starts on the web app (`/auth/social/{provider}`), which sets the same cookie and passes only its SHA-256 to the auth Worker. The Worker keeps the hash with the sign-in state and puts it on the one-time link it issues, so that link is bound to the same browser.
4. The check runs before the link is used up, so a mail scanner or another browser opening it does not spend it.

## Consequences
- Closes login CSRF: a link someone requests for their own address and sends to another person no longer signs that person into their account.
- Asking on a laptop and opening on a phone no longer works, and neither do in-app mail browsers that keep their own cookies. The person requests the link in the browser they want to use.
- Links issued before the deploy (no binding) are refused; they last 15 minutes anyway.
