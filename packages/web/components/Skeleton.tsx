import type { CSSProperties, ReactNode } from "react";

/*
 * The one skeleton system for loading states. Every data route has a loading.tsx built from these pieces.
 * Rule: a skeleton reuses the real page's layout classes (page-head, card, tbl, figs, panel, cols-auto, ...)
 * so the page does not move when the content arrives. Static text is painted over (SkInk) or written as is;
 * only data becomes a bar. Shimmer is off under prefers-reduced-motion (skeleton.css).
 */

type Size = number | string;

/** The page's skeleton root. `display: contents`, so children stay direct children of the page container. */
export function SkeletonRoot({ label = "Loading", children }: { label?: string; children: ReactNode }) {
  return (
    <div className="sk-root" role="status" aria-busy="true" aria-live="polite">
      <span className="sr">{label}</span>
      {children}
    </div>
  );
}

/** A block: a button, an input, a card image, a circle. */
export function Skeleton({ w, h, r, circle, className, style }: { w?: Size; h?: Size; r?: Size; circle?: boolean; className?: string; style?: CSSProperties }) {
  return <span className={`${circle ? "sk c" : "sk"}${className ? ` ${className}` : ""}`} aria-hidden="true" style={{ width: w, height: h, borderRadius: r, ...style }} />;
}

/** A bar inside a line of text. The line keeps the height the real text has. */
export function SkText({ w = "8em" }: { w?: Size }) {
  return <span className="sk-t" aria-hidden="true" style={{ width: w }} />;
}

/** Text we know in advance, painted over. Wraps exactly like the real string. */
export function SkInk({ children }: { children: ReactNode }) {
  return <span className="sk-ink" aria-hidden="true">{children}</span>;
}

/** .page-head. `title` is the real heading; `sub` is a string (painted) or a node; `actions` are button widths in px. */
export function PageHeadSkeleton({ title, sub, actions = [], bare }: { title?: string; sub?: ReactNode; actions?: Size[]; bare?: boolean }) {
  const h1 = <h1>{title ?? <SkText w={140} />}</h1>;
  return (
    <div className="page-head">
      {bare ? h1 : <div>{h1}{sub !== undefined && <p className="muted">{typeof sub === "string" ? <SkInk>{sub}</SkInk> : sub}</p>}</div>}
      {actions.length > 0 && (
        <div className="row" style={{ gap: 8 }}>
          {actions.map((w, i) => <Skeleton key={i} w={w} h={32} r={8} />)}
        </div>
      )}
    </div>
  );
}

/** One figure: its real label, and a sample of the caption under it (painted, so it wraps like the real one). No `note`: no caption line. */
export type SkFig = { label: string; note?: string };

/** .card.figs: the row of big numbers. */
export function FigsSkeleton({ figs, label = "Summary" }: { figs: SkFig[]; label?: string }) {
  return (
    <section className="card figs m-2col" aria-label={label}>
      {figs.map((f) => (
        <div className="fig" key={f.label}>
          <span className="fl">{f.label}</span>
          <span className="fv"><SkText w="60%" /></span>
          {f.note && <span className="fc"><SkInk>{f.note}</SkInk></span>}
        </div>
      ))}
    </section>
  );
}

/** .card.panel with an optional heading row. `pad` matches the pages that set padding: 20. */
export function PanelSkeleton({ title, note, pad, maxWidth, children }: { title?: ReactNode; note?: ReactNode; pad?: boolean; maxWidth?: number; children?: ReactNode }) {
  const style: CSSProperties = {};
  if (pad) style.padding = 20;
  if (maxWidth) style.maxWidth = maxWidth;
  return (
    <section className="card panel" style={style}>
      {title !== undefined && <div className="panel-head"><h2>{title}</h2>{note}</div>}
      {children}
    </section>
  );
}

/** The daily bars of DayBars: 140 px tall, axis under it. */
export function BarsSkeleton({ days = 30 }: { days?: number }) {
  const heights = Array.from({ length: days }, (_, i) => 30 + ((i * 37) % 61));
  return (
    <div>
      <div className="bars sk-bars" aria-hidden="true">
        {heights.map((h, i) => <span key={i} className="sk" style={{ height: `${h}%` }} />)}
      </div>
      <div className="bars-axis fc"><span><SkText w={44} /></span><span><SkText w={36} /></span></div>
    </div>
  );
}

export type SkCol = {
  /** Header text, as the real table has it. */
  h: string;
  r?: boolean;
  /** text (default), mono, badge, meter, actions or none */
  kind?: "text" | "mono" | "badge" | "meter" | "actions" | "none";
  w?: Size;
  /** A second line under the cell (.sub). */
  sub?: Size;
  /** Header is visually hidden (the actions column). */
  hidden?: boolean;
};

