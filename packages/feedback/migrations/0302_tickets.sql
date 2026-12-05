-- Feedback tickets (ADR-032): a report is the first message of a conversation between the
-- account and the Snapfzz team. Written only by the feedback Worker. Times are Unix milliseconds.

-- Ticket state lives on the report row, so the list needs no join.
ALTER TABLE feedback ADD COLUMN ticket_status TEXT NOT NULL DEFAULT 'open'
  CHECK (ticket_status IN ('open', 'answered', 'closed'));
-- Time of the latest message, the report itself included.
ALTER TABLE feedback ADD COLUMN last_message_at INTEGER NOT NULL DEFAULT 0;
-- Who wrote the latest message: agent (the report), account or team.
ALTER TABLE feedback ADD COLUMN last_author TEXT NOT NULL DEFAULT 'agent';
-- First characters of the latest message, for the list.
ALTER TABLE feedback ADD COLUMN last_preview TEXT NOT NULL DEFAULT '';
-- Time of the latest team reply, and when the account last opened the ticket.
-- A ticket is unread while last_team_at > account_read_at.
ALTER TABLE feedback ADD COLUMN last_team_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE feedback ADD COLUMN account_read_at INTEGER NOT NULL DEFAULT 0;
-- Any change, for the team's incremental sync.
ALTER TABLE feedback ADD COLUMN updated_at INTEGER NOT NULL DEFAULT 0;

UPDATE feedback
   SET last_message_at = created_at,
       updated_at = created_at,
       last_preview = substr(message, 1, 140);

-- Messages after the report. The report itself is not copied here.
CREATE TABLE feedback_messages (
  id TEXT PRIMARY KEY,
  feedback_id TEXT NOT NULL REFERENCES feedback(id),
  author TEXT NOT NULL CHECK (author IN ('account', 'team')),
  -- Who on the team wrote it (the Odoo user). Never shown to the account.
  author_ref TEXT,
  body TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX feedback_messages_ticket ON feedback_messages(feedback_id, created_at, id);

-- The account's ticket list orders by (last_message_at DESC, id DESC).
CREATE INDEX feedback_account_recent ON feedback(account_id, last_message_at, id);
-- The team's incremental sync orders by (updated_at, id).
CREATE INDEX feedback_updated ON feedback(updated_at, id);
