// FNCHAIN_MOCK=1: the same Backend interface answered from in-memory fixtures. State lives per process.
// Draw odds, plan prices and the promotion come from the config packages, like the real service.
import { annual, benefits as benefitConfig, catalog, legendaryHardPity, plans, promotions, rarities, rewards, topup as topupConfig } from "../config";
import { formatCredits, toMc } from "../credits";
import { OAUTH_SCOPES } from "../oauth";
import { now as envNow } from "../env";
import { activePromotion, planPerks, planPrice } from "../pricing";
import { ApiError } from "./errors";
import { createApprovalsMock } from "./mock-approvals";
import { createFeedbackMock } from "./mock-feedback";
import { createJackpotMock } from "./mock-jackpot";
import { createLogsMock } from "./mock-logs";
import { createPlanChangeMock } from "./mock-plan-change";
import type {
  Account,
  ApiKey,
  Backend,
  Connection,
  BillingPeriod,
  BillingState,
  DrawState,
  KeyMode,
  Order,
  Passkey,
  PayLink,
  PlanId,
  Pull,
  Quote,
  Usage,
  UsageCall,
  UsageDay,
} from "./types";

export const MOCK_SESSION = "mock_session";
// Every credit amount here is millicredits, like the backend (ADR-029). Cents per 1,000 credits
// is cents per 1,000,000 mc.
const TOPUP_CENTS_PER_MILLION_MC = topupConfig.usd_cents_per_thousand_credits;
const DAY = 86_400_000;

type MockOptions = { now?: () => Date; rng?: () => number };

type PayLinkRecord = PayLink & { account_email: string };

type State = {
  account: Account;
  keys: ApiKey[];
  connections: Connection[];
  billing: BillingState;
  orders: Order[];
  pulls: Pull[];
  payLinks: Map<string, PayLinkRecord>;
  magic: Map<string, { email: string; browser: string }>;
  passkeys: Passkey[];
  seq: number;
  /** Rarity ranks dropped since the start of the month, for the monthly guarantee. */
  monthBest: number;
};

const KNOWN_CLIENTS: Record<string, { name: string }> = {
  claude: { name: "Claude" },
  chatgpt: { name: "ChatGPT" },
  codex: { name: "Codex" },
  cursor: { name: "Grok Build" },
  vscode: { name: "VS Code" },
};
const knownClient = (id: string) => KNOWN_CLIENTS[id];

const rarityRank = (id: string) => Math.max(0, rarities.findIndex((r) => r.id === id));

