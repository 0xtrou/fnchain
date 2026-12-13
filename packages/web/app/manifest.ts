import type { MetadataRoute } from "next";
import { SITE_DESCRIPTION } from "@/lib/seo/metadata";

export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "Fnchain",
    short_name: "Fnchain",
    description: SITE_DESCRIPTION,
    start_url: "/",
    display: "standalone",
    background_color: "#ffffff",
    theme_color: "#0a0a0a",
    icons: [
      { src: "/brand/fnchain-192.png", sizes: "192x192", type: "image/png" },
      { src: "/brand/fnchain-512.png", sizes: "512x512", type: "image/png" },
    ],
  };
}
