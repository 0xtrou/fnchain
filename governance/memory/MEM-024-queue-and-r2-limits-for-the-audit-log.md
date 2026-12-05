# MEM-024 · Queue and R2 limits behind the audit log

- Date: 2026-12-05.
- Source: developers.cloudflare.com, Queues limits page and R2 limits page, read on this date.
- Related: ADR-031, ADR-015, MEM-005.

- **Queues:** message size 128 KB (1 KB = 1,000 bytes, and about 100 bytes of internal metadata count); `sendBatch` at most 100 messages or 256 KB; consumer batch at most 100 messages; 5,000 messages a second per queue; retention up to 14 days (Free: 24 hours); 100 retries; consumer wall time 15 minutes; consumer CPU 30 s by default, up to 5 minutes (`limits.cpu_ms`).
- **R2:** object size up to 5 TiB (5 GiB per single-part upload); key length 1,024 bytes; object metadata 8,192 bytes; **one concurrent write per second to the same key** (more returns 429), so one object per request id is safe because each key is written once, or again only by a redelivery; no limit on objects or storage per bucket.
- **What the audit log does with them:** one queue message carries the whole exchange, so the gateway caps each body at 32 KB of JSON-escaped text, header values at 512 bytes, 32 headers a side and the path at 512 bytes; the worst case serializes to under 110 KB, with a test (`worst_case_event_fits_a_queue_message`). Control characters count 6 bytes once escaped, which is why the cap counts escaped bytes and not characters.
- The indexer writes one R2 object per request of a batch (up to 100, concurrent puts in one invocation). Not verified: how many of these count against the Workers subrequest limit on the Free plan (50, MEM-023). If a batch of 100 fails there, lower `max_batch_size` or write the objects in chunks.
