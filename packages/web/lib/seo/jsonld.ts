// JSON-LD builders (schema.org). Each returns a plain object for <JsonLd data={...} />.
import { plans } from "../config";
import { SITE_URL } from "../site";
import { SITE_DESCRIPTION, SITE_NAME, absoluteUrl } from "./metadata";

export type Json = Record<string, unknown>;

const LOGO = absoluteUrl("/brand/snapfzz-api-512.png");

const organizationRef = { "@type": "Organization", "@id": `${SITE_URL}/#organization` };

export function organization(): Json {
  return {
    "@context": "https://schema.org",
    "@type": "Organization",
    "@id": `${SITE_URL}/#organization`,
    name: SITE_NAME,
    url: SITE_URL,
    logo: { "@type": "ImageObject", url: LOGO, width: 512, height: 512 },
    description: SITE_DESCRIPTION,
  };
}

export function webSite(): Json {
  return {
    "@context": "https://schema.org",
    "@type": "WebSite",
    "@id": `${SITE_URL}/#website`,
    name: SITE_NAME,
    url: SITE_URL,
    description: SITE_DESCRIPTION,
    inLanguage: "en",
    publisher: organizationRef,
  };
}

/** The product, with one offer per plan taken from packages/pricing/plans.json (list price per month, USD). */
export function softwareApplication(): Json {
  return {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    "@id": `${SITE_URL}/#software`,
    name: SITE_NAME,
    url: SITE_URL,
    description: SITE_DESCRIPTION,
    applicationCategory: "DeveloperApplication",
    operatingSystem: "Web, HTTP API, MCP",
    publisher: organizationRef,
    offers: plans.map((p) => ({
      "@type": "Offer",
      name: `${p.name} plan`,
      url: absoluteUrl("/pricing"),
      price: p.price_usd_month.toFixed(2),
      priceCurrency: "USD",
      availability: "https://schema.org/InStock",
      priceSpecification: {
        "@type": "UnitPriceSpecification",
        price: p.price_usd_month.toFixed(2),
        priceCurrency: "USD",
        billingDuration: 1,
        unitCode: "MON",
      },
    })),
  };
}

export function breadcrumbs(items: { name: string; path: string }[]): Json {
  return {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: items.map((it, i) => ({ "@type": "ListItem", position: i + 1, name: it.name, item: absoluteUrl(it.path) })),
  };
}

export type ArticleInput = {
  path: string;
  title: string;
  description: string;
  published: string;
  modified: string;
  section: string;
  keywords: string[];
  words: number;
  image: string;
};

export function blogPosting(a: ArticleInput): Json {
  const url = absoluteUrl(a.path);
  return {
    "@context": "https://schema.org",
    "@type": "BlogPosting",
    "@id": `${url}#article`,
    headline: a.title,
    description: a.description,
    url,
    mainEntityOfPage: { "@type": "WebPage", "@id": url },
    image: [a.image],
    datePublished: a.published,
    dateModified: a.modified,
    author: organizationRef,
    publisher: { ...organizationRef, name: SITE_NAME, logo: { "@type": "ImageObject", url: LOGO } },
    articleSection: a.section,
    keywords: a.keywords.join(", "),
    wordCount: a.words,
    inLanguage: "en",
    isPartOf: { "@type": "Blog", "@id": `${SITE_URL}/blog#blog` },
  };
}

export function blogIndex(posts: { path: string; title: string; description: string; published: string }[]): Json {
  return {
    "@context": "https://schema.org",
    "@type": "Blog",
    "@id": `${SITE_URL}/blog#blog`,
    name: `${SITE_NAME} blog`,
    url: absoluteUrl("/blog"),
    description: "Product news, engineering notes and guides to the Snapfzz APIs.",
    inLanguage: "en",
    publisher: organizationRef,
    blogPost: posts.map((p) => ({
      "@type": "BlogPosting",
      headline: p.title,
      description: p.description,
      url: absoluteUrl(p.path),
      datePublished: p.published,
    })),
  };
}

export function faqPage(items: { question: string; answer: string }[]): Json {
  return {
    "@context": "https://schema.org",
    "@type": "FAQPage",
    mainEntity: items.map((q) => ({ "@type": "Question", name: q.question, acceptedAnswer: { "@type": "Answer", text: q.answer } })),
  };
}
