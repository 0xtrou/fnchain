import type { MetadataRoute } from "next";
import { SITE_DESCRIPTION } from "@/lib/seo/metadata";

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "Snapfzz",
    short_name: "Snapfzz",
    description: SITE_DESCRIPTION,
    start_url: "/",
    display: "standalone",
    background_color: "#ffffff",
    theme_color: "#0a0a0a",
    icons: [
      { src: "/brand/snapfzz-api-192.png", sizes: "192x192", type: "image/png" },
      { src: "/brand/snapfzz-api-512.png", sizes: "512x512", type: "image/png" },
    ],
  };
}
