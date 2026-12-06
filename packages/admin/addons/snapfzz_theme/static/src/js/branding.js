/** @odoo-module **/

import { patch } from "@web/core/utils/patch";
import { WebClient } from "@web/webclient/webclient";

const TITLE = "Snapfzz Admin";
const FAVICON = "/snapfzz_theme/static/src/img/snapfzz-api-32.png?v=2";
const TOUCH_ICON = "/snapfzz_theme/static/src/img/snapfzz-api-180.png?v=2";

patch(WebClient.prototype, {
    setup() {
        super.setup(...arguments);
        this.title.setParts({ zopenerp: TITLE });
        for (const link of document.querySelectorAll("link[rel*='icon']")) {
            link.href = link.rel.includes("apple") ? TOUCH_ICON : FAVICON;
        }
    },
});
