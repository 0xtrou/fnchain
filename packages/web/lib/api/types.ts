// Types copied from governance/product/design/console-api.md. Keep in sync with the contract.
// One difference (ADR-029): the wire carries credit amounts as credit strings ("2999.995"); the
// app holds them as integer millicredits (`Mc`). lib/api/http.ts converts both ways; the mock
// works in millicredits directly.

/** Integer millicredits: 1 credit = 1000 mc. Format with lib/credits.ts. */
export type Mc = number;

export type Account = { id: string; email: string; name: string | null; created_at: string };
export type ApiKey = {
  id: string;
  name: string;
  prefix: string;
  mode: "live" | "test";
  created_at: string;
  last_used_at: string | null;
  revoked_at: string | null;
};

export type PlanId = "lite" | "pro" | "max";
export type BillingPeriod = "month" | "year";

export type Plan = {
  id: PlanId;
  name: string;
  credits_month: Mc;
  rate_limit_rps: number;
  benefit_slots: number;
  gacha_pulls_month: number;
  gacha_monthly_guarantee: string | null;
  tiers_allowed: string[];
  priority_queue: boolean;
  sla: number | null;
  price: { month_usd_cents: number; year_usd_cents: number; year_per_month_usd_cents: number };
};

export type Quote = {
  plan_id: string;
  billing: BillingPeriod;
  list_usd_cents: number;
  discount_usd_cents: number;
  total_usd_cents: number;
  promotion_id: string | null;
  promotion_months: number | null;
  credits_month: Mc;
};

/** `GET /v1/billing/plan-change/quote` (ADR-049): an upgrade applies now and charges the prorated difference; a downgrade starts at renewal. */
export type PlanChangeQuote = {
  direction: "upgrade" | "downgrade";
  plan_id: PlanId;
  billing: BillingPeriod;
  from: { plan_id: PlanId; billing: BillingPeriod };
  /** The plan was set to end; the change keeps it running. */
  resumes_plan: boolean;
  applies_at: string;
  charge_usd_cents: number;
  /** Extra plan credits for the rest of this period. */
  extra_credits: Mc;
  /** Monthly to yearly starts a new period now. */
  new_period: boolean;
  period_end: string;
};

export type ScheduledChange = { plan_id: PlanId; billing: BillingPeriod; from: string };

export type Balance = {
  monthly: Mc;
  bonus: Mc;
  prepaid: Mc;
  total: Mc;
  period_end: string | null;
};

export type DrawState = { pulls_available: number; pity: number; legendary_hard_pity: number; guarantee: string | null };

export type BillingState = {
  subscription: {
    plan_id: PlanId;
    billing: BillingPeriod;
    status: "active" | "past_due" | "canceled";
    period_start: string;
    period_end: string;
    cancel_at_period_end: boolean;
  } | null;
  /** A downgrade waiting for the next renewal. */
  scheduled_change: ScheduledChange | null;
  balance: Balance;
  test_balance: Balance;
  benefits: { slots: number; selected: string[]; trials: { benefit: string; until: string }[]; can_change: boolean };
  draws: DrawState;
  free_calls: { scope: string; remaining: number; until: string | null }[];
  /** What the live benefits give beyond credits; null while the account service is updating. */
  perks: Perks | null;
};

export type Perks = {
  log_retention_days: number;
  logs_export: boolean;
  x402_plan_price: boolean;
  sla_percent: number | null;
  /** Benefit ids that are a service from the team, such as `dedicated_engineer`. */
  services: string[];
};

export type Pull = {
  id: string;
  created_at: string;
  rarity: string;
  reward: { id: string; name: string };
  pity_before: number;
  pity_after: number;
  guaranteed: boolean;
};

