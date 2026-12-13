// Sidebar links of the console and the account pages. Account pages open from the account bar (SideNav). Shared by the layouts and their loading skeletons.
import type { NavGroup, NavItem } from "@/components/SideNav";
import { BILLING_ENABLED, STATUS_URL } from "@/lib/site";

export const consoleGroups: NavGroup[] = [
  { items: [{ href: "/app", label: "Overview", icon: "overview", exact: true }] },
  {
    label: "Build",
    items: [
      { href: "/app/keys", label: "API keys", icon: "key" },
      { href: "/app/connections", label: "Connected apps", icon: "apps" },
      { href: "/app/approvals", label: "Approvals", icon: "shield" },
      { href: "/app/usage", label: "Usage", icon: "usage" },
      { href: "/app/logs", label: "Logs", icon: "book" },
      { href: "/app/feedback", label: "Feedback", icon: "feedback" },
    ],
  },
  // Billing pages exist only on a deployment with billing on (ADR-054).
  ...(BILLING_ENABLED
    ? [
        {
          label: "Billing",
          items: [
            { href: "/app/billing", label: "Plan and credits", icon: "card" },
            { href: "/app/benefits", label: "Perks", icon: "perks" },
            { href: "/app/draws", label: "Draws", icon: "draws" },
            { href: "/jackpot", label: "Free jackpot", icon: "jackpot" },
          ],
        },
      ]
    : []) as NavGroup[],
  {
    label: "Resources",
    items: [
      { href: "/docs", label: "Docs", icon: "book" },
      ...(STATUS_URL ? [{ href: STATUS_URL, label: "Status", icon: "status", external: true } satisfies NavItem] : []),
    ],
  },
];

export const accountGroups: NavGroup[] = [
  { items: [{ href: "/app", label: "Back to console", icon: "back" }] },
  {
    label: "Account",
    items: [
      { href: "/account", label: "Profile", icon: "user", exact: true },
      { href: "/account/security", label: "Security", icon: "shield" },
      { href: "/account/preferences", label: "Preferences", icon: "sliders" },
    ],
  },
];
