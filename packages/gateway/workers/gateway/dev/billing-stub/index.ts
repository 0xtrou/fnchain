// Dev only. A small AccountDO that follows internal-contracts §3 closely enough
// to exercise the gateway: reserve, commit, release, grant, state. Plain
// balance, no benefits, no rate limit. The real one is in packages/billing.
import { DurableObject } from "cloudflare:workers";

interface Env {
  ACCOUNTS: DurableObjectNamespace;
}

interface Reservation {
  credits: number;
  api_id: string;
}

const START_BALANCE = 100;

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

function failure(status: number, type: string, code: string, message: string, extra: object = {}): Response {
  return json(status, { error: { type, code, message, retryable: false, ...extra } });
}

export class AccountDO extends DurableObject {
  async balance(): Promise<number> {
    return (await this.ctx.storage.get<number>("balance")) ?? START_BALANCE;
  }

  async fetch(req: Request): Promise<Response> {
    const path = new URL(req.url).pathname;
    const body = req.method === "POST" ? ((await req.json().catch(() => ({}))) as Record<string, unknown>) : {};
    const storage = this.ctx.storage;
    switch (path) {
      case "/reserve": {
        const credits = Number(body.list_credits ?? 0);
        const balance = await this.balance();
        if (balance < credits) {
          // Amounts here are millicredits; the client sees credit strings, as from the real AccountDO.
          const cr = (mc: number) => {
            const frac = String(Math.abs(mc) % 1000).padStart(3, "0").replace(/0+$/, "");
            return `${mc < 0 ? "-" : ""}${Math.floor(Math.abs(mc) / 1000)}${frac ? `.${frac}` : ""}`;
          };
          return failure(402, "insufficient_credits", "insufficient_credits", `This call needs ${cr(credits)} credits; ${cr(balance)} remain.`, {
            pay_url: "http://127.0.0.1:3000/pay/ps_dev",
            credits_required: cr(credits),
            credits_remaining: cr(balance),
          });
        }
        const id = `res_${crypto.randomUUID().replaceAll("-", "")}`;
        await storage.put("balance", balance - credits);
        await storage.put(`res:${id}`, { credits, api_id: String(body.api_id) } satisfies Reservation);
        console.log(JSON.stringify({ domain: "billing-stub", event: "reserve", id, credits, request_id: body.request_id }));
        return json(200, { reservation_id: id, credits, remaining: balance - credits });
      }
      case "/commit": {
        const id = String(body.reservation_id);
        const r = await storage.get<Reservation>(`res:${id}`);
        if (!r) return failure(404, "not_found", "not_found", "No such reservation.");
        await storage.delete(`res:${id}`);
        console.log(JSON.stringify({ domain: "billing-stub", event: "commit", id, status: body.status }));
        return json(200, { credits: r.credits, remaining: await this.balance() });
      }
      case "/release": {
        const id = String(body.reservation_id);
        const r = await storage.get<Reservation>(`res:${id}`);
        if (r) {
          await storage.put("balance", (await this.balance()) + r.credits);
          await storage.delete(`res:${id}`);
        }
        console.log(JSON.stringify({ domain: "billing-stub", event: "release", id }));
        return json(200, { remaining: await this.balance() });
      }
      case "/grant": {
        const balance = (await this.balance()) + Number(body.delta ?? 0);
        await storage.put("balance", balance);
        return json(200, { balance });
      }
      case "/state": {
        const held = await storage.list<Reservation>({ prefix: "res:" });
        return json(200, { balance: await this.balance(), reservations: held.size });
      }
      // Raw events from the queue consumer below.
      case "/event": {
        const events = (await storage.get<unknown[]>("events")) ?? [];
        events.push(body);
        await storage.put("events", events);
        return json(200, { count: events.length });
      }
      case "/events":
        return json(200, { events: (await storage.get<unknown[]>("events")) ?? [] });
      default:
        return failure(404, "not_found", "route_not_found", "No such account call.");
    }
  }
}

export default {
  async fetch(): Promise<Response> {
    return failure(404, "not_found", "route_not_found", "The billing stub has no public routes.");
  },
  async queue(batch: MessageBatch<unknown>, env: Env): Promise<void> {
    const stub = env.ACCOUNTS.get(env.ACCOUNTS.idFromName("events"));
    for (const m of batch.messages) {
      console.log(JSON.stringify({ domain: "billing-stub", event: "raw_event", raw: m.body }));
      await stub.fetch("https://account.internal/event", { method: "POST", body: JSON.stringify(m.body) });
    }
  },
};
