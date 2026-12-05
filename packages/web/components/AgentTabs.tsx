"use client";

import { useState } from "react";
import { CopyButton } from "./CopyButton";

export type AgentTab = { name: string; cmd: string; note: string };

export function AgentTabs({ tabs }: { tabs: AgentTab[] }) {
  const [i, setI] = useState(0);
  const t = tabs[i]!;
  return (
    <div className="tabs-box">
      <div role="tablist" aria-label="Agent" className="tabs-list">
        {tabs.map((x, n) => (
          <button key={x.name} type="button" role="tab" id={`tab-${n}`} aria-selected={n === i} aria-controls="tab-panel" className={n === i ? "tab on" : "tab"} onClick={() => setI(n)}>
            {x.name}
          </button>
        ))}
      </div>
      <div role="tabpanel" id="tab-panel" aria-labelledby={`tab-${i}`}>
        <div className="code-wrap">
          <pre className="code" style={{ borderRadius: 0, border: 0 }}>{t.cmd}</pre>
          <CopyButton text={t.cmd} className="btn sm code-copy" />
        </div>
        <p className="muted" style={{ padding: "12px 16px", fontSize: 14, borderTop: "1px solid var(--line)" }}>{t.note}</p>
      </div>
    </div>
  );
}