/** The free jackpot (DEC-070). Amounts are millicredits here, credit strings on the wire. */
export type JackpotChannel = "web" | "cli";
export type JackpotPot = { id: string; name: string; channel: JackpotChannel; total: Mc; remaining: Mc; empty: boolean };
export type JackpotPrize = { credits: Mc; weight: number; rarity: string };
export type JackpotWin = { winner: string; credits: Mc; pot: string; created_at: string };
export type JackpotMyWin = { id: string; pot: string; prize: Mc; credits: Mc; created_at: string; expires_at: string };
export type JackpotLimits = { spins_left_today: number; next_spin_at: string | null };
/** `free_grants` is false for a disposable address or a second account of one mailbox (DEC-072). */
export type JackpotYou = JackpotLimits & {
  channel: JackpotChannel;
  pot: string | null;
  email_verified: boolean;
  free_grants?: boolean;
  free_grants_block?: "disposable_email" | "same_mailbox" | "unknown" | null;
  wins: JackpotMyWin[];
};
export type JackpotStatus = {
  id: string;
  name: string;
  open: boolean;
  starts_at: string;
  ends_at: string | null;
  daily_spins: number;
  cooldown_minutes: number;
  credit_expiry_hours: number;
  total: { total: Mc; remaining: Mc };
  pots: JackpotPot[];
  prizes: JackpotPrize[];
  recent: JackpotWin[];
  you: JackpotYou | null;
};
export type JackpotSpin = {
  spin: { id: string; pot: string; channel: JackpotChannel; prize: Mc; credits: Mc; rarity: string | null; created_at: string; expires_at: string; pot_remaining: Mc };
  you: JackpotLimits;
  replayed: boolean;
};

export type Order = {
  id: string;
  kind: "subscription" | "topup";
  status: "pending" | "paid" | "failed";
  plan_id: string | null;
  billing: string | null;
  credits: Mc | null;
  total_usd_cents: number;
  created_at: string;
};

export type PayLink = {
  token: string;
  kind: "upgrade" | "topup";
  plan_id: string | null;
  credits: Mc | null;
  amount_usd_cents: number;
  account_email_hint: string;
  expires_at: string;
};

export type UsageDay = { date: string; calls: number; failed: number; credits: Mc };
export type Usage = {
  days: UsageDay[];
  by_api: { api_id: string; calls: number; credits: Mc }[];
  by_key: { key_id: string; calls: number; credits: Mc }[];
  totals: { calls: number; failed: number; credits: Mc };
};

export type UsageCall = {
  ts: string;
  request_id: string;
  api_id: string;
  key_id: string;
  status: number;
  credits: Mc;
  latency_ms: number;
};

export type TicketKind = "bug" | "wrong_result" | "docs" | "error_message" | "feature" | "idea" | "other";
export type TicketStatus = "open" | "answered" | "closed";
export type TicketAuthor = "agent" | "account" | "team";
/** A feedback ticket (ADR-032): the agent's report plus the conversation after it. */
export type Ticket = {
  id: string;
  request_id: string;
  api_id: string | null;
  api_version: number;
  http_status: number;
  kind: TicketKind;
  status: TicketStatus;
  agent: string | null;
  created_at: string;
  last_message_at: string;
  last_author: TicketAuthor;
  preview: string;
  /** The team replied and the account has not opened the ticket since. */
  unread: boolean;
};
export type TicketMessage = { id: string; author: TicketAuthor; body: string; expected: string | null; created_at: string };
export type TicketQuery = { status?: TicketStatus; kind?: TicketKind; api?: string; q?: string; cursor?: string; limit?: number };
export type TicketList = {
  tickets: Ticket[];
  next_cursor: string | null;
  counts: { status: Partial<Record<TicketStatus, number>>; kind: Partial<Record<TicketKind, number>> };
};
export type TicketThread = { ticket: Ticket; messages: TicketMessage[] };

export type Connection = {
  id: string;
  client_id: string;
  client_name: string;
  scopes: string[];
  daily_limit_usd_cents: number | null;
  spent_today_usd_cents: number;
  created_at: string;
  last_used_at: string | null;
  revoked_at: string | null;
};

/** A sensitive change the Fnchain CLI asked for; the person approves it here (ADR-036). */
export type ApprovalStatus = "pending" | "approved" | "denied" | "used" | "cancelled" | "expired";
export type Approval = {
  id: string;
  action: string;
  summary: string;
  payload: Record<string, unknown>;
  status: ApprovalStatus;
  connection: { id: string; name: string | null };
  created_at: string;
  expires_at: string;
  decided_at: string | null;
  used_at: string | null;
  url: string;
};

export type OAuthParams = {
  client_id: string;
  redirect_uri: string;
  scope: string;
  state?: string;
  code_challenge?: string;
  code_challenge_method?: string;
  response_type?: string;
  resource?: string;
};

