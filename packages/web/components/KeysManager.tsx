"use client";

import { useRef, useState, useTransition } from "react";
import { DataTable } from "./DataTable";
import { createKey, revokeKey, rollKey } from "@/app/app/actions";
import type { ApiKey, KeyMode } from "@/lib/api/types";
import { formatIsoDay, formatTimeUtc } from "@/lib/pricing";
import { track } from "@/lib/analytics/client";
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
        track("api_key_created", { mode });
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
        <DataTable
            data={keys}
            noun="keys"
            searchLabel="Search keys"
            empty="No keys yet. Create one to start calling the API."
            pageSize={25}
            columns={[
              { id: "name", accessorKey: "name", header: "Name", cell: (c) => <b style={{ fontWeight: 500 }}>{c.row.original.name}</b> },
              { id: "prefix", accessorKey: "prefix", header: "Key", cell: (c) => <span className="mono muted">{c.row.original.prefix}…</span> },
              {
                id: "mode",
                accessorFn: (k) => (k.revoked_at ? "Revoked" : k.mode === "live" ? "Live" : "Test"),
                header: "Mode",
                meta: { filter: { label: "Mode", all: "All modes" } },
                cell: (c) => {
                  const v = c.getValue() as string;
                  return <span className={v === "Revoked" ? "badge bad" : v === "Live" ? "badge ok" : "badge"}>{v}</span>;
                },
              },
              { id: "created_at", accessorKey: "created_at", header: "Created", cell: (c) => formatIsoDay(c.row.original.created_at) },
              { id: "last_used_at", accessorFn: (k) => k.last_used_at ?? "", header: "Last used", cell: (c) => lastUsed(c.row.original) },
              {
                id: "actions",
                header: () => <span className="sr">Actions</span>,
                enableSorting: false,
                meta: { align: "right", frozen: "right", label: "Actions" },
                cell: (c) => {
                  const k = c.row.original;
                  return k.revoked_at ? null : (
                    <span className="row" style={{ justifyContent: "flex-end", gap: 2 }}>
                      <button type="button" className="ia" aria-label={`Roll key ${k.name}`} title="Roll key" onClick={() => openConfirm(k, "roll")} disabled={pending}><Roll /></button>
                      <button type="button" className="ia" aria-label={`Revoke key ${k.name}`} title="Revoke key" onClick={() => openConfirm(k, "revoke")} disabled={pending}><Trash /></button>
                    </span>
                  );
                },
              },
            ]}
          />
      </section>

      <Sheet
        open={sheet}
        onClose={closeSheet}
        title={secret ? `Key ${secret.verb}` : "Create key"}
        description={secret ? "Copy it now. It is shown once. Store it as SNAPFZZ_API_KEY." : "The key is shown once. Test keys use a separate monthly grant."}
        onSubmit={secret ? undefined : create}
        footer={
          secret ? (
            <>
              <CopyButton text={secret.value} className="btn dark sm" label="Copy key" event={null} />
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