function seeded(seed: number) {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

function isoDay(t: number) {
  return new Date(t).toISOString().slice(0, 10);
}

export function createMock(opts: MockOptions = {}) {
  const clock = opts.now ?? (() => new Date());
  const rng = opts.rng ?? Math.random;
  const t0 = clock().getTime();
  const iso = (offsetMs = 0) => new Date(clock().getTime() + offsetMs).toISOString();

  const monthStart = new Date(Date.UTC(clock().getUTCFullYear(), clock().getUTCMonth(), 1));
  const monthEnd = new Date(Date.UTC(clock().getUTCFullYear(), clock().getUTCMonth() + 1, 1));

  const pro = plans.find((p) => p.id === "pro")!;

  const state: State = {
    account: { id: "acc_demo", email: "linh@acme.dev", name: "Linh", created_at: iso(-40 * DAY) },
    keys: [
      {
        id: "key_trading_bot",
        name: "trading-bot",
        prefix: "fnchain_live_8fK2",
        mode: "live",
        created_at: iso(-23 * DAY),
        last_used_at: iso(-2 * 60_000),
        revoked_at: null,
      },
      {
        id: "key_claude_code",
        name: "claude-code",
        prefix: "fnchain_live_Zp4w",
        mode: "live",
        created_at: iso(-12 * DAY),
        last_used_at: iso(-3 * 3_600_000),
        revoked_at: null,
      },
      {
        id: "key_ci_tests",
        name: "ci-tests",
        prefix: "fnchain_test_q91X",
        mode: "test",
        created_at: iso(-3 * DAY),
        last_used_at: iso(-2 * DAY),
        revoked_at: null,
      },
      {
        id: "key_old_script",
        name: "old-script",
        prefix: "fnchain_live_Lm07",
        mode: "live",
        created_at: iso(-60 * DAY),
        last_used_at: iso(-30 * DAY),
        revoked_at: iso(-29 * DAY),
      },
    ],
    connections: [
      {
        id: "con_claude_code",
        client_id: "claude",
        client_name: "Claude Code",
        scopes: ["apis", "usage", "pay_links"],
        daily_limit_usd_cents: 500,
        spent_today_usd_cents: 112,
        created_at: iso(-12 * DAY),
        last_used_at: iso(-4 * 60_000),
        revoked_at: null,
      },
      {
        id: "con_chatgpt",
        client_id: "chatgpt",
        client_name: "ChatGPT",
        scopes: ["apis", "usage"],
        daily_limit_usd_cents: 200,
        spent_today_usd_cents: 40,
        created_at: iso(-5 * DAY),
        last_used_at: iso(-2 * 3_600_000),
        revoked_at: null,
      },
    ],
    billing: {
      subscription: {
        plan_id: "pro",
        billing: "month",
        status: "active",
        period_start: monthStart.toISOString(),
        period_end: monthEnd.toISOString(),
        cancel_at_period_end: false,
      },
      scheduled_change: null,
      balance: {
        monthly: 11_204_310,
        bonus: 0,
        prepaid: 1_000_000, // millicredits: 1,000 credits
        total: 12_204_310,
        period_end: monthEnd.toISOString(),
      },
      test_balance: { monthly: 100_000, bonus: 0, prepaid: 0, total: 100_000, period_end: monthEnd.toISOString() },
      benefits: {
        slots: pro.benefit_slots,
        selected: ["wallet_x2", "rate_x2", "x402_no_markup"],
        trials: [{ benefit: "pnl_unlimited", until: iso(5 * DAY) }],
        can_change: true,
      },
      draws: { pulls_available: 2, pity: 19, legendary_hard_pity: legendaryHardPity, guarantee: pro.gacha_monthly_guarantee },
      free_calls: [{ scope: "document", remaining: 200, until: iso(20 * DAY) }],
      perks: { log_retention_days: 365, logs_export: false, x402_plan_price: true, sla_percent: null, services: [] },
    },
    orders: [
      { id: "ord_demo_2", kind: "topup", status: "paid", plan_id: null, billing: null, credits: 1_000_000, total_usd_cents: 1200, created_at: iso(-2 * DAY) },
      { id: "ord_demo_1", kind: "subscription", status: "paid", plan_id: "pro", billing: "month", credits: 20_000_000, total_usd_cents: pro.price_usd_month * 100, created_at: monthStart.toISOString() },
    ],
    pulls: [],
    payLinks: new Map(),
    magic: new Map(),
    passkeys: [],
    seq: 100,
    monthBest: 0,
  };

  state.payLinks.set("demo-topup", {
    token: "demo-topup",
    kind: "topup",
    plan_id: null,
    credits: 5_000_000,
    amount_usd_cents: 5 * TOPUP_CENTS_PER_MILLION_MC,
    account_email_hint: "l***@acme.dev",
    expires_at: iso(2 * DAY),
    account_email: state.account.email,
  });
  state.payLinks.set("demo-upgrade", {
    token: "demo-upgrade",
    kind: "upgrade",
    plan_id: "max",
    credits: null,
    amount_usd_cents: 59_900,
    account_email_hint: "l***@acme.dev",
    expires_at: iso(2 * DAY),
    account_email: state.account.email,
  });

  const nextId = (prefix: string) => `${prefix}_${(++state.seq).toString(36)}`;
  const authed = (token: string) => {
    if (token !== MOCK_SESSION) throw new ApiError(401, { type: "unauthorized", code: "invalid_session", message: "Sign in to continue." });
  };
  const randomSecret = (mode: KeyMode) => {
    const chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let s = "";
    for (let i = 0; i < 32; i++) s += chars[Math.floor(rng() * chars.length)];
    return `fnchain_${mode}_${s}`;
  };
  const clone = <T>(v: T): T => structuredClone(v);

  // Usage fixtures: deterministic per day so charts do not jump on reload.
  const usageDays = (days: number, mode: KeyMode): UsageDay[] => {
    const out: UsageDay[] = [];
    const scale = mode === "test" ? 0.02 : 1;
    for (let i = days - 1; i >= 0; i--) {
      const t = t0 - i * DAY;
      const r = seeded(Math.floor(t / DAY));
      const trend = 0.55 + 0.45 * ((days - i) / days);
      const weekend = [0, 6].includes(new Date(t).getUTCDay()) ? 0.6 : 1;
      const calls = Math.round((5000 + r() * 4500) * trend * weekend * scale);
      const failed = Math.round(calls * (0.002 + r() * 0.006));
      out.push({ date: isoDay(t), calls, failed, credits: Math.round((calls - failed) * (4 + r() * 3)) });
    }
    return out;
  };

  const liveKeys = () => state.keys.filter((k) => k.mode === "live" && !k.revoked_at);

  function applyOrder(order: Order) {
    if (order.status === "paid") return;
    order.status = "paid";
    const b = state.billing;
    if (order.kind === "topup" && order.credits) {
      b.balance.prepaid += order.credits;
      b.balance.total += order.credits;
    }
    if (order.kind === "subscription" && order.plan_id) {
      const plan = plans.find((p) => p.id === order.plan_id)!;
      const billing = (order.billing ?? "month") as BillingPeriod;
      const perks = planPerks(plan, billing, annual);
      b.subscription = {
        plan_id: plan.id as PlanId,
        billing,
        status: "active",
        period_start: iso(),
        period_end: new Date(clock().getTime() + (billing === "year" ? 365 : 30) * DAY).toISOString(),
        cancel_at_period_end: false,
      };
      b.balance.monthly = toMc(plan.credits_month);
      b.balance.total = b.balance.monthly + b.balance.bonus + b.balance.prepaid;
      b.benefits.slots = perks.slots;
      b.benefits.selected = b.benefits.selected.slice(0, perks.slots);
      b.draws.pulls_available += perks.draws;
      b.draws.guarantee = plan.gacha_monthly_guarantee;
    }
  }

  const planChange = createPlanChangeMock(() => state.billing, clock);

  function quoteFor(plan_id: string, billing: BillingPeriod): Quote {
    const plan = plans.find((p) => p.id === plan_id);
    if (!plan) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", message: "Unknown plan.", field: "plan_id" });
    const promo = activePromotion(promotions, clock(), plan.id);
    const price = planPrice(plan, billing, annual, promo);
    return {
      plan_id,
      billing,
      list_usd_cents: price.list_cents,
      discount_usd_cents: price.discount_cents,
      total_usd_cents: price.total_cents,
      promotion_id: price.promotion_id,
      promotion_months: price.promotion_id ? price.discount_months : null,
      credits_month: toMc(plan.credits_month),
    };
  }

  function rollRarity(): string {
    const total = rarities.reduce((s, r) => s + r.weight, 0);
    let x = rng() * total;
    for (const r of rarities) {
      x -= r.weight;
      if (x < 0) return r.id;
    }
    return rarities[0]!.id;
  }

  function pullOnce(): Pull {
    const d = state.billing.draws;
    const pityBefore = d.pity;
    let rarity = rollRarity();
    let guaranteed = false;
    if (d.pity + 1 >= d.legendary_hard_pity) {
      rarity = "legendary";
      guaranteed = true;
    }
    d.pulls_available -= 1;
    // The last pull of the month is upgraded when nothing at or above the plan guarantee has dropped.
    if (d.pulls_available === 0 && d.guarantee && state.monthBest < rarityRank(d.guarantee) && rarityRank(rarity) < rarityRank(d.guarantee)) {
      rarity = d.guarantee;
      guaranteed = true;
    }
    state.monthBest = Math.max(state.monthBest, rarityRank(rarity));
    d.pity = rarity === "legendary" ? 0 : d.pity + 1;
    const pool = rewards.filter((r) => r.rarity === rarity);
    const reward = pool[Math.floor(rng() * pool.length)]!;
    const pull: Pull = {
      id: nextId("pull"),
      created_at: iso(),
      rarity,
      reward: { id: reward.id, name: reward.name },
      pity_before: pityBefore,
      pity_after: d.pity,
      guaranteed,
    };
    state.pulls.unshift(pull);
    if (reward.effect.type === "credits_flat") {
      const v = toMc(Number(reward.effect.value));
      state.billing.balance.bonus += v;
      state.billing.balance.total += v;
    }
    if (reward.effect.type === "benefit_slot") state.billing.benefits.slots += 1;
    return pull;
  }

  const backend: Backend = {
    async magicLink({ email, next, browser }) {
      if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email)) {
        throw new ApiError(400, { type: "invalid_input", code: "invalid_input", message: "Enter a valid email address.", field: "email" });
      }
      const token = `mock-${nextId("ml")}`;
      state.magic.set(token, { email, browser });
      const base = process.env.FNCHAIN_WEB_ORIGIN?.replace(/\/$/, "") ?? "";
      return { sent: true, dev_link: `${base}/auth/callback?token=${token}&next=${encodeURIComponent(next ?? "/app")}` };
    },
    async verify({ token, browser }) {
      const link = state.magic.get(token);
      if (link && link.browser !== browser) {
        throw new ApiError(401, { type: "unauthorized", code: "identity.magic_link_other_browser", message: "Open the link in the browser where you asked for it." });
      }
      const email = link?.email;
      if (!email) throw new ApiError(400, { type: "invalid_input", code: "invalid_token", message: "This sign-in link has expired. Request a new one." });
      state.magic.delete(token);
      state.account.email = email;
      return { session_token: MOCK_SESSION, expires_at: iso(30 * DAY), account: clone(state.account), new_account: false };
    },
    async logout() {},
    // Mock sign-in methods: every provider is on, and a passkey is trusted by its id alone.
    async providers() {
      return { providers: { google: true, apple: true, x: true } };
    },
    async passkeyLoginOptions() {
      return { challenge: nextId("chal"), rp_id: "localhost", timeout_ms: 60_000, user_verification: "required" };
    },
    async passkeyLoginVerify({ id }) {
      const pk = state.passkeys.find((p) => p.id === id);
      if (!pk) throw new ApiError(400, { type: "invalid_input", code: "passkey_unknown", message: "This passkey is not registered. Sign in with email first." });
      pk.last_used_at = iso();
      return { session_token: MOCK_SESSION, expires_at: iso(30 * DAY), account: clone(state.account) };
    },
    async passkeyRegisterOptions(token) {
      authed(token);
      const a = state.account;
      return {
        challenge: nextId("chal"),
        rp_id: "localhost",
        rp_name: "Fnchain",
        timeout_ms: 60_000,
        user_verification: "required",
        user: { id: Buffer.from(a.id).toString("base64url"), name: a.email, display_name: a.name ?? a.email },
        exclude_credentials: state.passkeys.map((p) => p.id),
      };
    },
    async passkeyRegister(token, { id, name }) {
      authed(token);
      const passkey: Passkey = { id, name: name?.trim() || "Passkey", created_at: iso(), last_used_at: null };
      state.passkeys.push(passkey);
      return { passkey: clone(passkey) };
    },
    async listPasskeys(token) {
      authed(token);
      return { passkeys: clone(state.passkeys) };
    },
    async deletePasskey(token, id) {
      authed(token);
      const before = state.passkeys.length;
      state.passkeys = state.passkeys.filter((p) => p.id !== id);
      if (state.passkeys.length === before) throw new ApiError(404, { type: "not_found", code: "passkey_not_found", message: "No such passkey." });
      return { deleted: true };
    },
    async me(token) {
      authed(token);
      return { account: clone(state.account) };
    },
    async updateMe(token, { name }) {
      authed(token);
      const trimmed = name === null ? null : name.trim();
      if (trimmed !== null && trimmed.length > 80) {
        throw new ApiError(400, { type: "invalid_input", code: "invalid_input", message: "Name is too long.", field: "name" });
      }
      state.account.name = trimmed || null;
      return { account: clone(state.account) };
    },
    async oauthInfo(token, p) {
      authed(token);
      const info = knownClient(p.client_id);
      let host = "";
      try {
        host = new URL(p.redirect_uri).host;
      } catch {
        throw new ApiError(400, { type: "invalid_input", code: "invalid_redirect_uri", message: "The app sent an invalid redirect address.", field: "redirect_uri" });
      }
      const wanted = p.scope.split(/[\s,]+/).filter(Boolean);
      const scopes = OAUTH_SCOPES.filter((x) => wanted.length === 0 || wanted.includes(x.id));
      return { client_id: p.client_id, client_name: info?.name ?? p.client_id, verified: Boolean(info), redirect_host: host, scopes };
    },
    async oauthDecide(token, input) {
      authed(token);
      let url: URL;
      try {
        url = new URL(input.redirect_uri);
      } catch {
        throw new ApiError(400, { type: "invalid_input", code: "invalid_redirect_uri", message: "The app sent an invalid redirect address.", field: "redirect_uri" });
      }
      if (input.state) url.searchParams.set("state", input.state);
      if (input.decision === "deny") {
        url.searchParams.set("error", "access_denied");
        return { redirect_url: url.toString() };
      }
      const info = knownClient(input.client_id);
      const existing = state.connections.find((c) => c.client_id === input.client_id && !c.revoked_at);
      if (existing) {
        existing.daily_limit_usd_cents = input.daily_limit_usd_cents;
      } else {
        state.connections.unshift({
          id: nextId("con"),
          client_id: input.client_id,
          client_name: info?.name ?? input.client_id,
          scopes: input.scope.split(/[\s,]+/).filter(Boolean),
          daily_limit_usd_cents: input.daily_limit_usd_cents,
          spent_today_usd_cents: 0,
          created_at: iso(),
          last_used_at: null,
          revoked_at: null,
        });
      }
      url.searchParams.set("code", `mock_code_${nextId("c")}`);
      return { redirect_url: url.toString() };
    },
    async deviceInfo(token, code) {
      authed(token);
      const c = code.replace(/[\s-]/g, "").toUpperCase();
      if (c !== "BCDFGHJK") throw new ApiError(400, { type: "invalid_input", code: "identity.device_code_invalid", message: "That code is not valid.", field: "code" });
      return { user_code: "BCDF-GHJK", client_id: "fnchain-cli", client_name: "Fnchain CLI", verified: true, scopes: clone(OAUTH_SCOPES), requested_at: Date.now() };
    },
    async deviceDecide(token, input) {
      const info = await this.deviceInfo(token, input.code);
      return { user_code: info.user_code, status: input.decision === "allow" ? "allowed" : "denied" };
    },
    async listConnections(token) {
      authed(token);
      return { connections: clone([...state.connections].sort((a, b) => b.created_at.localeCompare(a.created_at))) };
    },
    async updateConnection(token, id, { daily_limit_usd_cents }) {
      authed(token);
      const c = state.connections.find((x) => x.id === id && !x.revoked_at);
      if (!c) throw new ApiError(404, { type: "not_found", code: "not_found", message: "App not found." });
      if (daily_limit_usd_cents !== null && (!Number.isInteger(daily_limit_usd_cents) || daily_limit_usd_cents < 0)) {
        throw new ApiError(400, { type: "invalid_input", code: "invalid_input", message: "Enter a whole amount.", field: "daily_limit_usd_cents" });
      }
      c.daily_limit_usd_cents = daily_limit_usd_cents;
      return { connection: clone(c) };
    },
    async revokeConnection(token, id) {
      authed(token);
      const c = state.connections.find((x) => x.id === id);
      if (!c) throw new ApiError(404, { type: "not_found", code: "not_found", message: "App not found." });
      c.revoked_at ??= iso();
      return { connection: clone(c) };
    },
    async listKeys(token) {
      authed(token);
      return { keys: clone([...state.keys].sort((a, b) => b.created_at.localeCompare(a.created_at))) };
    },
    async createKey(token, { name, mode }) {
      authed(token);
      if (!name.trim()) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", message: "Name is required.", field: "name" });
      const secret = randomSecret(mode);
      const key: ApiKey = { id: nextId("key"), name: name.trim(), prefix: secret.slice(0, 13), mode, created_at: iso(), last_used_at: null, revoked_at: null };
      state.keys.unshift(key);
      return { key: clone(key), secret };
    },
    async rollKey(token, id) {
      authed(token);
      const key = state.keys.find((k) => k.id === id);
      if (!key || key.revoked_at) throw new ApiError(404, { type: "not_found", code: "not_found", message: "Key not found." });
      const secret = randomSecret(key.mode);
      key.prefix = secret.slice(0, 13);
      key.last_used_at = null;
      return { key: clone(key), secret };
    },
    async revokeKey(token, id) {
      authed(token);
      const key = state.keys.find((k) => k.id === id);
      if (!key) throw new ApiError(404, { type: "not_found", code: "not_found", message: "Key not found." });
      key.revoked_at ??= iso();
      return { key: clone(key) };
    },

    async payLink(t) {
      const link = state.payLinks.get(t);
      if (!link || Date.parse(link.expires_at) < clock().getTime()) {
        throw new ApiError(404, { type: "not_found", code: "not_found", message: "This payment link has expired." });
      }
      const { account_email: _omit, ...pub } = link;
      void _omit;
      return clone(pub);
    },
    async payCheckout(t) {
      const link = state.payLinks.get(t);
      if (!link) throw new ApiError(404, { type: "not_found", code: "not_found", message: "This payment link has expired." });
      const order: Order = {
        id: nextId("ord"),
        kind: link.kind === "topup" ? "topup" : "subscription",
        status: "pending",
        plan_id: link.plan_id,
        billing: link.kind === "upgrade" ? "month" : null,
        credits: link.credits,
        total_usd_cents: link.amount_usd_cents,
        created_at: iso(),
      };
      state.orders.unshift(order);
      return { checkout_url: `/mock/checkout/${order.id}?return=${encodeURIComponent(`/pay/${t}?paid=1`)}` };
    },

    async billing(token) {
      authed(token);
      return clone(state.billing);
    },
    async quote(token, { plan_id, billing }) {
      authed(token);
      return quoteFor(plan_id, billing);
    },
    async checkout(token, { plan_id, billing }) {
      authed(token);
      const quote = quoteFor(plan_id, billing);
      const order: Order = {
        id: nextId("ord"),
        kind: "subscription",
        status: "pending",
        plan_id,
        billing,
        credits: quote.credits_month,
        total_usd_cents: quote.total_usd_cents,
        created_at: iso(),
      };
      state.orders.unshift(order);
      return { checkout_url: `/mock/checkout/${order.id}?return=${encodeURIComponent(`/app/billing?order=${order.id}`)}`, order_id: order.id, quote };
    },
    async topup(token, { credits }) {
      authed(token);
      const [min, max, step] = [toMc(topupConfig.min_credits), toMc(topupConfig.max_credits), toMc(topupConfig.step_credits)];
      if (!Number.isInteger(credits) || credits < min || credits > max || credits % step !== 0) {
        throw new ApiError(400, {
          type: "invalid_input",
          code: "billing.topup_out_of_range",
          message: `Top up between ${formatCredits(min)} and ${formatCredits(max)} credits, in steps of ${formatCredits(step)}.`,
          field: "credits",
        });
      }
      const amount = Math.ceil((credits * TOPUP_CENTS_PER_MILLION_MC) / 1_000_000);
      const order: Order = { id: nextId("ord"), kind: "topup", status: "pending", plan_id: null, billing: null, credits, total_usd_cents: amount, created_at: iso() };
      state.orders.unshift(order);
      return { checkout_url: `/mock/checkout/${order.id}?return=${encodeURIComponent(`/app/billing?order=${order.id}`)}`, order_id: order.id, amount_usd_cents: amount };
    },
    async cancel(token) {
      authed(token);
      if (state.billing.subscription) state.billing.subscription.cancel_at_period_end = true;
      return clone(state.billing);
    },
    async planChangeQuote(token, input) {
      authed(token);
      return planChange.quote(input);
    },
    async changePlan(token, input) {
      authed(token);
      return clone(planChange.change(input));
    },
    async cancelScheduledChange(token) {
      authed(token);
      return clone(planChange.cancelScheduled());
    },
    async orders(token) {
      authed(token);
      return { orders: clone(state.orders) };
    },
    async setBenefits(token, { selected }) {
      authed(token);
      const b = state.billing.benefits;
      if (selected.length > b.slots) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", message: `Pick at most ${b.slots}.`, field: "selected" });
      const plan = state.billing.subscription?.plan_id ?? "lite";
      const order = ["lite", "pro", "max"];
      for (const id of selected) {
        const cfg = benefitConfig.find((x) => x.id === id);
        if (!cfg) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", message: "Unknown perk.", field: "selected" });
        if (order.indexOf(plan) < order.indexOf(cfg.min_plan)) {
          throw new ApiError(403, { type: "forbidden", code: "forbidden_tier", message: `That perk needs the ${cfg.min_plan.toUpperCase()} plan.` });
        }
      }
      b.selected = [...selected];
      return clone(state.billing);
    },
    async pull(token, { count }) {
      authed(token);
      const d = state.billing.draws;
      if (!Number.isInteger(count) || count < 1) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", message: "Choose at least 1 draw.", field: "count" });
      if (d.pulls_available < count) throw new ApiError(402, { type: "payment_required", code: "no_pulls_left", message: "No draws left this month." });
      const pulls: Pull[] = [];
      for (let i = 0; i < count; i++) pulls.push(pullOnce());
      return { pulls: clone(pulls), draws: clone(d) as DrawState };
    },
    async drawHistory(token) {
      authed(token);
      return { pulls: clone(state.pulls.slice(0, 100)) };
    },

    async usage(token, { days, mode }): Promise<Usage> {
      authed(token);
      const series = usageDays(days, mode);
      const totals = series.reduce((a, d) => ({ calls: a.calls + d.calls, failed: a.failed + d.failed, credits: a.credits + d.credits }), { calls: 0, failed: 0, credits: 0 });
      const apiIds = ["solana.tx.optimize", "evm.tx.decode", "solana.amm.quote", "evm.sig.verify", "multi.tx.build", "solana.fee.priority"].filter((id) => catalog.some((a) => a.id === id));
      const weights = [0.28, 0.24, 0.2, 0.14, 0.09, 0.05];
      const by_api = apiIds.map((api_id, i) => ({ api_id, calls: Math.round(totals.calls * weights[i]!), credits: Math.round(totals.credits * weights[i]!) }));
      const keys = state.keys.filter((k) => k.mode === mode && !k.revoked_at);
      const kw = [0.7, 0.3];
      const by_key = keys.map((k, i) => ({ key_id: k.id, calls: Math.round(totals.calls * (kw[i] ?? 0.1)), credits: Math.round(totals.credits * (kw[i] ?? 0.1)) }));
      return { days: series, by_api, by_key, totals };
    },
    ...createFeedbackMock(clock, authed),
    ...createApprovalsMock(clock, authed),
    ...createJackpotMock(clock, authed, (mc) => {
      state.billing.balance.bonus += mc;
      state.billing.balance.total += mc;
    }, rng),
    ...createLogsMock(clock, authed, () => state.keys),
    async usageCalls(token, { limit, mode }): Promise<{ calls: UsageCall[] }> {
      authed(token);
      const keys = mode === "test" ? state.keys.filter((k) => k.mode === "test") : liveKeys();
      const apis = ["solana.tx.optimize", "solana.amm.quote", "evm.tx.decode", "evm.sig.verify", "multi.tx.build", "solana.fee.priority"].filter((id) => catalog.some((a) => a.id === id));
      const r = seeded(7);
      const calls: UsageCall[] = [];
      let t = t0 - 90_000;
      for (let i = 0; i < limit; i++) {
        const api = apis[Math.floor(r() * apis.length)]!;
        const entry = catalog.find((a) => a.id === api);
        const failed = r() < 0.04;
        calls.push({
          ts: new Date(t).toISOString(),
          request_id: `req_${Math.floor(r() * 2 ** 32).toString(36).padStart(7, "0")}`,
          api_id: api,
          key_id: keys[Math.floor(r() * keys.length)]?.id ?? "key_unknown",
          status: failed ? 422 : 200,
          credits: failed ? 0 : toMc(entry?.credits_per_call ?? "0.001"),
          latency_ms: 8 + Math.floor(r() * 90),
        });
        t -= Math.floor(20_000 + r() * 400_000);
      }
      return { calls };
    },
  };

  return {
    backend,
    /** Marks an order paid, as the payment webhook would. */
    completeOrder(id: string): Order | null {
      const order = state.orders.find((o) => o.id === id);
      if (!order) return null;
      applyOrder(order);
      return clone(order);
    },
    order(id: string): Order | null {
      const o = state.orders.find((x) => x.id === id);
      return o ? clone(o) : null;
    },
  };
}

