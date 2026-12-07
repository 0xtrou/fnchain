# MEM-056 · Health checks hit light endpoints, never SSR pages

- Date: 2026-12-07.
- Source: Cloudflare analytics for `snapfzz-web-web` read by the founder (7 days to 2026-12-07); developers.cloudflare.com/workers/platform/limits (read 2026-12-07).
- Related: DEC-074, ADR-052, MEM-023 (superseded here), MEM-045.

- **What happened.** 1,638 of 20,893 web requests in 7 days ended `exceededResources`. A sample of 100 were all `snapfzz-status-probe/1`, fetching `snapfzz.com/` and `platform.snapfzz.com/signin` once a minute. A server-rendered Next.js page plus the edge guard in middleware does not fit reliably in 10 ms of CPU.
- **Limits (Workers Free, checked 2026-12-07):** 10 ms CPU per HTTP request and per cron run; 128 MB memory per isolate. The docs name the CPU outcome `exceededCpu` and the memory outcome `exceededMemory`, both answered with error 1102 "Worker exceeded resource limits"; the founder's analytics showed `exceededResources`, the same family. The docs also say server-side rendering usually takes 10 to 20 ms.
- **Rule.** A monitor, warm-up or synthetic check hits an endpoint that answers without rendering: a Worker's `/health` (no binding touched) or a static file such as `robots.txt`. Never a server-rendered page, and never once a minute against a Free-plan Worker.
- **`robots.txt` on the web app** is a Next metadata route built at build time, but the request still runs through the web Worker and its middleware (edge guard). It is far lighter than a page; if it ever shows resource errors, point the monitor at a file under `public/`.
