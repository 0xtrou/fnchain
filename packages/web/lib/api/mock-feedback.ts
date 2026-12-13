// FNCHAIN_MOCK=1: feedback tickets (ADR-032). The same rules as the feedback Worker: a reply from the
// account opens the ticket, the list is newest conversation first, counts leave their own facet out.
import { ApiError } from "./errors";
import type { Backend, Ticket, TicketAuthor, TicketKind, TicketList, TicketMessage, TicketStatus, TicketThread } from "./types";

const MIN = 60_000;
const MAX_TEXT = 4_000;
const KINDS: TicketKind[] = ["bug", "wrong_result", "docs", "error_message", "feature", "idea", "other"];
const STATUSES: TicketStatus[] = ["open", "answered", "closed"];

type Row = Ticket & { messages: TicketMessage[] };
type Seed = {
  id: string;
  api: string | null;
  kind: TicketKind;
  status: TicketStatus;
  http: number;
  agent: string | null;
  /** Messages as [author, minutes ago, body, expected?]. The first is the agent's report. */
  thread: [TicketAuthor, number, string, string?][];
  unread?: boolean;
};

const SEEDS: Seed[] = [
  {
    id: "fbk_5c1Qe8", api: "evm.tx.decode", kind: "wrong_result", status: "answered", http: 200, agent: "claude-code/2.1", unread: true,
    thread: [
      ["agent", 3 * 60, "The decoded `chainId` for this transaction is 1, but the raw transaction was signed for Optimism (chain id 10).", "chainId 10"],
      ["team", 95, "Thanks for the report. We reproduced it: legacy transactions without EIP-155 data fall back to chain 1. We are changing the response to return `chain_id: null` for those and a `chain_id_source` field."],
    ],
  },
  {
    id: "fbk_9Lw3Hd", api: "evm.sig.verify", kind: "bug", status: "open", http: 422, agent: "cursor/0.50",
    thread: [
      ["agent", 26 * 60, "EIP-1271 verification returns `invalid_input` when the signature is longer than 65 bytes, even for a valid contract wallet signature."],
      ["account", 20 * 60, "Same result on a second wallet. The request id is in the report."],
    ],
  },
  {
    id: "fbk_2Vn7Xa", api: "evm.fee.l2", kind: "docs", status: "open", http: 200, agent: "claude-code/2.1",
    thread: [["agent", 2 * 24 * 60, "The docs say `l1_fee` is in wei, but the example shows a value in gwei. Which is right?"]],
  },
  {
    id: "fbk_7Rk0Pu", api: "evm.tx.batch", kind: "feature", status: "closed", http: 200, agent: "codex/0.4",
    thread: [
      ["agent", 6 * 24 * 60, "Allow a `gas_limit` per call in a batch, not only one for the whole batch."],
      ["team", 5 * 24 * 60, "Added in 1.1.0: each call takes an optional `gas_limit`. Your next response carries it."],
      ["account", 5 * 24 * 60 - 40, "Confirmed, works. Thank you."],
    ],
  },
  {
    id: "fbk_4Ds6Jm", api: "evm.calldata.encode", kind: "error_message", status: "answered", http: 400, agent: "claude-code/2.1",
    thread: [
      ["agent", 9 * 24 * 60, "The error says `abi mismatch` without saying which argument. Add the argument index to the message."],
      ["team", 8 * 24 * 60, "Good catch. The error now carries `field: \"args[2]\"` and names the expected type."],
    ],
  },
  {
    id: "fbk_8Bt1Ye", api: null, kind: "idea", status: "open", http: 404, agent: null,
    thread: [["agent", 12 * 24 * 60, "A route like `/v1/evm/token/balance` would save a second call after decoding a transfer."]],
  },
  {
    id: "fbk_3Gz5Wc", api: "evm.proof.verify", kind: "other", status: "closed", http: 200, agent: "claude-code/2.0",
    thread: [
      ["agent", 20 * 24 * 60, "Works well. Verifying a Merkle proof took 12 ms."],
      ["team", 19 * 24 * 60, "Thanks, good to hear."],
    ],
  },
];

const text = (field: string, raw: string): string => {
  const t = raw.trim();
  if (!t) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", field, message: `\`${field}\` is required.` });
  if (t.length > MAX_TEXT) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", field, message: `\`${field}\` is at most ${MAX_TEXT} characters.` });
  // The Worker rejects key-like text. The mock rejects the two shapes people paste most.
  if (/fnchain_(live|test)_[A-Za-z0-9]{16,}|(?:seed|mnemonic|private key)\s*[:=]/i.test(t))
    throw new ApiError(400, { type: "invalid_input", code: "feedback.secret_detected", field, message: `\`${field}\` looks like it holds a secret. Nothing was saved.` });
  return t;
};

