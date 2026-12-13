/** @odoo-module **/

import { registry } from "@web/core/registry";
import { patch } from "@web/core/utils/patch";
import { NavBar } from "@web/webclient/navbar/navbar";
import { groupApps } from "./app_groups";

// No chat: the messaging icon (chats and inbox) leaves the navbar.
registry.category("systray").remove("mail.messaging_menu");

patch(NavBar.prototype, {
    get appGroups() {
        return groupApps(this.menuService.getApps());
    },
});
