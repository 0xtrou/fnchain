-- DEC-049: a sign-in link works only in the browser that asked for it. The hash of a random
-- value kept in that browser's HttpOnly cookie. Rows from before have NULL and are refused.
ALTER TABLE magic_link ADD COLUMN browser_hash TEXT;
