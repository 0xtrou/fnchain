import { JsonLd } from "@/components/JsonLd";
import { LAUNCH_DATE } from "@/lib/seo/dates";
import { breadcrumbs, techArticle } from "@/lib/seo/jsonld";

type Props = {
  path: string;
  title: string;
  description: string;
  /** ISO day of the last change. */
  updated: string;
  /** Section the article belongs to, for example "Connect" or "Reference". */
  section: string;
  /** Pages above this one, after Home. */
  trail?: { name: string; path: string }[];
  /** APIReference for the page of one API. */
  type?: "TechArticle" | "APIReference";
  /** Extra structured data of the page, for example its FAQ. */
  extra?: object[];
};

/** Structured data of a documentation page: a TechArticle (or APIReference) and the breadcrumb trail. */
export function DocsLd({ path, title, description, updated, section, trail = [{ name: "Docs", path: "/docs" }], type, extra = [] }: Props) {
  const crumbs = path === "/docs" ? [] : trail;
  return (
    <JsonLd
      data={[
        techArticle({ path, title, description, published: LAUNCH_DATE, modified: updated, section, type }),
        breadcrumbs([{ name: "Home", path: "/" }, ...crumbs, { name: title, path }]),
        ...extra,
      ]}
    />
  );
}