export type OAuthClientInfo = {
  client_id: string;
  client_name: string;
  verified: boolean;
  /** `dcr` (registered itself) or `cimd` (identified by its metadata URL). */
  client_kind?: string;
  /** Shown above the buttons when set: the app is not vouched for. */
  warning?: string | null;
  redirect_host: string;
  scopes: { id: string; label: string; description: string }[];
};

/** A device sign-in waiting for the person (RFC 8628, ADR-038): the CLI shows the same code. */
export type DeviceInfo = {
  user_code: string;
  client_id: string;
  client_name: string;
  verified: boolean;
  scopes: { id: string; label: string; description: string }[];
  /** Milliseconds since the epoch. */
  requested_at: number;
};

export type KeyMode = "live" | "test";

// Audit log (ADR-031): the account's requests with their request and response.
export type LogChannel = "http" | "mcp" | "x402";
export type LogSort = "ts" | "latency_ms" | "credits" | "status" | "api_id" | "request_id" | "method" | "path" | "key" | "channel" | "mode";
export type LogRow = {
  request_id: string;
  ts: string;
  mode: KeyMode;
  method: string;
  path: string;
  api_id: string;
  api_version: number;
  key_id: string;
  status: number;
  error_code: string | null;
  credits: Mc;
  latency_ms: number;
  channel: LogChannel;
  has_exchange: boolean;
};
export type LogFacet = { value: string; count: number }[];
export type LogFacets = { api: LogFacet; status: LogFacet; key: LogFacet; channel: LogFacet; mode: LogFacet };
export type LogList = { rows: LogRow[]; next_cursor: string | null; total: number; facets: LogFacets; retention_days: number };
/** Filters as the read Worker takes them. Lists are sent comma-separated; `from` and `to` are Unix ms. */
export type LogQuery = {
  q?: string;
  api?: string[];
  status?: string[];
  key?: string[];
  channel?: string[];
  mode?: string[];
  from?: number;
  to?: number;
  sort?: LogSort;
  dir?: "asc" | "desc";
  cursor?: string;
  limit?: number;
};
export type LogBody = { text: string; bytes: number; truncated?: boolean; redacted?: boolean };
export type LogMessage = { method?: string; path?: string; status?: number; headers: Record<string, string>; body: LogBody };
export type LogDetail = {
  log: LogRow & { tier?: string; colo?: string; pricing_version?: string };
  request: LogMessage | null;
  response: LogMessage | null;
};

export type SocialProvider = "google" | "apple" | "x";
export type Passkey = { id: string; name: string; created_at: string; last_used_at: string | null };
/** WebAuthn options from the auth Worker; byte fields are base64url. */
export type PasskeyLoginOptions = { challenge: string; rp_id: string; timeout_ms: number; user_verification: string };
export type PasskeyRegisterOptions = PasskeyLoginOptions & {
  rp_name: string;
  user: { id: string; name: string; display_name: string };
  exclude_credentials: string[];
};
export type PasskeyAssertion = {
  id: string;
  raw_id: string;
  type: "public-key";
  response: { client_data_json: string; authenticator_data: string; signature: string; user_handle: string | null };
};
export type PasskeyAttestation = {
  name?: string;
  id: string;
  raw_id: string;
  type: "public-key";
  response: { client_data_json: string; attestation_object: string; transports?: string[] };
};
type Session = { session_token: string; expires_at: string; account: Account };

