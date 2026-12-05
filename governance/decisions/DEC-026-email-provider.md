# DEC-026 · Email provider for sign-in links

- Status: Open
- Raised: 2026-12-05
- **Question:** Which provider sends sign-in emails in production?
- **Notes:**
  - The auth Worker sends through an HTTP email API with the Resend request shape (`EMAIL_API_URL`, `EMAIL_API_KEY`, `EMAIL_FROM`). Resend, Postmark and Cloudflare Email are the options.
  - In local dev, the link comes back in the response (`dev_link`).
  - Related to DEC-005 (dashboard sign-in methods).
- **Needed by:** Before the first production deploy.
- Decided by: — (Founder)
- To decide: write a new DEC record that supersedes this one.
