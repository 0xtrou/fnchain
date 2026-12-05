// Dev only. The primary Worker of the local wrangler session (scripts/dev.ts).
//
// One multi-config `wrangler dev` session is the only way to share queues and Durable Objects and
// to resolve service bindings between Workers, but it serves just its primary Worker on a port.
// This router is that primary: it forwards a request to the Worker named in `x-snapfzz-dev-target`.
// scripts/dev.ts runs a small proxy that listens on each Worker's contract port (8787 to 8793)
// and sets that header, so the web app, curl and the e2e test use the ports of the contract.
interface Env {
  [binding: string]: { fetch(req: Request): Promise<Response> } | string | undefined;
}

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    const target = req.headers.get('x-snapfzz-dev-target') ?? '';
    const service = env[`T_${target.toUpperCase()}`];
    if (!service || typeof service === 'string') {
      return Response.json({ error: { code: 'route_not_found', message: `no dev target '${target}'` } }, { status: 404 });
    }
    const headers = new Headers(req.headers);
    headers.delete('x-snapfzz-dev-target');
    return service.fetch(new Request(req, { headers }));
  },
};
