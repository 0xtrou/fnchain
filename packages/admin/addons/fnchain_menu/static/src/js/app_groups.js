/** @odoo-module **/

// Groups for the app switcher. An app joins the group of the module in its
// xmlid; apps from other modules go to "More". Order inside a group keeps
// Odoo's menu sequence.

export const APP_GROUPS = [
    { key: "fnchain", label: "Fnchain", modules: [] },
    { key: "customers", label: "Customers", modules: ["crm", "sale", "contacts", "mass_mailing"] },
    { key: "finance", label: "Finance", modules: ["account", "spreadsheet_dashboard"] },
    { key: "workspace", label: "Workspace", modules: ["calendar", "project", "documents"] },
    { key: "system", label: "System", modules: ["base"] },
];

const MORE = { key: "more", label: "More" };

function groupKey(app) {
    const module = (app.xmlid || "").split(".")[0];
    if (module.startsWith("fnchain_")) {
        return "fnchain";
    }
    const group = APP_GROUPS.find((g) => g.modules.includes(module));
    return group ? group.key : MORE.key;
}

export function groupApps(apps) {
    const groups = [...APP_GROUPS, MORE].map((g) => ({ key: g.key, label: g.label, apps: [] }));
    for (const app of apps) {
        groups.find((g) => g.key === groupKey(app)).apps.push(app);
    }
    return groups.filter((g) => g.apps.length);
}
