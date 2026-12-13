// The JSON-LD each public page prints must have the shape search engines read: right @type, the properties
// Google requires for it, absolute https URLs on the page's host, ISO dates, and prices taken from the pricing config.
import { describe, expect, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import { JsonLd } from "../components/JsonLd";
import { plans } from "../lib/config";
import { docsFaq, jackpotFaq, pricingFaq } from "../lib/seo/faq";
import { type Json, blogPosting, blogIndex, breadcrumbs, faqPage, organization, softwareApplication, techArticle, webPage, webSite } from "../lib/seo/jsonld";
import { seoPage } from "../lib/seo/pages";
import { homeFaq } from "../lib/home-faq";
import { PLATFORM_URL, SITE_URL } from "../lib/site";

const ISO_DAY = /^\d{4}-\d{2}-\d{2}$/;
// Absolute on one of the deployment's own hosts (https on a real deployment; the local stack when unset, ADR-054).
const isHttps = (u: unknown): boolean => typeof u === "string" && [SITE_URL, PLATFORM_URL].some((o) => u.startsWith(o)) && !!new URL(u).host;
const nonEmpty = (v: unknown): boolean => typeof v === "string" && v.trim().length > 0;

/** Every value that is named url, item, @id or target is an absolute https URL; no value is undefined. */
function walk(node: unknown, visit: (key: string, value: unknown) => void): void {
  if (Array.isArray(node)) return node.forEach((n) => walk(n, visit));
  if (node && typeof node === "object") {
    for (const [k, v] of Object.entries(node)) {
      visit(k, v);
      walk(v, visit);
    }
  }
}

function checkCommon(data: Json) {
  expect(data["@context"]).toBe("https://schema.org");
  expect(nonEmpty(data["@type"])).toBe(true);
  walk(data, (k, v) => {
    expect({ k, defined: v !== undefined }).toEqual({ k, defined: true });
    if (k === "url" || k === "item" || k === "@id") expect({ k, v, https: isHttps(String(v).split("#")[0]) }).toEqual({ k, v, https: true });
    if (k === "datePublished" || k === "dateModified") expect(String(v)).toMatch(ISO_DAY);
  });
  // The data survives a round trip through JSON, which is what the page prints.
  expect(JSON.parse(JSON.stringify(data))).toEqual(data);
}

describe("Organization and WebSite (home page)", () => {
  test("organization has a name, url and logo", () => {
    const o = organization();
    checkCommon(o);
    expect(o["@type"]).toBe("Organization");
    expect(o.name).toBe("Fnchain");
    expect(o.url).toBe(SITE_URL);
    expect(String((o.logo as Json).url)).toMatch(new RegExp(`^${SITE_URL.replace(/[.]/g, "\\.")}/brand/.+\\.png$`));
  });

  test("website has a SearchAction whose target is the catalog search", () => {
    const w = webSite();
    checkCommon(w);
    expect(w["@type"]).toBe("WebSite");
    const a = w.potentialAction as { "@type": string; target: { urlTemplate: string }; "query-input": string };
    expect(a["@type"]).toBe("SearchAction");
    expect(a.target.urlTemplate).toBe(`${SITE_URL}/catalog?q={search_term_string}`);
    expect(a["query-input"]).toBe("required name=search_term_string");
  });
});

describe("pricing", () => {
  test("one Offer per plan, priced from plans.json", () => {
    const app = softwareApplication();
    checkCommon(app);
    expect(app["@type"]).toBe("SoftwareApplication");
    expect(app.applicationCategory).toBe("DeveloperApplication");
    const offers = app.offers as Json[];
    expect(offers).toHaveLength(plans.length);
    plans.forEach((p, i) => {
      const o = offers[i]!;
      expect(o["@type"]).toBe("Offer");
      expect(o.price).toBe(p.price_usd_month.toFixed(2));
      expect(o.priceCurrency).toBe("USD");
      expect(o.name).toBe(`${p.name} plan`);
      expect(Number.isFinite(Number(o.price))).toBe(true);
    });
  });
});

describe("FAQPage", () => {
  const sale = { name: "Year-end sale", yearlyPct: 55, monthlyPct: 35, monthlyMonths: 3, endLabelYear: "5 Jan 2027" };
  const sets: [string, { question: string; answer: string }[]][] = [
    ["home", homeFaq()],
    ["pricing", pricingFaq(sale)],
    ["pricing without a sale", pricingFaq(null)],
    ["docs", docsFaq()],
    ["jackpot", jackpotFaq()],
  ];
  for (const [name, faq] of sets) {
    test(`${name}: every question has a direct answer`, () => {
      const data = faqPage(faq);
      checkCommon(data);
      expect(data["@type"]).toBe("FAQPage");
      const main = data.mainEntity as Json[];
      expect(main.length).toBeGreaterThanOrEqual(3);
      for (const q of main) {
        expect(q["@type"]).toBe("Question");
        expect(nonEmpty(q.name)).toBe(true);
        const a = q.acceptedAnswer as Json;
        expect(a["@type"]).toBe("Answer");
        expect(nonEmpty(a.text)).toBe(true);
      }
      expect(new Set(faq.map((q) => q.question)).size).toBe(faq.length);
    });
  }

  test("the pricing answers use the config's prices", () => {
    const answer = pricingFaq(null).find((q) => q.question === "How much does Fnchain cost?")!.answer;
    for (const p of plans) expect(answer).toContain(`$${p.price_usd_month} a month`);
  });

  test("the jackpot FAQ states no rules (ADR-004)", () => {
    const text = jackpotFaq().map((q) => `${q.question} ${q.answer}`).join(" ");
    expect(text).not.toMatch(/per day|cooldown|expire|limit|hours/i);
  });
});

describe("BreadcrumbList", () => {
  test("positions run from 1 and every item is an absolute URL on the given host", () => {
    const b = breadcrumbs([{ name: "Home", path: "/" }, { name: "Docs", path: "/docs" }, { name: "MCP", path: "/docs/mcp" }]);
    checkCommon(b);
    const items = b.itemListElement as { position: number; name: string; item: string }[];
    expect(items.map((i) => i.position)).toEqual([1, 2, 3]);
    expect(items.map((i) => i.item)).toEqual([`${SITE_URL}/`, `${SITE_URL}/docs`, `${SITE_URL}/docs/mcp`]);
  });

  test("the jackpot trail points at the site, then at the platform page", () => {
    const b = breadcrumbs([{ name: "Fnchain", path: SITE_URL }, { name: "Free jackpot", path: "/jackpot" }], PLATFORM_URL);
    const items = b.itemListElement as { item: string }[];
    expect(items.map((i) => i.item)).toEqual([`${SITE_URL}/`, `${PLATFORM_URL}/jackpot`]);
  });
});

describe("WebPage and CollectionPage", () => {
  test("a page names its host, its modified day and the website it belongs to", () => {
    const p = seoPage("/jackpot");
    const w = webPage({ path: p.path, name: "Fnchain free jackpot", description: p.description, modified: p.updated, origin: PLATFORM_URL });
    checkCommon(w);
    expect(w["@type"]).toBe("WebPage");
    expect(w.url).toBe(`${PLATFORM_URL}/jackpot`);
    expect((w.isPartOf as Json)["@id"]).toBe(`${SITE_URL}/#website`);
  });

  test("a collection lists its items with positions", () => {
    const w = webPage({ path: "/catalog", name: "Catalog", description: "d", modified: "2026-12-07", type: "CollectionPage", items: [{ name: "a", path: "/docs/api/a" }, { name: "b", path: "/docs/api/b" }] });
    checkCommon(w);
    expect(w["@type"]).toBe("CollectionPage");
    const list = w.mainEntity as { numberOfItems: number; itemListElement: { position: number; url: string }[] };
    expect(list.numberOfItems).toBe(2);
    expect(list.itemListElement.map((i) => i.position)).toEqual([1, 2]);
  });
});

describe("TechArticle and APIReference (docs)", () => {
  const input = { path: "/docs/mcp", title: "Connect with MCP", description: "d", published: "2026-12-05", modified: "2026-12-07", section: "Connect" };

  test("a docs page has a headline of at most 110 characters, dates, author and publisher", () => {
    const a = techArticle(input);
    checkCommon(a);
    expect(a["@type"]).toBe("TechArticle");
    expect(String(a.headline).length).toBeLessThanOrEqual(110);
    expect((a.author as Json)["@id"]).toBe(`${SITE_URL}/#organization`);
    expect(((a.publisher as Json).logo as Json).url).toMatch(new RegExp(`^${SITE_URL.replace(/[.]/g, "\\.")}/`));
    expect(String(a.dateModified) >= String(a.datePublished)).toBe(true);
  });

  test("an API page is an APIReference", () => {
    const a = techArticle({ ...input, path: "/docs/api/evm.tx.decode", title: "evm.tx.decode", type: "APIReference" });
    checkCommon(a);
    expect(a["@type"]).toBe("APIReference");
    expect(a.programmingModel).toBeDefined();
  });
});

describe("BlogPosting and Blog", () => {
  test("a post has the properties Google requires for an article", () => {
    const b = blogPosting({
      path: "/blog/x",
      title: "T",
      description: "d",
      published: "2026-12-05",
      modified: "2026-12-06",
      section: "Product",
      keywords: ["a", "b"],
      words: 400,
      image: `${SITE_URL}/blog/covers/x-social.jpg`,
    });
    checkCommon(b);
    expect(b["@type"]).toBe("BlogPosting");
    for (const k of ["headline", "image", "datePublished", "dateModified", "author", "publisher", "mainEntityOfPage"]) expect(b[k]).toBeDefined();
    expect(b.keywords).toBe("a, b");
  });

  test("the blog index lists its posts", () => {
    const b = blogIndex([{ path: "/blog/x", title: "T", description: "d", published: "2026-12-05" }]);
    checkCommon(b);
    expect(b["@type"]).toBe("Blog");
    expect(b.blogPost).toHaveLength(1);
  });
});

describe("JsonLd component", () => {
  test("prints one script of type application/ld+json and escapes the data so it cannot close the tag", () => {
    const html = renderToStaticMarkup(JsonLd({ data: { "@context": "https://schema.org", "@type": "Thing", name: "</script><b>x" } }));
    expect(html.startsWith('<script type="application/ld+json">')).toBe(true);
    expect(html.match(/<\/script>/g)).toHaveLength(1);
    expect(html).toContain("\\u003c/script>");
  });
});
