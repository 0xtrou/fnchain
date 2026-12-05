import errorsJson from "@gumpbox-api/docs/errors.json";

export type ErrorDoc = {
  code: string;
  type: string;
  status: number;
  title: string;
  description: string;
  fix: string;
  retryable: boolean;
  owner: string;
  since: string;
};

// Generated from code (packages/docs). Render it, never copy it.
export const errorDocs = errorsJson.codes as ErrorDoc[];

export function errorByCode(code: string): ErrorDoc | undefined {
  return errorDocs.find((e) => e.code === code);
}
