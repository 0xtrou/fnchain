// billing status | orders | invoices | quote | plan | topup | cancel, perks list | set, draws status |
// pull | history. Plan changes, top-ups and cancelling need an approval on the website. A first plan
// and top-ups are paid on the checkout page in the browser; a plan change for a subscriber changes the
// one subscription (ADR-047): an upgrade charges the prorated difference to the saved card, a
// downgrade starts at renewal.
import type { App } from "../app";
import { withApproval } from "../approvals";
import { command } from "../builder";
import { usage } from "../errors";
import { day, kv, table, usd } from "../output";

type Balance = { monthly: string; bonus: string; prepaid: string; total: string; period_end: string | null };
type State = {
  subscription: { plan_id: string; billing: string; status: string; period_start: string; period_end: string; cancel_at_period_end: boolean } | null;
  balance: Balance;
  test_balance: Balance;
  benefits: { slots: number; selected: string[]; trials: { benefit: string; until: string }[]; can_change: boolean };
  draws: { pulls_available: number; pity: number; legendary_hard_pity: number; guarantee: string | null };
};
type Changed = State & { plan_change: { direction: "upgrade" | "downgrade"; charge_usd_cents: number | null; extra_credits: string | null; applies_at: string | null } };
type Quote = { plan_id: string; billing: string; list_usd_cents: number; discount_usd_cents: number; total_usd_cents: number; credits_month: string };
type Checkout = { checkout_url: string; order_id: string; amount_usd_cents?: number; quote?: Quote };
type Order = { id: string; kind: string; status: string; plan_id: string | null; billing: string | null; credits: string | null; total_usd_cents: number; created_at: string };
type Pull = { id: string; created_at: string; rarity: string; reward: { id: string; name: string }; guaranteed: boolean };

const PLANS = ["lite", "pro", "max"] as const;
const state = (app: App) => app.api.get<State>("billing", "/v1/billing");

function checkoutText(app: App, r: Checkout): string {
  const { c } = app;
  const opened = app.interactive && app.open(r.checkout_url);
  return [`${c.ok("✓")} Order ${c.muted(r.order_id)} is ready to pay${r.amount_usd_cents !== undefined ? ` (${usd(r.amount_usd_cents)})` : r.quote ? ` (${usd(r.quote.total_usd_cents)})` : ""}.`, `  ${opened ? "Opened" : "Pay here"}: ${c.link(r.checkout_url, r.checkout_url)}`].join("\n");
}

export const status = command<App>("billing.status", "1.0.0")
  .summary("Plan, credits left and when they renew.")
  .handle(async (_p, app) => {
    const s = await state(app);
    const { c } = app;
    const sub = s.subscription;
    app.print(
      s,
      () =>
        kv([
          ["Plan", sub ? `${c.bold(sub.plan_id.toUpperCase())} · ${sub.billing === "year" ? "yearly" : "monthly"} · ${sub.status}` : c.muted("no plan")],
          ["Renews", sub ? (sub.cancel_at_period_end ? c.warn(`ends ${day(sub.period_end)}`) : day(sub.period_end)) : undefined],
          ["Credits", c.bold(s.balance.total)],
          ["  monthly", s.balance.monthly],
          ["  bonus", s.balance.bonus],
          ["  prepaid", s.balance.prepaid],
          ["Test credits", s.test_balance.total],
          ["Perks", `${s.benefits.selected.length} of ${s.benefits.slots}${s.benefits.selected.length ? `: ${s.benefits.selected.join(", ")}` : ""}`],
          ["Draws left", String(s.draws.pulls_available)],
        ], c),
      () => s.balance.total,
    );
  });

export const orders = command<App>("billing.orders", "1.0.0")
  .summary("Plan and top-up orders.")
  .handle(async (_p, app) => {
    const r = await app.api.get<{ orders: Order[] }>("billing", "/v1/billing/orders");
    const { c } = app;
    app.print(r, () => table(r.orders, [{ head: "Order", get: (o) => c.muted(o.id) }, { head: "Date", get: (o) => day(o.created_at) }, { head: "What", get: (o) => (o.kind === "topup" ? `${o.credits} credits` : `${(o.plan_id ?? "").toUpperCase()} ${o.billing ?? ""}`) }, { head: "Total", get: (o) => usd(o.total_usd_cents), align: "right" }, { head: "Status", get: (o) => (o.status === "paid" ? c.ok(o.status) : o.status === "failed" ? c.bad(o.status) : c.warn(o.status)) }], c));
  });

