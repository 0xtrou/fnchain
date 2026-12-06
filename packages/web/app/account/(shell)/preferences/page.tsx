import type { Metadata } from "next";
import { ThemePicker } from "@/components/ThemePicker";

export const metadata: Metadata = { title: "Preferences" };

export default function PreferencesPage() {
  return (
    <>
      <div className="page-head"><div><h1>Preferences</h1></div></div>
      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <div>
          <h2 style={{ fontSize: 16 }}>Appearance</h2>
          <p className="muted" style={{ fontSize: 14 }}>Light, dark, or follow your system. Saved in this browser.</p>
        </div>
        <ThemePicker />
      </section>
    </>
  );
}