/** Everything the web app calls. The real client and the mock both implement this. */
export interface Backend {
  // auth Worker
  magicLink(input: { email: string; next?: string; browser: string; turnstile?: string }): Promise<{ sent: boolean; dev_link?: string }>;
  verify(input: { token: string; browser?: string }): Promise<{ session_token: string; expires_at: string; account: Account; new_account: boolean }>;
  logout(token: string): Promise<void>;
  providers(): Promise<{ providers: Record<SocialProvider, boolean> }>;
  passkeyLoginOptions(): Promise<PasskeyLoginOptions>;
  passkeyLoginVerify(input: PasskeyAssertion): Promise<Session>;
  passkeyRegisterOptions(token: string): Promise<PasskeyRegisterOptions>;
  passkeyRegister(token: string, input: PasskeyAttestation): Promise<{ passkey: Passkey }>;
  listPasskeys(token: string): Promise<{ passkeys: Passkey[] }>;
  deletePasskey(token: string, id: string): Promise<{ deleted: boolean }>;
  me(token: string): Promise<{ account: Account }>;
  updateMe(token: string, input: { name: string | null }): Promise<{ account: Account }>;
  listKeys(token: string): Promise<{ keys: ApiKey[] }>;
  createKey(token: string, input: { name: string; mode: KeyMode }): Promise<{ key: ApiKey; secret: string }>;
  rollKey(token: string, id: string): Promise<{ key: ApiKey; secret: string }>;
  revokeKey(token: string, id: string): Promise<{ key: ApiKey }>;
  // auth Worker: OAuth for MCP apps and connected apps
  oauthInfo(token: string, params: OAuthParams): Promise<OAuthClientInfo>;
  oauthDecide(token: string, input: OAuthParams & { decision: "allow" | "deny"; daily_limit_usd_cents: number | null }): Promise<{ redirect_url: string }>;
  deviceInfo(token: string, code: string): Promise<DeviceInfo>;
  deviceDecide(token: string, input: { code: string; decision: "allow" | "deny"; daily_limit_usd_cents: number | null }): Promise<{ user_code: string; status: "allowed" | "denied" }>;
  listConnections(token: string): Promise<{ connections: Connection[] }>;
  updateConnection(token: string, id: string, input: { daily_limit_usd_cents: number | null }): Promise<{ connection: Connection }>;
  revokeConnection(token: string, id: string): Promise<{ connection: Connection }>;
  // auth Worker: approvals for the Fnchain CLI
  listApprovals(token: string): Promise<{ approvals: Approval[] }>;
  getApproval(token: string, id: string): Promise<{ approval: Approval }>;
  decideApproval(token: string, id: string, decision: "approve" | "deny"): Promise<{ approval: Approval }>;
  // billing Worker, public
  payLink(pathToken: string): Promise<PayLink>;
  payCheckout(pathToken: string): Promise<{ checkout_url: string }>;
  // billing Worker, signed in
  billing(token: string): Promise<BillingState>;
  quote(token: string, input: { plan_id: string; billing: BillingPeriod }): Promise<Quote>;
  checkout(token: string, input: { plan_id: string; billing: BillingPeriod }): Promise<{ checkout_url: string; order_id: string; quote: Quote }>;
  topup(token: string, input: { credits: Mc }): Promise<{ checkout_url: string; order_id: string; amount_usd_cents: number }>;
  cancel(token: string): Promise<BillingState>;
  planChangeQuote(token: string, input: { plan_id: string; billing: BillingPeriod }): Promise<PlanChangeQuote>;
  changePlan(token: string, input: { plan_id: string; billing: BillingPeriod }): Promise<BillingState>;
  cancelScheduledChange(token: string): Promise<BillingState>;
  orders(token: string): Promise<{ orders: Order[] }>;
  setBenefits(token: string, input: { selected: string[] }): Promise<BillingState>;
  pull(token: string, input: { count: number }): Promise<{ pulls: Pull[]; draws: DrawState }>;
  drawHistory(token: string): Promise<{ pulls: Pull[] }>;
  // billing Worker: the free jackpot; public, with the caller's limits when a token is given
  jackpot(token: string | null): Promise<JackpotStatus>;
  /** `client`: the visitor's signed address (lib/api/client-ip.ts). */
  jackpotSpin(token: string, client?: Record<string, string>): Promise<JackpotSpin>;
  // read Worker
  usage(token: string, input: { days: number; mode: KeyMode }): Promise<Usage>;
  usageCalls(token: string, input: { limit: number; mode: KeyMode }): Promise<{ calls: UsageCall[] }>;
  logs(token: string, query: LogQuery): Promise<LogList>;
  logDetail(token: string, id: string): Promise<LogDetail>;
  /** The whole year of logs as NDJSON (perk `logs_export`); the body streams, so it is passed on as it is. */
  logsExport(token: string): Promise<Response>;
  // gateway (feedback Worker behind it), signed in
  feedbackTickets(token: string, query: TicketQuery): Promise<TicketList>;
  feedbackTicket(token: string, id: string): Promise<TicketThread>;
  feedbackReply(token: string, id: string, input: { body: string }): Promise<TicketThread>;
  feedbackSetStatus(token: string, id: string, input: { status: "open" | "closed" }): Promise<TicketThread>;
  feedbackRead(token: string, id: string): Promise<{ ok: boolean }>;
}
