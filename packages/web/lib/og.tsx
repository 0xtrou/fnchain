// Open Graph and Twitter images, drawn with next/og (ImageResponse). 1200x630, Geist from the geist package,
// the Snapfzz mark from the design system. The route files next to each page call renderOg at build time,
// so a request never draws an image.
import { ImageResponse } from "next/og";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { getCloudflareContext } from "@opennextjs/cloudflare";

export const OG_SIZE = { width: 1200, height: 630 } as const;

const FONTS = ["Geist-Regular.ttf", "Geist-Medium.ttf", "Geist-SemiBold.ttf", "GeistMono-Medium.ttf"] as const;
const MARK = "snapfzz-api.svg";

export type Assets = { regular: ArrayBuffer; medium: ArrayBuffer; semibold: ArrayBuffer; mono: ArrayBuffer; markUri: string };
let assets: Promise<Assets> | null = null;

/** The build and `next dev` read public/brand (filled by scripts/sync-brand.ts) from disk. */
async function fromDisk(file: string): Promise<ArrayBuffer> {
  const dir = path.join(process.cwd(), "public/brand");
  const buf = await readFile(path.join(dir, file === MARK ? MARK : `og/${file}`));
  return buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength) as ArrayBuffer;
}

/** On the Worker there is no disk: the same files come from the static assets binding. */
async function fromAssets(file: string): Promise<ArrayBuffer> {
  const { env } = await getCloudflareContext({ async: true });
  const res = await env.ASSETS.fetch(new URL(`/brand/${file === MARK ? MARK : `og/${file}`}`, "https://assets.local"));
  if (!res.ok) throw new Error(`og asset ${file}: ${res.status}`);
  return res.arrayBuffer();
}

async function read(file: string): Promise<ArrayBuffer> {
  try {
    return await fromDisk(file);
  } catch {
    return fromAssets(file);
  }
}

/**
 * Fonts and the mark, read on the first render. Never at import: a page's metadata imports the image
 * route for its size and alt.
 */
export function loadAssets(): Promise<Assets> {
  const loaded = assets ?? Promise.all([read(FONTS[0]), read(FONTS[1]), read(FONTS[2]), read(FONTS[3]), read(MARK)]).then(
    ([regular, medium, semibold, mono, mark]) => ({
      regular,
      medium,
      semibold,
      mono,
      markUri: `data:image/svg+xml;base64,${Buffer.from(mark).toString("base64")}`,
    }),
  );
  assets = loaded;
  return loaded;
}

export type OgStat = { value: string; label: string };

export type OgCard = {
  /** Small orange label above the title: a category, "API reference", a product area. */
  eyebrow?: string;
  title: string;
  subtitle?: string;
  /** Right side of the footer: a date, a route, a count. */
  meta?: string;
  /** Row of small tags under the subtitle. */
  chips?: string[];
  /** Row of big numbers with a label, from the catalog or the pricing config. Up to four. */
  stats?: OgStat[];
  /** Set the title in Geist Mono, for API ids. */
  monoTitle?: boolean;
};

function titleSize(card: OgCard): number {
  const n = card.title.length;
  if (card.monoTitle) return n > 26 ? 56 : 68;
  if (n <= 36) return 80;
  if (n <= 60) return 68;
  if (n <= 90) return 56;
  return 48;
}

export async function renderOg(card: OgCard): Promise<ImageResponse> {
  const { regular, medium, semibold, mono, markUri } = await loadAssets();
  const fontSize = titleSize(card);
  return new ImageResponse(
    (
      <div
        style={{
          width: "100%",
          height: "100%",
          display: "flex",
          flexDirection: "column",
          justifyContent: "space-between",
          padding: "56px 72px",
          background: "#0a0a0a",
          backgroundImage: "radial-gradient(circle at 92% -8%, rgba(255, 153, 0, 0.22) 0%, rgba(255, 153, 0, 0) 46%)",
          color: "#fafafa",
          fontFamily: "Geist",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 16 }}>
          {/* eslint-disable-next-line @next/next/no-img-element -- ImageResponse draws plain elements, not Next images */}
          <img src={markUri} width={56} height={56} alt="" />
          <div style={{ display: "flex", fontSize: 32, fontWeight: 600, letterSpacing: "-0.02em" }}>Snapfzz</div>
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 22 }}>
          {card.eyebrow && (
            <div style={{ display: "flex", fontSize: 24, fontWeight: 500, color: "#ff9900", letterSpacing: "0.04em", textTransform: "uppercase" }}>
              {card.eyebrow}
            </div>
          )}
          <div
            style={{
              display: "flex",
              fontSize,
              lineHeight: 1.08,
              fontWeight: 600,
              letterSpacing: card.monoTitle ? "-0.02em" : "-0.035em",
              fontFamily: card.monoTitle ? "Geist Mono" : "Geist",
              maxWidth: 1040,
              wordBreak: "break-word",
            }}
          >
            {card.title}
          </div>
          {card.subtitle && (
            <div style={{ display: "flex", fontSize: 30, lineHeight: 1.35, color: "#a1a1a1", maxWidth: 940 }}>{card.subtitle}</div>
          )}
          {card.stats && card.stats.length > 0 && (
            <div style={{ display: "flex", gap: 40, marginTop: 10 }}>
              {card.stats.slice(0, 4).map((st) => (
                <div key={st.label} style={{ display: "flex", flexDirection: "column", gap: 2 }}>
                  <div style={{ display: "flex", fontSize: 52, fontWeight: 600, letterSpacing: "-0.03em", color: "#ff9900" }}>{st.value}</div>
                  <div style={{ display: "flex", fontSize: 22, color: "#a1a1a1" }}>{st.label}</div>
                </div>
              ))}
            </div>
          )}
          {card.chips && card.chips.length > 0 && (
            <div style={{ display: "flex", gap: 12, flexWrap: "wrap", marginTop: 6 }}>
              {card.chips.map((c) => (
                <div
                  key={c}
                  style={{
                    display: "flex",
                    fontSize: 22,
                    fontWeight: 500,
                    color: "#d4d4d4",
                    border: "1px solid #363636",
                    borderRadius: 999,
                    padding: "6px 18px",
                    background: "#111111",
                  }}
                >
                  {c}
                </div>
              ))}
            </div>
          )}
        </div>

        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            borderTop: "1px solid #232323",
            paddingTop: 22,
            fontSize: 24,
            color: "#8f8f8f",
          }}
        >
          <div style={{ display: "flex" }}>snapfzz.com</div>
          <div style={{ display: "flex" }}>{card.meta ?? ""}</div>
        </div>
      </div>
    ),
    { ...OG_SIZE, fonts: ogFonts({ regular, medium, semibold, mono }) },
  );
}

/** The Geist faces every card uses. */
export function ogFonts(a: Pick<Assets, "regular" | "medium" | "semibold" | "mono">) {
  return [
    { name: "Geist", data: a.regular, weight: 400 as const, style: "normal" as const },
    { name: "Geist", data: a.medium, weight: 500 as const, style: "normal" as const },
    { name: "Geist", data: a.semibold, weight: 600 as const, style: "normal" as const },
    { name: "Geist Mono", data: a.mono, weight: 600 as const, style: "normal" as const },
  ];
}