function Cell({ c, row }: { c: SkCol; row: number }) {
  const w = c.w ?? 84;
  const vary = typeof w === "number" ? Math.round(w * (1 - ((row * 7) % 4) * 0.08)) : w;
  switch (c.kind) {
    case "badge": return <Skeleton w={52} h={22} r={999} style={{ display: "inline-block", verticalAlign: "middle" }} />;
    case "meter": return <div className="row" style={{ gap: 10 }}><Skeleton w={72} h={6} r={9} /><SkText w={52} /></div>;
    case "actions": return <span className="row" style={{ justifyContent: "flex-end", gap: 2 }}><Skeleton w={32} h={32} r={6} /><Skeleton w={32} h={32} r={6} /></span>;
    case "none": return null;
    default:
      return (
        <>
          <SkText w={vary} />
          {c.sub !== undefined && <div className="sub"><SkText w={c.sub} /></div>}
        </>
      );
  }
}

/** Real .tbl rows with placeholder cells. Headers are the real labels. */
export function TableSkeleton({ cols, rows }: { cols: SkCol[]; rows: number }) {
  return (
    <div className="tbl-scroll">
      <table className="tbl">
        <thead>
          <tr>{cols.map((c) => <th key={c.h} className={c.r ? "r" : undefined}>{c.hidden ? <span className="sr">{c.h}</span> : c.h}</th>)}</tr>
        </thead>
        <tbody>
          {Array.from({ length: rows }, (_, i) => (
            <tr key={i}>
              {cols.map((c) => <td key={c.h} className={c.r || c.kind === "actions" ? "r" : undefined}><Cell c={c} row={i} /></td>)}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** A table card: .card > .tbl-head + table. `sub` is the real caption or a node; `action` is the button width. */
export function TableCardSkeleton({ title, sub, action, cols, rows }: { title: string; sub?: ReactNode; action?: Size; cols: SkCol[]; rows: number }) {
  return (
    <section className="card" style={{ minWidth: 0 }}>
      <div className="tbl-head">
        <div><h2>{title}</h2>{sub !== undefined && <p>{typeof sub === "string" ? <SkInk>{sub}</SkInk> : sub}</p>}</div>
        {action !== undefined && <Skeleton w={action} h={32} r={8} />}
      </div>
      <TableSkeleton cols={cols} rows={rows} />
    </section>
  );
}

/** .chips with .chip-s tags. */
export function ChipsSkeleton({ widths }: { widths: number[] }) {
  return <div className="chips">{widths.map((w, i) => <Skeleton key={i} w={w} h={28} r={6} />)}</div>;
}

/** .field: label over a 40 px input. */
export function FieldSkeleton({ label, hint }: { label: string; hint?: string }) {
  return (
    <div className="field">
      <span className="label"><SkInk>{label}</SkInk></span>
      <Skeleton h={40} r={8} />
      {hint && <span className="hint"><SkInk>{hint}</SkInk></span>}
    </div>
  );
}

/** .kv: read-only name and value pairs. */
export function KvSkeleton({ labels }: { labels: string[] }) {
  return (
    <dl className="kv">
      {labels.map((l) => <div key={l}><dt>{l}</dt><dd><SkText w={160} /></dd></div>)}
    </dl>
  );
}

/** One .conn row of the connected apps list. */
export function ConnRowSkeleton() {
  return (
    <li className="conn">
      <Skeleton w={40} h={40} r={10} />
      <div className="conn-main">
        <div className="row" style={{ gap: 10, flexWrap: "wrap" }}>
          <b style={{ fontWeight: 600 }}><SkInk>Claude Code</SkInk></b>
          <span className="faint" style={{ fontSize: 13 }}><SkInk>Connected 23 Nov 2026 · 12:21 UTC today</SkInk></span>
        </div>
        <div className="chips" style={{ marginTop: 6 }}>
          <Skeleton w={96} h={28} r={6} /><Skeleton w={76} h={28} r={6} /><Skeleton w={110} h={28} r={6} />
        </div>
        <div className="conn-limit">
          <Skeleton w={120} h={6} r={9} />
          <span className="num" style={{ fontSize: 14 }}><SkText w={150} /></span>
        </div>
      </div>
      <Skeleton w={95} h={32} r={8} className="conn-btn" />
    </li>
  );
}

/** The card grid of the draws and perks pages: one placeholder per card, same grid and card proportions as the real cards. */
export function GachaGridSkeleton({ count, label }: { count: number; label: string }) {
  return (
    <ul className="gcards" aria-label={label}>
      {Array.from({ length: count }, (_, i) => (
        <li key={i} className="gslot"><div className="gcard"><span className="sk sk-pcard" aria-hidden="true" /></div></li>
      ))}
    </ul>
  );
}

/** The quote box of the plan sheet while the price is fetched. */
export function QuoteSkeleton() {
  return (
    <>
      <div className="line"><SkText w={130} /><SkText w={56} /></div>
      <div className="line"><SkText w={100} /><SkText w={48} /></div>
      <div className="line total"><SkText w={90} /><SkText w={64} /></div>
    </>
  );
}
