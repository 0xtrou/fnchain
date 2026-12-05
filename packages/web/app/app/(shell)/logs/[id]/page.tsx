import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { CopyIconButton, JsonBlock } from "@/components/JsonBlock";
import { withSession } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { LogMessage } from "@/lib/api/types";
import { apiById } from "@/lib/config";
import { formatCredits } from "@/lib/credits";
import { formatBytes, formatStamp, statusTone, valueLabel } from "@/lib/logs";
import { formatNumber } from "@/lib/pricing";

export const metadata: Metadata = { title: "Request" };

/** The body as JSON when it is JSON, else as text. */
function parsed(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}

function Exchange({ title, message, redactedNote }: { title: string; message: LogMessage; redactedNote: string }) {
  const headers = Object.entries(message.headers);
  const { body } = message;
  const notes = [
    body.truncated ? `Shows the first part of the body: ${formatBytes(body.text.length)} of ${formatBytes(body.bytes)}.` : null,
    body.redacted ? redactedNote : null,
  ].filter(Boolean);
  return (
    <section className="card lg-sec" aria-label={title}>
      <div className="lg-sec-head">
        <h2>{title}</h2>
        <span className="row">
          <CopyIconButton text={JSON.stringify({ headers: message.headers, body: body.text === "" ? null : parsed(body.text) }, null, 2)} label={`Copy ${title.toLowerCase()} as JSON`} />
        </span>
      </div>
      <div className="stack" style={{ gap: 8 }}>
        <div className="lg-sec-head">
          <h3>Headers</h3>
          {headers.length > 0 && <CopyIconButton text={JSON.stringify(message.headers, null, 2)} label={`Copy ${title.toLowerCase()} headers`} />}
        </div>
        {headers.length === 0 ? (
          <p className="lg-note">No headers kept.</p>
        ) : (
          <table className="lg-hdrs">
            <tbody>
              {headers.map(([k, v]) => <tr key={k}><th scope="row" className="mono">{k}</th><td className="mono">{v}</td></tr>)}
            </tbody>
          </table>
        )}
      </div>
      <JsonBlock title="Body" text={body.text} note={notes.join(" ") || undefined} />
    </section>
  );
}

export default async function LogDetailPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  const loaded = await withSession(async (api, t) => {
    try {
      const [detail, keys] = await Promise.all([api.logDetail(t, id), api.listKeys(t).then((r) => r.keys, () => [])]);
      return { detail, keys, gone: false };
    } catch (e) {
      if (isApiError(e) && e.status === 404) return null;
      if (isApiError(e) && e.status === 410) return { detail: null, keys: [], gone: true };
      throw e;
    }
  }, `/app/logs/${id}`);
  if (!loaded) notFound();
  const { detail, keys, gone } = loaded;
  const crumb = (
    <nav className="lg-crumb" aria-label="Breadcrumb">
      <Link href="/app/logs">Logs</Link>
      <span aria-hidden="true">›</span>
      <span className="mono" aria-current="page">{id}</span>
    </nav>
  );
  if (!detail) {
    return (
      <>
        {crumb}
        <div className="page-head"><div><h1>Request</h1></div></div>
        <div className="lg-empty" style={{ margin: 0 }}>
          <span>{gone ? "The stored request and response are not available. They are written a few seconds after the call." : "This request is not available."}</span>
          <Link href="/app/logs" className="btn sm">Back to logs</Link>
        </div>
      </>
    );
  }
  const { log, request, response } = detail;
  const keyName = keys.find((k) => k.id === log.key_id)?.name ?? log.key_id;
  const known = apiById(log.api_id);
  return (
    <>
      {crumb}
      <div className="page-head">
        <div>
          <h1 className="lg-title mono" style={{ fontSize: 20 }}>{log.method} {log.path}</h1>
          <p>{formatStamp(log.ts)}</p>
        </div>
        <span className={`badge ${statusTone(log.status)}`}>{log.status}{log.error_code ? ` · ${log.error_code}` : ""}</span>
      </div>

      <section className="card lg-sec" aria-label="Summary">
        <dl className="kv lg-kv">
          <div><dt>Request id</dt><dd><span className="mono">{log.request_id}</span><CopyIconButton text={log.request_id} label="Copy request id" /></dd></div>
          <div><dt>API</dt><dd>{known ? <Link href={`/docs/api/${log.api_id}`} className="mono">{log.api_id}</Link> : <span className="mono">{log.api_id}</span>}{log.api_version > 0 && <span className="faint">v{log.api_version}</span>}</dd></div>
          <div><dt>Key</dt><dd>{keyName}</dd></div>
          <div><dt>Mode</dt><dd>{valueLabel(log.mode)}</dd></div>
          <div><dt>Channel</dt><dd>{valueLabel(log.channel)}</dd></div>
          <div><dt>Credits</dt><dd className="num">{formatCredits(log.credits)}</dd></div>
          <div><dt>Latency</dt><dd className="num">{formatNumber(log.latency_ms)} ms</dd></div>
          {log.tier && <div><dt>Tier</dt><dd>{log.tier}</dd></div>}
          {log.colo && <div><dt>Region</dt><dd>{log.colo}</dd></div>}
        </dl>
      </section>

      {request && response ? (
        <div className="lg-two">
          <Exchange title="Request" message={request} redactedNote="Text that looked like a key or a recovery phrase was replaced." />
          <Exchange title="Response" message={response} redactedNote="Text that looked like a key or a recovery phrase was replaced." />
        </div>
      ) : (
        <div className="lg-empty" style={{ margin: 0 }}>
          <span>This request was logged before request and response were kept.</span>
        </div>
      )}
    </>
  );
}
