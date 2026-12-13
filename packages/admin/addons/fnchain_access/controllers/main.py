"""Signs a person into Odoo from the Cloudflare Access login they already did (DEC-053).

Odoo sits behind Access. When `/web/login` is opened without an Odoo session, the Access JWT
is verified against the team's public keys and the app audience, and the internal user whose
login or email equals the token's email is signed in. Anything else falls back to the normal form.
"""

import logging
import time

import requests

from odoo import http
from odoo.addons.web.controllers.home import Home
from odoo.addons.web.controllers.utils import ensure_db
from odoo.http import request

from ..lib import access_jwt

_logger = logging.getLogger(__name__)
_JWKS = {"keys": {}, "at": 0.0, "team": ""}
_JWKS_TTL = 3600


def _keys(team):
    if _JWKS["team"] != team or time.time() - _JWKS["at"] > _JWKS_TTL or not _JWKS["keys"]:
        res = requests.get(f"https://{team}/cdn-cgi/access/certs", timeout=5)
        res.raise_for_status()
        _JWKS.update(keys=access_jwt.public_keys(res.json()), at=time.time(), team=team)
    return _JWKS["keys"]


def _access_user():
    token = request.httprequest.headers.get("Cf-Access-Jwt-Assertion", "")
    if not token:
        return None
    params = request.env["ir.config_parameter"].sudo()
    team = (params.get_param("fnchain.access_team_domain") or "").strip()
    aud = (params.get_param("fnchain.access_aud") or "").strip()
    if not team or not aud:
        return None
    try:
        claims = access_jwt.verify(token, _keys(team), team, aud)
    except (access_jwt.AccessError, requests.RequestException, ValueError) as exc:
        _logger.warning("fnchain_access: Access token refused: %s", exc)
        return None
    email = claims["email"].strip().lower()
    users = request.env["res.users"].sudo().search(
        ["&", ("share", "=", False), "|", ("login", "=ilike", email), ("email", "=ilike", email)], limit=2
    )
    if len(users) != 1:
        _logger.warning("fnchain_access: %s internal users match the Access email", len(users))
        return None
    return users


class AccessHome(Home):
    @http.route()
    def web_login(self, redirect=None, **kw):
        ensure_db()
        if request.httprequest.method == "GET" and not request.session.uid:
            user = _access_user()
            if user:
                request.session["pre_login"] = user.login
                request.session["pre_uid"] = user.id
                request.session.finalize(request.env)
                request.update_env(user=user.id)
                _logger.info("fnchain_access: signed in user %s through Cloudflare Access", user.id)
                return request.redirect(self._login_redirect(user.id, redirect=redirect))
        return super().web_login(redirect=redirect, **kw)