export function createFeedbackMock(now: () => Date, authed: (token: string) => void): Pick<Backend, "feedbackTickets" | "feedbackTicket" | "feedbackReply" | "feedbackSetStatus" | "feedbackRead"> {
  const t0 = now().getTime();
  const iso = (ms: number) => new Date(ms).toISOString();
  const preview = (b: string) => b.split(/\s+/).filter(Boolean).join(" ").slice(0, 140);

  const rows: Row[] = SEEDS.map((s) => {
    const messages: TicketMessage[] = s.thread.map(([author, ago, body, expected], i) => ({
      id: i === 0 ? s.id : `msg_${s.id.slice(4)}${i}`,
      author,
      body,
      expected: expected ?? null,
      created_at: iso(t0 - ago * MIN),
    }));
    const last = messages[messages.length - 1]!;
    return {
      id: s.id,
      request_id: `req_${s.id.slice(4).toLowerCase()}9aF`,
      api_id: s.api,
      api_version: 1,
      http_status: s.http,
      kind: s.kind,
      status: s.status,
      agent: s.agent,
      created_at: messages[0]!.created_at,
      last_message_at: last.created_at,
      last_author: last.author,
      preview: preview(last.body),
      unread: s.unread ?? false,
      messages,
    };
  });

  const view = (r: Row): Ticket => ({
    id: r.id, request_id: r.request_id, api_id: r.api_id, api_version: r.api_version, http_status: r.http_status, kind: r.kind,
    status: r.status, agent: r.agent, created_at: r.created_at, last_message_at: r.last_message_at, last_author: r.last_author,
    preview: r.preview, unread: r.unread,
  });
  const thread = (r: Row): TicketThread => structuredClone({ ticket: view(r), messages: r.messages });
  const find = (id: string): Row => {
    const r = rows.find((x) => x.id === id);
    if (!r) throw new ApiError(404, { type: "not_found", code: "feedback.ticket_not_found", message: "Feedback ticket not found" });
    return r;
  };

  let seq = 0;
  return {
    async feedbackTickets(token, q): Promise<TicketList> {
      authed(token);
      if (q.status && !STATUSES.includes(q.status)) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", field: "status", message: "`status` is one of: open, answered, closed." });
      if (q.kind && !KINDS.includes(q.kind)) throw new ApiError(400, { type: "invalid_input", code: "invalid_input", field: "kind", message: "`kind` is not valid." });
      const needle = q.q?.trim().toLowerCase();
      const match = (r: Row, skip: "status" | "kind" | null) =>
        (skip === "status" || !q.status || r.status === q.status) &&
        (skip === "kind" || !q.kind || r.kind === q.kind) &&
        (!q.api || r.api_id === q.api) &&
        (!needle || [r.messages.map((m) => m.body).join(" "), r.api_id ?? "", r.request_id].some((s) => s.toLowerCase().includes(needle)));
      const count = <K extends string>(key: (r: Row) => K, skip: "status" | "kind") => {
        const out: Partial<Record<K, number>> = {};
        for (const r of rows) if (match(r, skip)) out[key(r)] = (out[key(r)] ?? 0) + 1;
        return out;
      };
      const sorted = rows.filter((r) => match(r, null)).sort((a, b) => b.last_message_at.localeCompare(a.last_message_at));
      const start = q.cursor ? Number(q.cursor) || 0 : 0;
      const limit = Math.min(Math.max(q.limit ?? 50, 1), 200);
      const page = sorted.slice(start, start + limit);
      return structuredClone({
        tickets: page.map(view),
        next_cursor: start + limit < sorted.length ? String(start + limit) : null,
        counts: { status: count((r) => r.status, "status"), kind: count((r) => r.kind, "kind") },
      });
    },
    async feedbackTicket(token, id) {
      authed(token);
      return thread(find(id));
    },
    async feedbackReply(token, id, { body }) {
      authed(token);
      const r = find(id);
      const clean = text("body", body);
      if (r.messages.length > 200) throw new ApiError(409, { type: "conflict", code: "feedback.ticket_full", message: "Ticket has too many messages" });
      const at = Math.max(now().getTime(), t0 + 1 + seq++);
      r.messages.push({ id: `msg_${(at + seq).toString(36)}`, author: "account", body: clean, expected: null, created_at: iso(at) });
      Object.assign(r, { status: "open" as const, last_author: "account" as const, last_message_at: iso(at), preview: preview(clean) });
      return thread(r);
    },
    async feedbackSetStatus(token, id, { status }) {
      authed(token);
      if (status !== "open" && status !== "closed") throw new ApiError(400, { type: "invalid_input", code: "invalid_input", field: "status", message: "`status` is `open` or `closed`." });
      const r = find(id);
      r.status = status;
      return thread(r);
    },
    async feedbackRead(token, id) {
      authed(token);
      const r = find(id);
      r.unread = false;
      return { ok: true };
    },
  };
}
