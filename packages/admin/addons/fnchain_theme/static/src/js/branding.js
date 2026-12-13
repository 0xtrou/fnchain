/** @odoo-module **/

import { patch } from "@web/core/utils/patch";
import { WebClient } from "@web/webclient/webclient";

const TITLE = "Fnchain Admin";
const FAVICON = "/fnchain_theme/static/src/img/fnchain-32.png?v=2";
const TOUCH_ICON = "/fnchain_theme/static/src/img/fnchain-180.png?v=2";

patch(WebClient.prototype, {
    setup() {
        super.setup(...arguments);
        this.title.setParts({ zopenerp: TITLE });
        for (const link of document.querySelectorAll("link[rel*='icon']")) {
            link.href = link.rel.includes("apple") ? TOUCH_ICON : FAVICON;
        }
    },
});
