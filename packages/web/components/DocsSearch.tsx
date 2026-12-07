"use client";

import MiniSearch from "minisearch";
import { useRouter } from "next/navigation";
import { useId, useRef, useState } from "react";
import { trackDocsSearch } from "@/lib/analytics/client";
import type { SearchDoc } from "@/lib/search-index";

const MAX = 8;

function buildIndex(docs: SearchDoc[]): MiniSearch<SearchDoc> {
  const ms = new MiniSearch<SearchDoc>({
    fields: ["title", "summary", "text"],
    storeFields: ["section", "title", "href", "summary"],
    // Split on dots and dashes too, so "decode" finds evm.tx.decode.
    tokenize: (s) => s.split(/[\s.,:;/()[\]{}"'`_\-+=→|]+/u).filter(Boolean),
    searchOptions: {
      boost: { title: 3, summary: 2 },
      prefix: true,
      fuzzy: 0.2,
      combineWith: "AND",
      // Live APIs and pages before coming-soon APIs.
      boostDocument: (_id, _term, stored) => (String(stored?.section ?? "").endsWith("coming soon") ? 0.6 : 1),
    },
  });
  ms.addAll(docs);
  return ms;
}

type Hit = Pick<SearchDoc, "id" | "section" | "title" | "href" | "summary">;

/** Full-text search over docs pages, API pages and error codes. The index loads on first focus. */
export function DocsSearch() {
  const router = useRouter();
  const listId = useId();
  const index = useRef<MiniSearch<SearchDoc> | null>(null);
  const loading = useRef<Promise<void> | null>(null);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [active, setActive] = useState(0);
  const [open, setOpen] = useState(false);
  const [failed, setFailed] = useState(false);

  function load(): Promise<void> {
    loading.current ??= fetch("/search-index.json")
      .then((r) => (r.ok ? (r.json() as Promise<SearchDoc[]>) : Promise.reject(new Error(String(r.status)))))
      .then((docs) => {
        index.current = buildIndex(docs);
        setFailed(false);
      })
      .catch(() => {
        loading.current = null;
        setFailed(true);
      });
    return loading.current;
  }

  function run(q: string) {
    setQuery(q);
    setActive(0);
    if (!q.trim()) return setHits([]);
    const go = () => {
      const ms = index.current;
      if (!ms) return;
      // Every word first; if nothing has them all, any word.
      const all = ms.search(q);
      const found = (all.length ? all : ms.search(q, { combineWith: "OR" })).slice(0, MAX) as unknown as Hit[];
      setHits(found);
      trackDocsSearch(q, found.length);
    };
    if (index.current) go();
    else void load().then(go);
  }

  function pick(h: Hit | undefined) {
    if (!h) return;
    setOpen(false);
    setQuery("");
    setHits([]);
    router.push(h.href);
  }

  function onKey(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(a + 1, hits.length - 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(a - 1, 0)); }
    else if (e.key === "Enter") { e.preventDefault(); pick(hits[active]); }
    else if (e.key === "Escape") { setOpen(false); }
  }

  const showList = open && query.trim().length > 0;
  return (
    <div className="docs-search" onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false); }}>
      <input
        type="search"
        className="input docs-search-input"
        placeholder="Search docs"
        aria-label="Search docs"
        role="combobox"
        aria-expanded={showList}
        aria-controls={listId}
        aria-activedescendant={showList && hits[active] ? `${listId}-${active}` : undefined}
        value={query}
        onFocus={() => { setOpen(true); void load(); }}
        onChange={(e) => { setOpen(true); run(e.target.value); }}
        onKeyDown={onKey}
      />
      {showList && (
        <ul id={listId} role="listbox" className="docs-search-list">
          {failed ? (
            <li className="docs-search-empty">Couldn&apos;t load search. Try again.</li>
          ) : hits.length === 0 ? (
            <li className="docs-search-empty">No results for &ldquo;{query.trim()}&rdquo;.</li>
          ) : (
            hits.map((h, i) => (
              <li key={h.id} id={`${listId}-${i}`} role="option" aria-selected={i === active}>
                <button type="button" tabIndex={-1} onMouseEnter={() => setActive(i)} onClick={() => pick(h)}>
                  <span className="docs-search-sec">{h.section}</span>
                  <span className={h.id.startsWith("page:") ? "docs-search-title" : "docs-search-title mono"}>{h.title}</span>
                  <span className="docs-search-sum">{h.summary}</span>
                </button>
              </li>
            ))
          )}
        </ul>
      )}
    </div>
  );
}
