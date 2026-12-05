// Official marks of sign-in providers and agent apps, served from /brand/providers (see the design-system README).
// Black marks get the mono-logo class so they turn white in dark mode.
const MONO = new Set(["apple", "x", "passkey", "goose"]);

export function ProviderLogo({ id, size = 20 }: { id: string; size?: number }) {
  return (
    // eslint-disable-next-line @next/next/no-img-element -- small static SVG; next/image adds nothing here
    <img src={`/brand/providers/${id}.svg`} alt="" width={size} height={size} className={MONO.has(id) ? "mono-logo" : undefined} />
  );
}
