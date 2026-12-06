"use client";

import dynamic from "next/dynamic";
import { useEffect, useState } from "react";
import type { OpenApiDoc } from "@/lib/openapi";
import "@scalar/api-reference-react/style.css";
import "@/app/styles/scalar.css";

// Client only: keeps Scalar out of the server bundle that runs on Workers.
const ApiReferenceReact = dynamic(() => import("@scalar/api-reference-react").then((m) => m.ApiReferenceReact), {
  ssr: false,
  loading: () => <div className="playground-loading muted">Loading the playground…</div>,
});

function useSiteTheme(): "light" | "dark" {
  const [theme, setTheme] = useState<"light" | "dark">("light");
  useEffect(() => {
    const root = document.documentElement;
    const read = () => setTheme(root.dataset.theme === "dark" ? "dark" : "light");
    read();
    const watch = new MutationObserver(read);
    watch.observe(root, { attributes: true, attributeFilter: ["data-theme"] });
    return () => watch.disconnect();
  }, []);
  return theme;
}

/** Scalar reference and "Test request" playground for one API, styled from the site's tokens (scalar.css). */
export function ApiPlayground({ spec }: { spec: OpenApiDoc }) {
  const theme = useSiteTheme();
  return (
    <div className="snapfzz-scalar">
      <ApiReferenceReact
        key={theme}
        configuration={{
          content: spec,
          theme: "none",
          layout: "modern",
          withDefaultFonts: false,
          forceDarkModeState: theme,
          hideDarkModeToggle: true,
          showSidebar: false,
          hideSearch: true,
          hideModels: true,
          documentDownloadType: "none",
          showDeveloperTools: "never",
          telemetry: false,
          persistAuth: true,
          agent: { disabled: true },
          mcp: { disabled: true },
          defaultHttpClient: { targetKey: "shell", clientKey: "curl" },
          hiddenClients: { c: true, clojure: true, csharp: true, dart: true, http: true, java: true, kotlin: true, objc: true, ocaml: true, php: true, powershell: true, r: true, ruby: true, swift: true, fsharp: true },
        }}
      />
    </div>
  );
}
