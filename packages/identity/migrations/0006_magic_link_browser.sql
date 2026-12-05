-- DEC-049: a sign-in link works only in the browser that asked for it. The hash of a random
-- value kept in that browser's HttpOnly cookie. Rows from before have NULL and are refused.
ALTER TABLE magic_link ADD COLUMN browser_hash TEXT;
-- Social sign-in carries the same hash from its start to the link it issues.
ALTER TABLE social_state ADD COLUMN browser_hash TEXT;
