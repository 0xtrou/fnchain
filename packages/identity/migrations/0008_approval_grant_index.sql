-- approval.grant_id references agent_grant(id): index it, so deleting or
-- checking a grant does not scan every approval (release gate SQL check).
CREATE INDEX approval_grant ON approval(grant_id);
