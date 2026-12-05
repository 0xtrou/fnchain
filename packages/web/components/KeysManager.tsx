"use client";

import { useRef, useState, useTransition } from "react";
import { createKey, revokeKey, rollKey } from "@/app/app/actions";
import type { ApiKey, KeyMode } from "@/lib/api/types";
import { formatIsoDay, formatTimeUtc } from "@/lib/pricing";
import { CopyButton } from "./CopyButton";
import { Roll, Trash } from "./Icons";
import { Sheet } from "./Sheet";

type Secret = { name: string; value: string; verb: string };

function lastUsed(k: ApiKey) {
  if (!k.last_used_at) return "Never";
  const d = new Date(k.last_used_at);
  const today = new Date();
  const same = d.toISOString().slice(0, 10) === today.toISOString().slice(0, 10);
  return same ? `${formatTimeUtc(k.last_used_at)} today` : formatIsoDay(k.last_used_at);
}

export function KeysManager({ keys }: { keys: ApiKey[] }) {
  const [sheet, setSheet] = useState(false);
  const [secret, setSecret] = useState<Secret | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [fieldError, setFieldError] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [mode, setMode] = useState<KeyMode>("live");
  const [pending, start] = useTransition();
  const [confirm, setConfirm] = useState<{ key: ApiKey; kind: "roll" | "revoke" } | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);

  function openConfirm(key: ApiKey, kind: "roll" | "revoke") {
    setConfirm({ key, kind });
    dialog.current?.showModal();
  }
  function closeConfirm() {
    dialog.current?.close();
    setConfirm(null);
  }

  function openCreate() {
    setSecret(null);
    setError(null);
    setFieldError(null);
    setName("");
    setMode("live");
    setSheet(true);
  }
  function closeSheet() {
    setSheet(false);
    setSecret(null);
  }

  function create(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setFieldError(null);
    start(async () => {
      const r = await createKey(name, mode);
      if (r.ok) {
        setSecret({ name: r.data.key.name, value: r.data.secret, verb: "created" });
        setName("");
      } else if (r.field === "name") setFieldError(r.message);
      else setError(r.message);
    });
  }

  function confirmAction() {
    if (!confirm) return;
    const { key, kind } = confirm;
    closeConfirm();
    setError(null);
    start(async () => {
      if (kind === "roll") {
        const r = await rollKey(key.id);
        if (r.ok) {
          setSecret({ name: key.name, value: r.data.secret, verb: "rolled" });
          setSheet(true);
        }
        else setError(r.message);
      } else {
        const r = await revokeKey(key.id);
        if (!r.ok) setError(r.message);
      }
    });
  }

  return (
    <>
      {error && !sheet && <div className="notice bad" role="alert">{error}</div>}

      <section className="card">
        <div className="tbl-head">
          <div><h2>API keys</h2><p>For servers, bots and CI. Agents in Claude or ChatGPT sign in with MCP instead.</p></div>
          <button type="button" className="btn dark sm" onClick={openCreate}>Create key</button>
        </div>
        <div className="tbl-scroll">
          <table className="tbl">
            <thead>
              <tr><th>Name</th><th>Key</th><th>Mode</th><th>Created</th><th>Last used</th><th><span className="sr">Actions</span></th></tr>
            </thead>
            <tbody>
              {keys.map((k) => (
                <tr key={k.id} style={k.revoked_at ? { opacity: 0.55 } : undefined}>
                  <td><b style={{ fontWeight: 500 }}>{k.name}</b></td>
                  <td><span className="mono muted">{k.prefix}…</span></td>
                  <td>
                    {k.revoked_at ? <span className="badge bad">Revoked</span> : k.mode === "live" ? <span className="badge ok">Live</span> : <span className="badge">Test</span>}
                  </td>
                  <td>{formatIsoDay(k.created_at)}</td>
                  <td>{lastUsed(k)}</td>
                  <td className="r">
                    {!k.revoked_at && (
                      <span className="row" style={{ justifyContent: "flex-end", gap: 2 }}>
                        <button type="button" className="ia" aria-label={`Roll key ${k.name}`} title="Roll key" onClick={() => openConfirm(k, "roll")} disabled={pending}><Roll /></button>
                        <button type="button" className="ia" aria-label={`Revoke key ${k.name}`} title="Revoke key" onClick={() => openConfirm(k, "revoke")} disabled={pending}><Trash /></button>
                      </span>
                    )}
                  </td>
                </tr>
              ))}
              {keys.length === 0 && <tr><td colSpan={6} className="muted">No keys yet. Create one to start calling the API.</td></tr>}
            </tbody>
          </table>
        </div>
      </section>

      <Sheet
        open={sheet}
        onClose={closeSheet}
        title={secret ? `Key ${secret.verb}` : "Create key"}
        description={secret ? "Copy it now. It is shown once. Store it as SNAPFZZ_API_KEY." : "The key is shown once. Test keys use a separate monthly grant and are never billed."}
        onSubmit={secret ? undefined : create}
        footer={
          secret ? (
            <>
              <CopyButton text={secret.value} className="btn dark sm" label="Copy key" />
              <button type="button" className="btn sm" onClick={closeSheet}>Done</button>
            </>
          ) : (
            <>
              {error && <span className="form-error" role="alert">{error}</span>}
              <button type="button" className="btn sm" onClick={closeSheet}>Cancel</button>
              <button type="submit" className="btn dark sm" disabled={pending}>{pending ? "Working…" : "Create key"}</button>
            </>
          )
        }
      >
        {secret ? (
          <div className="secret-box" role="status">
            <b style={{ fontWeight: 600 }}>{secret.name}</b>
            <code>{secret.value}</code>
          </div>
        ) : (
          <>
            <div className="field">
              <label htmlFor="kn">Name</label>
              <input id="kn" className="input" value={name} onChange={(e) => setName(e.target.value)} placeholder="payments-service" maxLength={60} required autoFocus aria-describedby={fieldError ? "kn-err" : undefined} />
              {fieldError && <span id="kn-err" className="err" role="alert">{fieldError}</span>}
            </div>
            <div className="field">
              <label htmlFor="km">Mode</label>
              <select id="km" className="input" value={mode} onChange={(e) => setMode(e.target.value as KeyMode)}>
                <option value="live">Live</option>
                <option value="test">Test</option>
              </select>
            </div>
          </>
        )}
      </Sheet>

      <dialog ref={dialog} className="modal" onClose={() => setConfirm(null)} aria-labelledby="confirm-title">
        {confirm && (
          <>
            <h2 id="confirm-title">{confirm.kind === "roll" ? `Roll ${confirm.key.name}?` : `Revoke ${confirm.key.name}?`}</h2>
            <p className="muted" style={{ marginTop: 8 }}>
              {confirm.kind === "roll"
                ? "You get a new secret. The old key stops working at once."
                : "The key stops working at once. This cannot be undone."}
            </p>
            <div className="actions">
              <button type="button" className="btn sm" onClick={closeConfirm} autoFocus>Cancel</button>
              <button type="button" className={confirm.kind === "revoke" ? "btn sm dark danger-solid" : "btn sm dark"} onClick={confirmAction}>
                {confirm.kind === "roll" ? "Roll key" : "Revoke key"}
              </button>
            </div>
          </>
        )}
      </dialog>
    </>
  );
}
