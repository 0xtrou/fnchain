"use client";

import { useRef, useState, useTransition } from "react";
import { createKey, revokeKey, rollKey } from "@/app/app/actions";
import type { ApiKey, KeyMode } from "@/lib/api/types";
import { formatIsoDay, formatTimeUtc } from "@/lib/pricing";
import { CopyButton } from "./CopyButton";
import { Roll, Trash } from "./Icons";

type Secret = { name: string; value: string; verb: string };

function lastUsed(k: ApiKey) {
  if (!k.last_used_at) return "Never";
  const d = new Date(k.last_used_at);
  const today = new Date();
  const same = d.toISOString().slice(0, 10) === today.toISOString().slice(0, 10);
  return same ? `${formatTimeUtc(k.last_used_at)} today` : formatIsoDay(k.last_used_at);
}

export function KeysManager({ keys }: { keys: ApiKey[] }) {
  const [secret, setSecret] = useState<Secret | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [fieldError, setFieldError] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [mode, setMode] = useState<KeyMode>("live");
  const [pending, start] = useTransition();
  const [confirm, setConfirm] = useState<{ key: ApiKey; kind: "roll" | "revoke" } | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const nameRef = useRef<HTMLInputElement>(null);

  function openConfirm(key: ApiKey, kind: "roll" | "revoke") {
    setConfirm({ key, kind });
    dialog.current?.showModal();
  }
  function closeConfirm() {
    dialog.current?.close();
    setConfirm(null);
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
        if (r.ok) setSecret({ name: key.name, value: r.data.secret, verb: "rolled" });
        else setError(r.message);
      } else {
        const r = await revokeKey(key.id);
        if (!r.ok) setError(r.message);
      }
    });
  }

  return (
    <>
      {secret && (
        <div className="secret-box" role="status">
          <div>
            <b style={{ fontWeight: 600 }}>Key {secret.verb}: {secret.name}</b>
            <p className="muted" style={{ fontSize: 14 }}>Copy it now. It is shown once. Store it as GUMPBOX_API_KEY.</p>
          </div>
          <code>{secret.value}</code>
          <div className="row" style={{ gap: 8 }}>
            <CopyButton text={secret.value} className="btn dark sm" label="Copy key" />
            <button type="button" className="btn sm" onClick={() => setSecret(null)}>Done</button>
          </div>
        </div>
      )}
      {error && <div className="notice bad" role="alert">{error}</div>}

      <section className="card">
        <div className="tbl-head">
          <div><h2>API keys</h2><p>For servers, bots and CI. Agents in Claude or ChatGPT sign in with MCP instead.</p></div>
          <button type="button" className="btn dark sm" onClick={() => nameRef.current?.focus()}>Create key</button>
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
              {keys.length === 0 && <tr><td colSpan={6} className="muted">No keys yet. Create one below.</td></tr>}
            </tbody>
          </table>
        </div>
      </section>

      <form className="card panel" style={{ maxWidth: 640, padding: 20 }} onSubmit={create}>
        <div>
          <h2 style={{ fontSize: 16 }}>Create key</h2>
          <p className="muted" style={{ fontSize: 14 }}>The key is shown once. Test keys use a separate monthly grant and are never billed.</p>
        </div>
        <div className="form-grid m-1col">
          <div className="field">
            <label htmlFor="kn">Name</label>
            <input id="kn" ref={nameRef} className="input" value={name} onChange={(e) => setName(e.target.value)} placeholder="payments-service" maxLength={60} required aria-describedby={fieldError ? "kn-err" : undefined} />
            {fieldError && <span id="kn-err" className="err" role="alert">{fieldError}</span>}
          </div>
          <div className="field">
            <label htmlFor="km">Mode</label>
            <select id="km" className="input" value={mode} onChange={(e) => setMode(e.target.value as KeyMode)}>
              <option value="live">Live</option>
              <option value="test">Test</option>
            </select>
          </div>
        </div>
        <div className="form-actions">
          <button type="submit" className="btn dark sm" disabled={pending}>{pending ? "Working…" : "Create key"}</button>
        </div>
      </form>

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