type Invoice = { id: string; kind: string; amount_usd_cents: number; discount_usd_cents: number; refund_due_usd_cents: number; status: string; period_start: string | null; period_end: string | null; created_at: string };

export const invoices = command<App>("billing.invoices", "1.0.0")
  .summary("Invoices, newest first.")
  .handle(async (_p, app) => {
    const r = await app.api.get<{ invoices: Invoice[] }>("billing", "/v1/billing/invoices");
    const { c } = app;
    app.print(r, () => table(r.invoices, [{ head: "Invoice", get: (i) => c.muted(i.id) }, { head: "Date", get: (i) => day(i.created_at) }, { head: "For", get: (i) => i.kind }, { head: "Period", get: (i) => (i.period_start ? `${day(i.period_start)} to ${day(i.period_end)}` : "") }, { head: "Amount", get: (i) => usd(i.amount_usd_cents), align: "right" }, { head: "Status", get: (i) => i.status }], c));
  });

const planFlags = <T extends ReturnType<typeof command<App>>>(b: T) =>
  b.arg("plan", `Plan: ${PLANS.join(", ")}.`).flag("billing", "string", "Pay every month or every year.", { values: ["month", "year"], default: "month" });

function planInput(p: { args: Record<string, unknown>; flags: Record<string, unknown> }) {
  const plan = String(p.args.plan).toLowerCase();
  if (!(PLANS as readonly string[]).includes(plan)) throw usage(`Plan must be one of: ${PLANS.join(", ")}.`);
  return { plan_id: plan, billing: String(p.flags.billing) };
}

export const quote = planFlags(command<App>("billing.quote", "1.0.0"))
  .summary("Price a plan for this account, with any promotion.")
  .handle(async (p, app) => {
    const qd = await app.api.send<Quote>("billing", "/v1/billing/quote", "POST", planInput(p));
    app.print(qd, () => kv([["Plan", `${qd.plan_id.toUpperCase()} · ${qd.billing}`], ["List price", usd(qd.list_usd_cents)], ["Discount", qd.discount_usd_cents ? app.c.ok(`-${usd(qd.discount_usd_cents)}`) : "none"], ["Total", app.c.bold(usd(qd.total_usd_cents))], ["Credits a month", qd.credits_month]], app.c));
  });

export const plan = planFlags(command<App>("billing.plan", "1.0.0"))
  .summary("Choose or change plan: approve on the website. A first plan is paid on the checkout page.")
  .needsApproval()
  .example("snapfzz billing plan pro --billing year")
  .handle(async (p, app) => {
    const input = planInput(p);
    if ((await state(app)).subscription) {
      const s = await withApproval(app, p, "billing.plan_change", input, (headers) => app.api.send<Changed>("billing", "/v1/billing/plan-change", "POST", input, headers));
      const pc = s.plan_change;
      app.print(s, () =>
        pc.direction === "upgrade"
          ? `${app.c.ok("✓")} Upgraded to ${input.plan_id.toUpperCase()}. Charged ${usd(pc.charge_usd_cents ?? 0)} today; extra credits arrive when the payment is confirmed.`
          : `${app.c.ok("✓")} Switches to ${input.plan_id.toUpperCase()} on ${day(pc.applies_at)}. No charge today.`,
      );
      return;
    }
    const r = await withApproval(app, p, "billing.checkout", input, (headers) => app.api.send<Checkout>("billing", "/v1/billing/checkout", "POST", input, headers));
    app.print(r, () => checkoutText(app, r), () => r.checkout_url);
  });

export const topup = command<App>("billing.topup", "1.0.0")
  .summary("Buy credits: approve on the website, then pay on the checkout page.")
  .arg("credits", "Whole credits, like 5000 (one credit is $0.01).")
  .needsApproval()
  .handle(async (p, app) => {
    const credits = String(p.args.credits);
    if (!/^[1-9]\d{0,11}$/.test(credits)) throw usage("Credits must be a whole number, like 5000.");
    const r = await withApproval(app, p, "billing.topup", { credits }, (headers) => app.api.send<Checkout>("billing", "/v1/billing/topup", "POST", { credits }, headers));
    app.print(r, () => checkoutText(app, r), () => r.checkout_url);
  });

