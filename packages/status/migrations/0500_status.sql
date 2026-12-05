-- Status domain (ADR-030). Database snapfzz-status, binding STATUS; not snapfzz-core.
-- Written only by snapfzz-status-probe.

-- One row per probe run: every component's result for that minute, as JSON
-- [{"c":"api","s":200,"ms":42,"st":"up"}, ...]. Kept 7 days.
CREATE TABLE IF NOT EXISTS status_check (
  minute INTEGER PRIMARY KEY,
  body TEXT NOT NULL
);

-- Per component and hour: checks by state and a latency histogram ("bucket:count,...").
-- Written once the hour is over. Kept 7 days.
CREATE TABLE IF NOT EXISTS status_hour (
  hour INTEGER NOT NULL,
  component TEXT NOT NULL,
  up INTEGER NOT NULL,
  slow INTEGER NOT NULL,
  down INTEGER NOT NULL,
  lat TEXT NOT NULL,
  PRIMARY KEY (hour, component)
) WITHOUT ROWID;

-- The same per component and UTC day, from the hour rows. Kept.
CREATE TABLE IF NOT EXISTS status_day (
  day INTEGER NOT NULL,
  component TEXT NOT NULL,
  up INTEGER NOT NULL,
  slow INTEGER NOT NULL,
  down INTEGER NOT NULL,
  lat TEXT NOT NULL,
  PRIMARY KEY (day, component)
) WITHOUT ROWID;

-- Two failed checks in a row open an incident at the first; the first good check ends it. Kept.
CREATE TABLE IF NOT EXISTS status_incident (
  id INTEGER PRIMARY KEY,
  component TEXT NOT NULL,
  started INTEGER NOT NULL,
  ended INTEGER
);
CREATE INDEX IF NOT EXISTS status_incident_open ON status_incident (component) WHERE ended IS NULL;
CREATE INDEX IF NOT EXISTS status_incident_started ON status_incident (started);

-- since: the first stored run (Unix ms), shown as "Monitoring since".
CREATE TABLE IF NOT EXISTS status_meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) WITHOUT ROWID;
