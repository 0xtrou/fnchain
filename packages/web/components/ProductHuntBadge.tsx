/** The Product Hunt badge for the Snapfzz launch (post 1345857), in the light or dark variant of the site theme. */
const POST_ID = "1345857";
const HREF = "https://www.producthunt.com/posts/snapfzz?embed=true&utm_source=badge-featured&utm_medium=badge&utm_campaign=snapfzz";
const src = (theme: "light" | "dark") => `https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=${POST_ID}&theme=${theme}`;

export function ProductHuntBadge() {
  return (
    <a className="ph-badge" href={HREF} target="_blank" rel="noopener noreferrer" aria-label="Snapfzz on Product Hunt">
      {/* eslint-disable-next-line @next/next/no-img-element -- remote SVG badge from Product Hunt; next/image adds nothing here */}
      <img className="ph-light" src={src("light")} alt="Snapfzz on Product Hunt" width={250} height={54} />
      {/* eslint-disable-next-line @next/next/no-img-element -- same badge, dark variant */}
      <img className="ph-dark" src={src("dark")} alt="" aria-hidden="true" width={250} height={54} />
    </a>
  );
}
