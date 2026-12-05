/** @odoo-module **/

import { patch } from "@web/core/utils/patch";
import { WebClient } from "@web/webclient/webclient";

const TITLE = "Gumpbox Admin";
const FAVICON = "/gumpbox_theme/static/src/img/gumpbox-api-32.png";
const TOUCH_ICON = "/gumpbox_theme/static/src/img/gumpbox-api-180.png";

patch(WebClient.prototype, {
    setup() {
        super.setup(...arguments);
        this.title.setParts({ zopenerp: TITLE });
        for (const link of document.querySelectorAll("link[rel*='icon']")) {
            link.href = link.rel.includes("apple") ? TOUCH_ICON : FAVICON;
        }
    },
});