export type Mock = ReturnType<typeof createMock>;

const g = globalThis as unknown as { __fnchainMock?: Mock; __fnchainMockShape?: string };
/** The method names of this version of the mock. Hot reload keeps the old instance, which then lacks new methods. */
const SHAPE = Object.keys(createMock().backend).join(",");
/** Process-wide mock, kept across hot reloads in dev and rebuilt when the mock gained or lost a method. */
export function getMock(): Mock {
  if (!g.__fnchainMock || g.__fnchainMockShape !== SHAPE) {
    g.__fnchainMock = createMock({ now: envNow });
    g.__fnchainMockShape = SHAPE;
  }
  return g.__fnchainMock;
}

/** Mock only: FNCHAIN_MOCK_DELAY_MS makes every call wait, so loading skeletons can be seen and captured. Never set in production. */
export function withMockDelay(api: Backend): Backend {
  const ms = Number(process.env.FNCHAIN_MOCK_DELAY_MS);
  if (!Number.isFinite(ms) || ms <= 0) return api;
  return new Proxy(api, {
    get(target, key) {
      const v = Reflect.get(target, key) as unknown;
      if (typeof v !== "function") return v;
      return async (...args: unknown[]) => {
        await new Promise((r) => setTimeout(r, ms));
        return (v as (...a: unknown[]) => unknown).apply(target, args);
      };
    },
  });
}
