// FR-GW-5 error shape: { error: { code, message, field?, request_id } }
export type ApiErrorBody = { code: string; message: string; field?: string; request_id?: string };

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly field?: string;
  readonly requestId?: string;

  constructor(status: number, body: ApiErrorBody) {
    super(body.message);
    this.name = "ApiError";
    this.status = status;
    this.code = body.code;
    this.field = body.field;
    this.requestId = body.request_id;
  }

  get unauthorized(): boolean {
    return this.status === 401;
  }
}

export function isApiError(e: unknown): e is ApiError {
  return e instanceof ApiError;
}

/** Parse an error response. Falls back to a generic error when the body is not the FR-GW-5 shape. */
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
