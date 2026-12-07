import { CopyButton } from "@/components/CopyButton";
import { formatIsoDay } from "@/lib/pricing";

/** Page header for a docs page: eyebrow, title, one-line summary. */
export function DocsHead({ eyebrow, title, badge, updated, children }: { eyebrow: string; title: string; badge?: { label: string; tone?: "info" }; updated?: string; children: React.ReactNode }) {
  return (
    <div className="stack" style={{ gap: 10 }}>
      <span className="faint" style={{ fontSize: 13 }}>{eyebrow}</span>
      <h1 className="docs-h1">
        {title}
        {badge && <span className={badge.tone ? `badge ${badge.tone}` : "badge"} style={{ verticalAlign: "middle", marginLeft: 8, fontSize: 13 }}>{badge.label}</span>}
      </h1>
      <p className="lead" style={{ fontSize: 17 }}>{children}</p>
      {updated && (
        <p className="faint" style={{ fontSize: 13 }}>
          Updated <time dateTime={updated}>{formatIsoDay(updated)}</time>
        </p>
      )}
    </div>
  );
}

/** Who a connection method is for and what it needs, before the steps. */
export function SetupFacts({ items }: { items: [string, React.ReactNode][] }) {
  return (
    <dl className="facts">
      {items.map(([k, v]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd>{v}</dd>
        </div>
      ))}
    </dl>
  );
}

/** A copyable code block. `copy` is the text copied when it differs from what is shown. */
export function CodeBlock({ code, copy }: { code: string; copy?: string }) {
  return (
    <div className="code-wrap">
      <pre className="code">{code}</pre>
      <CopyButton text={copy ?? code} className="btn sm code-copy" />
    </div>
  );
}

/** A numbered section: what to do, and why. */
export function Step({ n, id, title, purpose, children }: { n?: number; id: string; title: string; purpose: React.ReactNode; children?: React.ReactNode }) {
  return (
    <section className="dstep" aria-labelledby={`${id}-h`}>
      {n !== undefined && <span className="dstep-n" aria-hidden>{n}</span>}
      <div className="dstep-body">
        <h2 id={id} className="dstep-h"><span id={`${id}-h`}>{title}</span></h2>
        <p className="muted">{purpose}</p>
        {children}
      </div>
    </section>
  );
}

/** A two-column reference table: name and what it is for. */
export function RefTable({ head, rows }: { head: [string, string]; rows: [React.ReactNode, React.ReactNode][] }) {
  return (
    <div className="tbl-wrap">
      <table className="tbl">
        <thead>
          <tr><th scope="col">{head[0]}</th><th scope="col">{head[1]}</th></tr>
        </thead>
        <tbody>
          {rows.map(([a, b], i) => (
            <tr key={i}><td className="mono" style={{ whiteSpace: "nowrap" }}>{a}</td><td className="wrap-cell">{b}</td></tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
