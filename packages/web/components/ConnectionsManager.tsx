"use client";

import { useRef, useState, useTransition } from "react";
import { disconnectApp, saveConnectionLimit } from "@/app/app/actions";
import type { Connection } from "@/lib/api/types";
import { formatIsoDay, formatUsd } from "@/lib/pricing";

export type ScopeLabels = Record<string, string>;

function ago(iso: string | null, now: number): string {
  if (!iso) return "Never used";
  const m = Math.max(0, Math.round((now - Date.parse(iso)) / 60_000));
  if (m < 1) return "Used just now";
  if (m < 60) return `Used ${m} min ago`;
  if (m < 48 * 60) return `Used ${Math.round(m / 60)} h ago`;
  return `Used ${formatIsoDay(iso, false)}`;
}

function Row({ c, scopes, now, onDisconnect }: { c: Connection; scopes: ScopeLabels; now: number; onDisconnect: (c: Connection) => void }) {
  const [editing, setEditing] = useState(false);
  const [val, setVal] = useState(c.daily_limit_usd_cents === null ? "" : (c.daily_limit_usd_cents / 100).toFixed(2));
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const pct = c.daily_limit_usd_cents ? Math.min(100, Math.round((c.spent_today_usd_cents / c.daily_limit_usd_cents) * 100)) : 0;

  function save(e: React.FormEvent) {
    e.preventDefault();
    const t = val.replace(/[$,\s]/g, "");
    const n = t === "" ? null : Math.round(Number(t) * 100);
    if (n !== null && (!Number.isFinite(n) || n < 0)) {
      setError("Enter an amount in dollars, or leave empty for no limit.");
      return;
    }
    start(async () => {
      const r = await saveConnectionLimit(c.id, n);
      if (r.ok) {
        setEditing(false);
        setError(null);
      } else setError(r.message);
    });
  }

  return (
    <li className="conn">
      <span className="conn-icon" aria-hidden="true">{c.client_name[0]}</span>
      <div className="conn-main">
        <div className="row" style={{ gap: 10, flexWrap: "wrap" }}>
          <b style={{ fontWeight: 600 }}>{c.client_name}</b>
          <span className="faint" style={{ fontSize: 13 }}>Connected {formatIsoDay(c.created_at)} · {ago(c.last_used_at, now)}</span>
        </div>
        <div className="chips" style={{ marginTop: 6 }}>
          {c.scopes.map((s) => <span key={s} className="chip-s">{scopes[s] ?? s}</span>)}
        </div>
        {editing ? (
          <form onSubmit={save} className="conn-edit">
            <div className="field" style={{ maxWidth: 220 }}>
              <label htmlFor={`lim-${c.id}`}>Daily limit in dollars</label>
              <input id={`lim-${c.id}`} className="input num" inputMode="decimal" value={val} onChange={(e) => setVal(e.target.value)} placeholder="No limit" />
              {error && <span className="err" role="alert">{error}</span>}
            </div>
            <div className="row" style={{ gap: 8 }}>
              <button type="button" className="btn sm" onClick={() => setEditing(false)}>Cancel</button>
              <button type="submit" className="btn dark sm" disabled={pending}>{pending ? "Saving…" : "Save"}</button>
            </div>
          </form>
        ) : (
          <div className="conn-limit">
            <span className="meter" style={{ width: 120 }} role="img" aria-label={c.daily_limit_usd_cents ? `${pct}% of the daily limit used` : "No daily limit"}>
              <span style={{ width: `${pct}%` }} />
            </span>
            <span className="num" style={{ fontSize: 14 }}>
              {formatUsd(c.spent_today_usd_cents)} <span className="faint">{c.daily_limit_usd_cents === null ? "today, no limit" : `of ${formatUsd(c.daily_limit_usd_cents)} today`}</span>
            </span>
            <button type="button" className="linklike muted" style={{ fontSize: 13 }} onClick={() => setEditing(true)}>Change limit</button>
          </div>
        )}
      </div>
      <button type="button" className="btn sm danger" onClick={() => onDisconnect(c)}>Disconnect</button>
    </li>
  );
}

export function ConnectionsManager({ connections, scopes, nowMs }: { connections: Connection[]; scopes: ScopeLabels; nowMs: number }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [target, setTarget] = useState<Connection | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const active = connections.filter((c) => !c.revoked_at);
  const past = connections.filter((c) => c.revoked_at);

  function ask(c: Connection) {
    setTarget(c);
    setError(null);
    dialog.current?.showModal();
  }
  function confirm() {
    if (!target) return;
    start(async () => {
      const r = await disconnectApp(target.id);
      if (r.ok) {
        dialog.current?.close();
        setTarget(null);
      } else setError(r.message);
    });
  }

  return (
    <>
      <section className="card">
        <div className="tbl-head"><div><h2>Connected apps</h2><p>Apps that sign in with OAuth and call APIs on your behalf.</p></div></div>
        {active.length ? (
          <ul className="conn-list">
            {active.map((c) => <Row key={c.id} c={c} scopes={scopes} now={nowMs} onDisconnect={ask} />)}
          </ul>
        ) : (
          <p className="muted" style={{ padding: "0 24px 24px" }}>No apps connected yet. Add the server URL to Claude, ChatGPT or any MCP client and approve it here.</p>
        )}
      </section>
      {past.length > 0 && (
        <section className="card">
          <div className="tbl-head"><div><h2>Disconnected</h2></div></div>
          <ul className="conn-list">
            {past.map((c) => (
              <li key={c.id} className="conn" style={{ opacity: 0.6 }}>
                <span className="conn-icon" aria-hidden="true">{c.client_name[0]}</span>
                <div className="conn-main"><b style={{ fontWeight: 600 }}>{c.client_name}</b><div className="faint" style={{ fontSize: 13 }}>Disconnected {formatIsoDay(c.revoked_at!)}</div></div>
              </li>
            ))}
          </ul>
        </section>
      )}
      <dialog ref={dialog} className="modal" aria-labelledby="disc-title" onClose={() => setTarget(null)}>
        {target && (
          <>
            <h2 id="disc-title">Disconnect {target.client_name}?</h2>
            <p className="muted" style={{ marginTop: 8 }}>It stops working at once. You can connect it again from the app.</p>
            {error && <p className="form-error" role="alert" style={{ marginTop: 8 }}>{error}</p>}
            <div className="actions">
              <button type="button" className="btn sm" autoFocus onClick={() => dialog.current?.close()}>Cancel</button>
              <button type="button" className="btn sm dark danger-solid" onClick={confirm} disabled={pending}>{pending ? "Disconnecting…" : "Disconnect"}</button>
            </div>
          </>
        )}
      </dialog>
    </>
  );
}
