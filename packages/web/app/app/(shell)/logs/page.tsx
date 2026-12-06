import type { Metadata } from "next";
import Link from "next/link";
import { LogsView } from "@/components/LogsView";
import { withSession } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import { now } from "@/lib/env";
import { parseState, toQuery, toSearch } from "@/lib/logs";

export const metadata: Metadata = { title: "Logs" };

export default async function LogsPage({ searchParams }: { searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const state = parseState(await searchParams);
  const search = toSearch(state);
  const { list, error, keys, canExport } = await withSession(async (api, t) => {
    const keys = await api.listKeys(t).then((r) => r.keys, () => []);
    const canExport = await api.billing(t).then((b) => b.perks?.logs_export === true, () => false);
    try {
      return { list: await api.logs(t, toQuery(state, now().getTime())), error: null, keys, canExport };
    } catch (e) {
      if (isApiError(e) && e.unauthorized) throw e;
      return { list: null, error: isApiError(e) ? e.message : "Something went wrong.", keys, canExport };
    }
  }, `/app/logs${search ? `?${search}` : ""}`);
  const keyNames = Object.fromEntries(keys.map((k) => [k.id, k.name]));

  return (
    <>
      <div className="page-head">
        <div>
          <h1>Logs</h1>
          <p>Every request with its request and response. Kept {list?.retention_days ?? 365} days. Appears about a minute after the call.</p>
        </div>
        {canExport
          ? <a className="btn sm" href="/app/logs-export" download>Export as NDJSON</a>
          : <Link className="btn sm" href="/app/benefits">Add logs export</Link>}
      </div>
      <LogsView state={state} list={list} error={error} keyNames={keyNames} />
    </>
  );
}
