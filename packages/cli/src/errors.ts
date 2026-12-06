// Errors and exit codes (agent-connect-oauth.md §7). Every failure the CLI prints is a CliError, so a
// script can branch on the exit code and `--json` prints the platform's error body as it came.

export const EXIT = {
  ok: 0,
  other: 1,
  invalidInput: 2,
  unauthorized: 3,
  insufficientCredits: 4,
  rateLimited: 5,
  approval: 6,
} as const;
export type ExitCode = (typeof EXIT)[keyof typeof EXIT];

/** The platform error shape (FR-GW-5). */
export type ApiErrorBody = {
  type?: string;
  code: string;
  message: string;
  field?: string;
  fix?: string;
  docs?: string;
  retryable?: boolean;
  request_id?: string;
  pay_url?: string;
  retry_after_s?: number;
  [k: string]: unknown;
};

export class CliError extends Error {
  readonly exit: ExitCode;
  readonly code: string;
  readonly fix?: string;
  readonly body?: ApiErrorBody;
  readonly status?: number;
  /** The command already printed what the person needs; only the exit code is left. */
  readonly shown: boolean;

  constructor(message: string, o: { exit?: ExitCode; code?: string; fix?: string; body?: ApiErrorBody; status?: number; shown?: boolean } = {}) {
    super(message);
    this.name = "CliError";
    this.exit = o.exit ?? EXIT.other;
    this.code = o.code ?? "cli.error";
    this.fix = o.fix;
    this.body = o.body;
    this.status = o.status;
    this.shown = o.shown ?? false;
  }

  toJSON(): { error: ApiErrorBody } {
    return { error: this.body ?? { code: this.code, message: this.message, ...(this.fix ? { fix: this.fix } : {}) } };
  }
}

/** Usage mistakes: unknown command, missing argument, bad flag value. */
export const usage = (message: string, fix?: string) => new CliError(message, { exit: EXIT.invalidInput, code: "cli.usage", fix });

/** Map a platform error to its exit code. */
export function exitFor(status: number, body: ApiErrorBody): ExitCode {
  const type = body.type ?? body.code;
  if (body.code?.startsWith("identity.approval") || body.code === "cli.approval") return EXIT.approval;
  if (type === "invalid_input" || status === 400 || status === 422) return EXIT.invalidInput;
  if (type === "unauthorized" || type === "forbidden" || type === "forbidden_tier" || status === 401 || status === 403) return EXIT.unauthorized;
  if (type === "insufficient_credits" || status === 402) return EXIT.insufficientCredits;
  if (type === "rate_limited" || status === 429) return EXIT.rateLimited;
  return EXIT.other;
}

export function fromApi(status: number, body: unknown): CliError {
  const b = (body as { error?: ApiErrorBody } | null)?.error;
  // OAuth endpoints answer in the RFC 6749 shape, with our stable code beside it.
  const o = body as { error?: unknown; error_description?: unknown; code?: unknown; docs?: unknown } | null;
  const oauth: ApiErrorBody | null =
    o && typeof o.error === "string" && typeof o.code === "string"
      ? { code: o.code, message: typeof o.error_description === "string" ? o.error_description : o.error, docs: typeof o.docs === "string" ? o.docs : undefined }
      : null;
  const err: ApiErrorBody =
    b && typeof b.code === "string"
      ? b
      : oauth ?? { code: "upstream_unavailable", message: `The server answered ${status} without an error body.`, retryable: status >= 500 };
  return new CliError(err.message, { exit: exitFor(status, err), code: err.code, fix: err.fix, body: err, status });
}
