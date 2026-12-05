// Error shape (ADR-020): { error: { type, code, message, field?, fix, docs, retryable, request_id } }
// Branch on `type` (the broad class) and show `message`. `code` is the exact reason.
export type ApiErrorBody = {
  type?: string;
  code: string;
  message: string;
  field?: string;
  fix?: string;
  docs?: string;
  retryable?: boolean;
  request_id?: string;
};

export class ApiError extends Error {
  readonly status: number;
  readonly type: string;
  readonly code: string;
  readonly field?: string;
  readonly fix?: string;
  readonly docs?: string;
  readonly retryable: boolean;
  readonly requestId?: string;

  constructor(status: number, body: ApiErrorBody) {
    super(body.message);
    this.name = "ApiError";
    this.status = status;
    this.type = body.type ?? body.code;
    this.code = body.code;
    this.field = body.field;
    this.fix = body.fix;
    this.docs = body.docs;
    this.retryable = body.retryable ?? false;
    this.requestId = body.request_id;
  }

  get unauthorized(): boolean {
    return this.type === "unauthorized" || this.status === 401;
  }
}

export function isApiError(e: unknown): e is ApiError {
  return e instanceof ApiError;
}

/** Parse an error response. Falls back to a generic error when the body is not the contract shape. */
export async function errorFromResponse(res: Response): Promise<ApiError> {
  try {
    const json = (await res.json()) as { error?: ApiErrorBody };
    if (json.error && typeof json.error.message === "string") {
      return new ApiError(res.status, json.error);
    }
  } catch {
    // not JSON
  }
  return new ApiError(res.status, { code: "unknown_error", message: `Request failed (${res.status}).` });
}
