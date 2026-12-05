// Open Graph and Twitter images, drawn with next/og (ImageResponse). 1200x630, Geist from the geist package,
// the Snapfzz mark from the design system. The route files next to each page call renderOg at build time,
// so a request never draws an image.
import { ImageResponse } from "next/og";
import { readFile } from "node:fs/promises";
import path from "node:path";

export const OG_SIZE = { width: 1200, height: 630 } as const;

const fontDir = path.join(process.cwd(), "node_modules/geist/dist/fonts");
const font = (file: string) => readFile(path.join(fontDir, file));

type Assets = { regular: Buffer; medium: Buffer; semibold: Buffer; mono: Buffer; markUri: string };
let assets: Promise<Assets> | null = null;

/**
 * Fonts and the mark, read on the first render. Never at import: a page's metadata imports the image
 * route for its size and alt, and a page rendered on the Worker has no node_modules to read.
 */
function loadAssets(): Promise<Assets> {
  assets ??= Promise.all([
    font("geist-sans/Geist-Regular.ttf"),
    font("geist-sans/Geist-Medium.ttf"),
    font("geist-sans/Geist-SemiBold.ttf"),
    font("geist-mono/GeistMono-Medium.ttf"),
    readFile(path.join(process.cwd(), "../design-system/brand/snapfzz-api.svg")),
  ]).then(([regular, medium, semibold, mono, mark]) => ({
    regular,
    medium,
    semibold,
    mono,
    markUri: `data:image/svg+xml;base64,${mark.toString("base64")}`,
  }));
  return assets;
}

export type OgCard = {
  /** Small orange label above the title: a category, "API reference", a product area. */
  eyebrow?: string;
  title: string;
  subtitle?: string;
  /** Right side of the footer: a date, a route, a count. */
  meta?: string;
  /** Row of small tags under the subtitle. */
  chips?: string[];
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
    {
      ...OG_SIZE,
      fonts: [
        { name: "Geist", data: regular, weight: 400, style: "normal" },
        { name: "Geist", data: medium, weight: 500, style: "normal" },
        { name: "Geist", data: semibold, weight: 600, style: "normal" },
        { name: "Geist Mono", data: mono, weight: 600, style: "normal" },
      ],
    },
  );
}