export const cancel = command<App>("billing.cancel", "1.0.0")
  .summary("Cancel the plan at the end of the period. Needs approval.")
  .needsApproval()
  .handle(async (p, app) => {
    const s = await withApproval(app, p, "billing.cancel", {}, (headers) => app.api.send<State>("billing", "/v1/billing/cancel", "POST", undefined, headers));
    app.print(s, () => `${app.c.ok("✓")} Your plan ends on ${day(s.subscription?.period_end)}. Credits stay usable until then.`);
  });

export const perksList = command<App>("perks.list", "1.0.0")
  .summary("Perks you picked and the ones you can pick.")
  .handle(async (_p, app) => {
    const [s, pricing] = await Promise.all([state(app), app.api.get<{ benefits: { id: string; name: string; description: string; min_plan: string; available: boolean }[] }>("billing", "/v1/pricing", "none")]);
    const picked = new Set(s.benefits.selected);
    const rows = pricing.benefits.filter((b) => b.available);
    const { c } = app;
    app.print(
      { slots: s.benefits.slots, selected: s.benefits.selected, can_change: s.benefits.can_change, trials: s.benefits.trials, available: rows },
      () => [`${s.benefits.selected.length} of ${s.benefits.slots} slots used${s.benefits.can_change ? "" : c.muted(" · picks change once a period")}`, "", table(rows, [{ head: "", get: (b) => (picked.has(b.id) ? c.ok("●") : c.muted("○")) }, { head: "ID", get: (b) => c.muted(b.id) }, { head: "Perk", get: (b) => c.bold(b.name) }, { head: "From", get: (b) => b.min_plan.toUpperCase() }, { head: "What you get", get: (b) => b.description }], c)].join("\n"),
    );
  });

export const perksSet = command<App>("perks.set", "1.0.0")
  .summary("Pick your perks (replaces the current picks).")
  .arg("ids", "Perk ids from snapfzz perks list.", { variadic: true })
  .writes()
  .handle(async (p, app) => {
    const s = await app.api.send<State>("billing", "/v1/benefits", "PUT", { selected: p.args.ids as string[] });
    app.print(s.benefits, () => `${app.c.ok("✓")} Perks: ${s.benefits.selected.join(", ") || "none"}`);
  });

const RARITY: Record<string, "muted" | "info" | "warn" | "brand"> = { common: "muted", rare: "info", epic: "warn", legendary: "brand" };

export const drawsStatus = command<App>("draws.status", "1.0.0")
  .summary("Draws left this month and how close the guaranteed reward is.")
  .handle(async (_p, app) => {
    const d = (await state(app)).draws;
    app.print(d, () => kv([["Draws left", app.c.bold(String(d.pulls_available))], ["Since last legendary", `${d.pity} of ${d.legendary_hard_pity}`], ["Monthly guarantee", d.guarantee ?? "none"]], app.c), () => String(d.pulls_available));
  });

export const drawsPull = command<App>("draws.pull", "1.0.0")
  .summary("Use draws. Results are rolled on the server.")
  .flag("count", "number", "How many draws to use.", { default: 1 })
  .writes()
  .handle(async (p, app) => {
    const r = await app.api.send<{ pulls: Pull[]; draws: State["draws"] }>("billing", "/v1/draws/pull", "POST", { count: p.flags.count });
    const { c } = app;
    const tint = (x: Pull) => c[RARITY[x.rarity] ?? "muted"](x.rarity);
    app.print(r, () => [...r.pulls.map((x) => `${tint(x)}  ${c.bold(x.reward.name)}${x.guaranteed ? c.muted(" (guaranteed)") : ""}`), "", c.muted(`${r.draws.pulls_available} draws left.`)].join("\n"));
  });

export const drawsHistory = command<App>("draws.history", "1.0.0")
  .summary("Past draws, newest first.")
  .handle(async (_p, app) => {
    const r = await app.api.get<{ pulls: Pull[] }>("billing", "/v1/draws/history");
    app.print(r, () => table(r.pulls, [{ head: "Date", get: (x) => day(x.created_at) }, { head: "Rarity", get: (x) => app.c[RARITY[x.rarity] ?? "muted"](x.rarity) }, { head: "Reward", get: (x) => x.reward.name }], app.c));
  });

export default [status, orders, invoices, quote, plan, topup, cancel, perksList, perksSet, drawsStatus, drawsPull, drawsHistory];
