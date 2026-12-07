// Client side of the sale (MEM-059): marketing pages are prerendered, so which promotion is live is decided here,
// from the visitor's clock. The server HTML (and the first browser render, so hydration agrees) shows the
// promotion that was live at build time; one render later the clock wins.
import { useSyncExternalStore } from "react";
import type { PlanCard, Sale, SaleVariants } from "./sale";

const subscribe = (notify: () => void) => {
  // A sale starts or ends while the page is open: read the clock again now and then. React re-renders only on a change.
  const id = setInterval(notify, 30_000);
  return () => clearInterval(id);
};

const activeId = (windows: SaleVariants["windows"], t: number): string | null =>
  windows.find((w) => Date.parse(w.starts_at) <= t && t < Date.parse(w.ends_at))?.id ?? null;

export function useSaleState(v: SaleVariants): { sale: Sale | null; prices: PlanCard[] } {
  const id = useSyncExternalStore(
    subscribe,
    () => activeId(v.windows, Date.now()),
    () => v.initialId,
  );
  const live = id ? v.promos[id] : undefined;
  return live ?? { sale: null, prices: v.none };
}
