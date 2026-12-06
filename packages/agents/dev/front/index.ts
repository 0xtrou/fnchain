// Dev only. The one Worker with a port in the local MCP, OAuth and usage stack
// (`wrangler dev` gives only the primary Worker a port). It forwards:
//   /auth/*   -> snapfzz-identity-auth (prefix stripped)
//   /usage/*  -> snapfzz-usage-read (prefix stripped)
//   /mcp, /.well-known/oauth-protected-resource* -> snapfzz-agents-mcp
//   POST /dev/events -> Queue snapfzz-raw-events (an array of raw events)
// Never deployed.
interface Env {
  AUTH: Fetcher;
  MCP: Fetcher;
  READ: Fetcher;
  EVENTS: Queue;
}

function forward(target: Fetcher, req: Request, strip: string): Promise<Response> {
  const url = new URL(req.url);
  url.pathname = url.pathname.slice(strip.length) || "/";
  return target.fetch(new Request(url, req));
}

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    const path = new URL(req.url).pathname;
    if (path.startsWith("/auth/")) return forward(env.AUTH, req, "/auth");
    if (path.startsWith("/usage/")) return forward(env.READ, req, "/usage");
    if (path === "/mcp" || path.startsWith("/.well-known/oauth-protected-resource")) return env.MCP.fetch(req);
    if (req.method === "POST" && path === "/dev/events") {
      const events = (await req.json()) as unknown[];
      await env.EVENTS.sendBatch(events.map((body) => ({ body })));
      return Response.json({ queued: events.length });
    }
    return Response.json({ ok: true, routes: ["/auth/*", "/usage/*", "/mcp", "/dev/events"] });
  },
};
