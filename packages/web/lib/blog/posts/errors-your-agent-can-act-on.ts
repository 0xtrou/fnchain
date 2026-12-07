import { errorDocs } from "../../errors-docs";
import { code, h2, json, ol, p, table, ul } from "../build";
import type { Post } from "../types";

export const post: Post = {
  slug: "errors-your-agent-can-act-on",
  title: "Errors your agent can act on",
  description: "Every Snapfzz error has a stable code, a fix, a docs link and a retry flag. How the registry works and how an agent should branch on it. Codes are never reused.",
  summary:
    "Every error has a broad type that sets the HTTP status and an exact code that never changes. It also says what to fix, whether a retry can help, and where the docs page is. Codes are declared in code and the error pages are generated from the declarations.",
  date: "2026-11-30",
  category: "Engineering",
  tags: ["errors", "agents", "reliability"],
  related: ["what-a-call-costs", "how-we-test-every-api-with-golden-vectors", "finding-the-right-api-from-a-sentence"],
  sources: [
    { title: "Snapfzz error codes", url: "/docs/errors" },
    { title: "Snapfzz error: evm.invalid_hex", url: "/docs/errors/evm.invalid_hex" },
    { title: "Snapfzz error: insufficient_credits", url: "/docs/errors/insufficient_credits" },
    { title: "MDN: HTTP response status codes", url: "https://developer.mozilla.org/en-US/docs/Web/HTTP/Status" },
    { title: "MDN: Retry-After header", url: "https://developer.mozilla.org/en-US/docs/Web/HTTP/Headers/Retry-After" },
  ],
  body: () => {
    const hex = errorDocs.find((e) => e.code === "evm.invalid_hex");
    const credits = errorDocs.find((e) => e.code === "insufficient_credits");
    const byType = new Map<string, { status: number; n: number; retry: number }>();
    for (const e of errorDocs) {
      const t = byType.get(e.type) ?? { status: e.status, n: 0, retry: 0 };
      t.n += 1;
      t.retry += e.retryable ? 1 : 0;
      byType.set(e.type, t);
    }
    const shape = (e: typeof hex) =>
      e && {
        error: { code: e.code, type: e.type, message: e.title, fix: e.fix, docs: `https://snapfzz.com/docs/errors/${e.code}`, retryable: e.retryable, request_id: "req_0190…" },
      };
    return [
      h2("What is wrong with most API errors?"),
      p("A typical error is a status code and a sentence. A person reads the sentence and fixes the problem. An agent has to guess. It cannot tell a typo in a field from an expired key from a temporary outage, and it either retries forever or gives up."),
      p("Agents are the main users of Snapfzz, so an error has to carry what an agent needs to decide."),
      h2("What is in an error?"),
      table(
        ["Field", "What it is for"],
        ["`type`", "The broad class. It sets the HTTP status."],
        ["`code`", "The exact reason. It is stable. Branch on this."],
        ["`message`", "A short description for logs and people."],
        ["`field`", "The input field at fault, when there is one."],
        ["`fix`", "What to change before trying again."],
        ["`docs`", "The page for this code."],
        ["`retryable`", "Whether sending the same request again can work."],
        ["`request_id`", "The id of this request, for support and reports."],
        ["`feedback_url`", "A one-time link to report a wrong result or a confusing error about this exact call."],
      ),
      p("Some errors add fields. A payment error has a `pay_url`, and a rate limit can add `retry_after_s`, which the gateway also sends as a `Retry-After` header."),
      ...(hex ? [json(shape(hex), "evm.invalid_hex, a 400 error from a decoder")] : []),
      h2("How do codes stay stable?"),
      p("Codes are never renamed or reused. A change is a new code. An agent that learned to handle `evm.invalid_hex` last month can rely on it next month."),
      p("Each crate declares the errors it can raise in one registry, with a code, a type, a title, a description, a fix, a retry flag and the version that introduced it. An error can only be built from a registered code, so an undocumented error cannot reach a client. The error pages on this site are generated from the registry, and a check fails the release if the generated pages differ from the code."),
      p(`The registry has ${errorDocs.length} codes today. Platform codes are plain snake_case, such as \`insufficient_credits\`. Domain codes are prefixed with the domain, such as \`evm.invalid_hex\`.`),
      h2("How do types map to status codes?"),
      table(
        ["Type", "HTTP status", "Codes", "Retryable codes"],
        ...[...byType.entries()].map(([type, v]) => [`\`${type}\``, String(v.status), String(v.n), String(v.retry)]),
      ),
      p("The retry flag is per code. A rate limit, an upstream outage and an internal error are retryable. A bad field is not, because the same request would fail again."),
      h2("How should an agent handle one?"),
      ol(
        "Branch on `code`, never on the message text.",
        "If `retryable` is true, wait (use `retry_after_s` when present) and send the same request again, a few times.",
        "If it is false and there is a `field`, change that input using `fix` and try again.",
        "If there is a `pay_url`, give it to the person. They pay in one step and the next call works.",
        "Otherwise stop, and use `request_id` and the `feedback_url` when reporting.",
      ),
      ...(credits
        ? [p(`The most common case for a working agent is running out of credits. The error is \`${credits.code}\`, status ${credits.status}, and it is not retryable as is. Its fix reads: “${credits.fix}”`)]
        : []),
      h2("Do errors cost credits?"),
      p("No. The gateway keeps a call's credits only on a 2xx answer and gives them back on anything else. Every error page lists \"Credits charged: none\". See [what a call costs](/blog/what-a-call-costs)."),
      h2("How do errors look in MCP?"),
      p("Through the MCP server a failed call returns a tool result with `isError: true` and the same error object as structured content. An agent uses the same logic for HTTP and MCP."),
      code(`{\n  "isError": true,\n  "structuredContent": { "error": { "code": "…", "fix": "…", "retryable": false } }\n}`, { lang: "json", title: "Shape of a failed MCP tool call" }),
      h2("Where is the full list?"),
      p("The [error codes page](/docs/errors) lists all of them. Each has its own page with what it means, the fix, and whether to retry."),
      ul("The codes page is generated, so it is as current as the code.", "The same data feeds the `fix` text in the response."),
    ];
  },
};
