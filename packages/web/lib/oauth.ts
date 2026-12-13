// Scopes an MCP app can ask for. The auth Worker owns the real list; these are the labels the UI shows.
import type { OAuthClientInfo } from "./api/types";

export const OAUTH_SCOPES: OAuthClientInfo["scopes"] = [
  { id: "apis", label: "Search and call APIs", description: "Find APIs and call them with your credits." },
  { id: "usage", label: "See usage and balance", description: "Read your calls, credits left and plan." },
  { id: "pay_links", label: "Create payment links", description: "Ask you to pay when credits run low. Payment always happens on your page." },
  { id: "console", label: "Manage your account from the Fnchain CLI", description: "Read keys, usage, logs and billing. New keys, plan changes and other sensitive changes still need your approval on this site." },
];
