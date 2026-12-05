import { posts } from "@/lib/blog";
import { renderOg } from "@/lib/og";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz blog";

export default function Image() {
  return renderOg({ eyebrow: "Blog", title: "Notes on building blockchain APIs", subtitle: `${posts.length} posts: product news, engineering notes and guides.`, meta: "snapfzz.com/blog" });
}
