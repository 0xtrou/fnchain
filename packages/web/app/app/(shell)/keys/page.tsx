import type { Metadata } from "next";
import { KeysManager } from "@/components/KeysManager";
import { withSession } from "@/lib/api";

export const metadata: Metadata = { title: "API keys" };

export default async function KeysPage() {
  const { keys } = await withSession((api, t) => api.listKeys(t), "/app/keys");
  return (
    <>
      <div className="page-head"><h1>API keys</h1></div>
      <KeysManager keys={keys} />
    </>
  );
}
