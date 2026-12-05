import type { Metadata } from "next";
import { LogsView } from "@/components/LogsView";
import { withSession } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import { now } from "@/lib/env";
import { parseState, toQuery, toSearch } from "@/lib/logs";

export const metadata: Metadata = { title: "Logs" };

export default async function LogsPage({ searchParams }: { searchParams: Promise<Record<string, string | string[] | undefined>> }) {
  const state = parseState(await searchParams);
  const search = toSearch(state);
  const { list, error, keys } = await withSession(async (api, t) => {
    const keys = await api.listKeys(t).then((r) => r.keys, () => []);
    try {
      return { list: await api.logs(t, toQuery(state, now().getTime())), error: null, keys };
    } catch (e) {
      if (isApiError(e) && e.unauthorized) throw e;
      return { list: null, error: isApiError(e) ? e.message : "Something went wrong.", keys };
    }
  }, `/app/logs${search ? `?${search}` : ""}`);
  const keyNames = Object.fromEntries(keys.map((k) => [k.id, k.name]));

  return (
    <>
      <div className="page-head">
        <div>
          <h1>Logs</h1>
          <p>Every request with its request and response. Kept {list?.retention_days ?? 30} days. Appears about a minute after the call.</p>
        </div>
      </div>
      <LogsView state={state} list={list} error={error} keyNames={keyNames} />
    </>
  );
}
