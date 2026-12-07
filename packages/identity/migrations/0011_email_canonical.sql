-- One mailbox, one set of free grants (DEC-072). `email_canonical` is the address with the
-- `+tag` dropped and, for gmail.com and googlemail.com, the dots of the local part dropped
-- (snapfzz_identity_core::free_grants::canonical_email; vectors/canonical-email.json holds the
-- cases both agree on). The auth Worker writes it for new accounts; this backfills the rest.
-- A stored email has exactly one @ (normalize_email).
ALTER TABLE account ADD COLUMN email_canonical TEXT;

UPDATE account SET email_canonical = (
  SELECT CASE WHEN p.domain IN ('gmail.com', 'googlemail.com')
    THEN replace(p.base, '.', '') || '@gmail.com'
    ELSE p.base || '@' || p.domain END
  FROM (
    SELECT
      CASE WHEN instr(s.local, '+') > 0 THEN substr(s.local, 1, instr(s.local, '+') - 1) ELSE s.local END AS base,
      s.domain AS domain
    FROM (
      SELECT
        substr(account.email, 1, instr(account.email, '@') - 1) AS local,
        substr(account.email, instr(account.email, '@') + 1) AS domain
    ) AS s
  ) AS p
);

-- The oldest account of a mailbox keeps the grants: looked up by canonical address in age order.
CREATE INDEX account_email_canonical ON account(email_canonical, created_at, id);
