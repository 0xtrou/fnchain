"use client";

import Link from "next/link";
import { useMemo, useState } from "react";

export type CatalogRow = {
  id: string;
  endpoint: string;
  summary: string;
  chain: string;
  chainLabel: string;
  group: string;
  groupLabel: string;
  tier: string;
  tierLabel: string;
  /** Credits per call as a credit string ("0.001"); null when quoted. */
  credits: string | null;
};

type Opt = { id: string; label: string };

export function CatalogBrowser({ rows, chains, groups, tiers }: { rows: CatalogRow[]; chains: Opt[]; groups: Opt[]; tiers: Opt[] }) {
  const [q, setQ] = useState("");
  const [chain, setChain] = useState("all");
  const [group, setGroup] = useState("all");
  const [tier, setTier] = useState("all");

  const shown = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return rows.filter(
      (r) =>
        (chain === "all" || r.chain === chain) &&
        (group === "all" || r.group === group) &&
        (tier === "all" || r.tier === tier) &&
        (!needle || `${r.id} ${r.endpoint} ${r.summary}`.toLowerCase().includes(needle)),
    );
  }, [rows, q, chain, group, tier]);

  const reset = () => {
    setQ("");
    setChain("all");
    setGroup("all");
    setTier("all");
  };

  return (
    <div className="stack" style={{ gap: 20 }}>
      <div className="cat-filters">
        <div className="field" style={{ flex: "2 1 260px" }}>
          <label htmlFor="cat-q">Search</label>
          <input id="cat-q" className="input" type="search" placeholder="Search by name, route or what it does" value={q} onChange={(e) => setQ(e.target.value)} />
        </div>
        <div className="field" style={{ flex: "1 1 160px" }}>
          <label htmlFor="cat-group">Group</label>
          <select id="cat-group" className="input" value={group} onChange={(e) => setGroup(e.target.value)}>
            <option value="all">All groups</option>
            {groups.map((g) => (
              <option key={g.id} value={g.id}>{g.label}</option>
            ))}
          </select>
        </div>
        <div className="field" style={{ flex: "1 1 140px" }}>
          <label htmlFor="cat-tier">Tier</label>
          <select id="cat-tier" className="input" value={tier} onChange={(e) => setTier(e.target.value)}>
            <option value="all">All tiers</option>
            {tiers.map((g) => (
              <option key={g.id} value={g.id}>{g.label}</option>
            ))}
          </select>
        </div>
      </div>
      <div role="group" aria-label="Chain" className="cat-chains">
        <button type="button" className={chain === "all" ? "chip on" : "chip"} aria-pressed={chain === "all"} onClick={() => setChain("all")}>All chains</button>
        {chains.map((c) => (
          <button key={c.id} type="button" className={chain === c.id ? "chip on" : "chip"} aria-pressed={chain === c.id} onClick={() => setChain(c.id)}>
            {c.label}
          </button>
        ))}
      </div>
      <p className="muted" style={{ fontSize: 14 }} aria-live="polite">
        {shown.length} of {rows.length} APIs{" "}
        {(q || chain !== "all" || group !== "all" || tier !== "all") && (
          <button type="button" className="linklike" onClick={reset}>Clear filters</button>
        )}
      </p>
      <div className="card" style={{ overflow: "hidden" }}>
        <div className="tbl-scroll">
          <table className="tbl">
            <thead>
              <tr><th>API</th><th>Route</th><th>Chain</th><th>Group</th><th>Tier</th><th className="r">Credits per call</th></tr>
            </thead>
            <tbody>
              {shown.map((r) => (
                <tr key={r.id}>
                  <td>
                    <Link href={`/docs/api/${r.id}`} className="mono" style={{ fontWeight: 500 }}>{r.id}</Link>
                    <div className="sub cat-sum">{r.summary}</div>
                  </td>
                  <td><span className="mono muted">{r.endpoint}</span></td>
                  <td>{r.chainLabel}</td>
                  <td>{r.groupLabel}</td>
                  <td><span className="badge">{r.tierLabel}</span></td>
                  <td className="r">{r.credits === null ? "Quoted" : r.credits}</td>
                </tr>
              ))}
              {shown.length === 0 && (
                <tr><td colSpan={6} className="muted" style={{ padding: "32px 24px", whiteSpace: "normal" }}>No API matches. Try fewer filters.</td></tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
