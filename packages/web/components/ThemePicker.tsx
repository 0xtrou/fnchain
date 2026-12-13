"use client";

import { useEffect, useState } from "react";

type Mode = "light" | "dark" | "system";

function apply(mode: Mode) {
  try {
    if (mode === "system") localStorage.removeItem("fnchain-theme");
    else localStorage.setItem("fnchain-theme", mode);
  } catch {
    // storage can be blocked; the choice then lasts for this page only
  }
  const resolved = mode === "system" ? (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light") : mode;
  document.documentElement.dataset.theme = resolved;
}

export function ThemePicker() {
  const [mode, setMode] = useState<Mode>("system");
  useEffect(() => {
    try {
      const v = localStorage.getItem("fnchain-theme");
      // Reading browser storage after mount, so the server and first client render agree.
      setMode(v === "light" || v === "dark" ? v : "system"); // eslint-disable-line react-hooks/set-state-in-effect
    } catch {
      setMode("system");
    }
  }, []);
  return (
    <div className="seg-l" role="radiogroup" aria-label="Theme">
      {(["light", "dark", "system"] as const).map((m) => (
        <button key={m} type="button" role="radio" aria-checked={mode === m} onClick={() => { setMode(m); apply(m); }}>
          {m[0]!.toUpperCase() + m.slice(1)}
        </button>
      ))}
    </div>
  );
}
