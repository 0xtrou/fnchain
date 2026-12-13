import hashlib
import hmac
import json

from odoo import http
from odoo.http import request


class FnchainWebhook(http.Controller):
    """Receives signed events from the platform (console-api.md section 8)."""

    @http.route("/fnchain/webhook", type="http", auth="public", methods=["POST"], csrf=False)
    def receive(self, **_kwargs):
        raw = request.httprequest.get_data()
        secret = request.env["ir.config_parameter"].sudo().get_param("fnchain.webhook_secret") or ""
        given = request.httprequest.headers.get("X-Fnchain-Signature", "")
        expected = "sha256=" + hmac.new(secret.encode(), raw, hashlib.sha256).hexdigest()
        if not secret or not hmac.compare_digest(given.encode(), expected.encode()):
            return request.make_json_response({"error": "invalid_signature"}, status=401)
        try:
            event = json.loads(raw)
            applied = request.env["fnchain.account"].sudo().handle_event(event)
        except (ValueError, KeyError):
            return request.make_json_response({"error": "invalid_event"}, status=400)
        return request.make_json_response({"ok": True, "applied": bool(applied)})
