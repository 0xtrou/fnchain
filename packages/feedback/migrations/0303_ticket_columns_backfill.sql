-- Reports submitted before the fix were stored without their ticket columns (0, 0 and ''),
-- so they showed 1 Jan 1970 and fell out of the updated_at sync. A report is a ticket with one
-- message: its list columns come from that message. Line breaks become spaces, as in tickets::preview.
UPDATE feedback
SET last_message_at = created_at,
    updated_at = created_at,
    last_preview = substr(trim(replace(replace(replace(message, char(13), ' '), char(10), ' '), char(9), ' ')), 1, 140)
WHERE last_message_at = 0;
