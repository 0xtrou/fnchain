-- Indexes for expiry cleanup (identity.cleanup, DEC-035) and the tables that
-- had none. Written only by the auth Worker. Each index below is the lookup
-- path of one DELETE ... WHERE expires_at < ? that keeps a table from growing
-- forever; see governance/product/design/performance-and-indexes.md.

-- Sign-in sessions: a row per sign-in, valid 30 days.
CREATE INDEX session_expires ON session(expires_at);

-- Magic links: a row per sign-in request, valid minutes.
CREATE INDEX magic_link_expires ON magic_link(expires_at);

-- Authorization codes: single use, 10 minutes.
CREATE INDEX oauth_code_expires ON oauth_code(expires_at);

-- Token pairs: one row per refresh. A row is useful until its refresh token expires
-- (reuse of a rotated refresh token is still detected until then).
CREATE INDEX oauth_token_refresh_expires ON oauth_token(refresh_expires_at);
