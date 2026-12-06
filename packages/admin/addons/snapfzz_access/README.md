# snapfzz_access

One sign-in for the console: Cloudflare Access, then straight into Odoo (DEC-053).

- On `GET /web/login` without an Odoo session, the addon reads `Cf-Access-Jwt-Assertion`, checks it is RS256-signed by one of the team's keys (`https://<team>/cdn-cgi/access/certs`, cached an hour), issued by `https://<team>`, for the console app's audience, and not expired.
- It then signs in the one internal user whose login or email equals the token's email. No match, two matches, or a bad token: the normal login form, and a warning in the log.
- Settings, Technical, System Parameters: `snapfzz.access_team_domain` (for example `snapfzz.cloudflareaccess.com`) and `snapfzz.access_aud` (the Application Audience tag of the console Access app). Both empty means the addon does nothing.
- Logging out of Odoo and opening `/web/login` again signs you back in while the Access session lasts. To leave for good, also log out of Access at `https://<team>/cdn-cgi/access/logout`.

Tests: `python3 -m unittest addons/snapfzz_access/tests/test_access_jwt.py` (also run by Odoo).
