// The generated OpenAPI document (ADR-020, copied to public/ by scripts/sync-brand.ts),
// cut down to one API for its reference page and playground.
import spec from "@/public/openapi.json";

type Operation = { operationId: string; summary?: string; description?: string; [k: string]: unknown };
type Paths = Record<string, Record<string, Operation>>;

export type OpenApiDoc = { paths: Paths; info: Record<string, unknown>; [k: string]: unknown };

const doc = spec as unknown as OpenApiDoc;

/** Live operations of one catalog API, as [path, method, operation]. */
export function operationsOf(apiId: string): [string, string, Operation][] {
  return Object.entries(doc.paths).flatMap(([path, methods]) =>
    Object.entries(methods)
      .filter(([, op]) => op.operationId === apiId)
      .map(([method, op]): [string, string, Operation] => [path, method, op]),
  );
}

/** A document holding only this API's routes, or null when the API has no code yet. */
export function specFor(apiId: string): OpenApiDoc | null {
  const ops = operationsOf(apiId);
  if (!ops.length) return null;
  const paths: Paths = {};
  ops.forEach(([path, method, op], i) => {
    // One catalog API can serve several routes under the same id; operation ids must be unique.
    const operationId = ops.length > 1 ? `${apiId}.${path.split("/").at(-1) ?? i}` : apiId;
    paths[path] = { ...(paths[path] ?? {}), [method]: { ...op, operationId, tags: [apiId] } };
  });
  return { ...doc, info: { ...doc.info, title: apiId }, paths, tags: [{ name: apiId }] };
}
