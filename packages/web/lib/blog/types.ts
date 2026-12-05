export type Block =
  | { t: "h2"; id: string; text: string }
  | { t: "h3"; id: string; text: string }
  | { t: "p"; text: string }
  | { t: "ul"; items: string[] }
  | { t: "ol"; items: string[] }
  | { t: "code"; lang?: string; title?: string; text: string }
  | { t: "table"; head: string[]; rows: string[][] }
  | { t: "note"; text: string };

export type Source = { title: string; url: string };

export type PostCategory = "Product" | "Engineering" | "Guides" | "Changelog";

export type Post = {
  slug: string;
  title: string;
  /** Meta description, at most 155 characters. */
  description: string;
  /** Two or three factual sentences shown at the top of the post and in the post list. */
  summary: string;
  /** ISO day. Never later than the day the site is built. */
  date: string;
  updated?: string;
  category: PostCategory;
  tags: string[];
  /** Slugs of related posts, shown under the post. */
  related: string[];
  /** Primary sources: specs, official docs, the Snapfzz reference. Shown as a list at the end. */
  sources: Source[];
  /** Blocks, or a function that builds them at render time from config (prices, counts). */
  body: Block[] | (() => Block[]);
};
