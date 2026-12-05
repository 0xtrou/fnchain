import Link from "next/link";
import type { ReactNode } from "react";

// Inline markup in blog text: `code` and [label](url). Anything else is plain text.
const TOKEN = /(`[^`]+`|\[[^\]]+\]\([^)]+\))/g;

export function Inline({ text }: { text: string }) {
  const out: ReactNode[] = [];
  text.split(TOKEN).forEach((part, i) => {
    if (!part) return;
    if (part.startsWith("`")) {
      out.push(<code key={i}>{part.slice(1, -1)}</code>);
      return;
    }
    const link = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(part);
    if (link) {
      const [, label = "", href = ""] = link;
      out.push(
        href.startsWith("/") ? (
          <Link key={i} href={href}>
            {label}
          </Link>
        ) : (
          <a key={i} href={href} rel="noopener">
            {label}
          </a>
        ),
      );
      return;
    }
    out.push(part);
  });
  return <>{out}</>;
}
