"""Worker secrets through the Cloudflare API (ADR-035, MEM-032). Pure Python: no Odoo import.

Cloudflare returns secret names only, never values. Adding or removing a secret creates a new
version of the Worker. The token needs the account permission Workers Scripts Write.
"""

import re
from urllib.parse import quote

API = "https://api.cloudflare.com/client/v4"
TIMEOUT = 30
ACCOUNT = re.compile(r"^[0-9a-f]{32}$")


class CloudflareError(RuntimeError):
    """A failed call. The message holds Cloudflare's error text, never a secret value."""


def _default_request(method, url, **kwargs):
    import requests  # imported here so the pure tests run without it

    return requests.request(method, url, **kwargs)


class Client:
    def __init__(self, token, account_id, request=None, timeout=TIMEOUT):
        if not token:
            raise CloudflareError("Set a Cloudflare API token.")
        if not ACCOUNT.match(account_id or ""):
            raise CloudflareError("The Cloudflare account ID is 32 lowercase hex characters.")
        self._headers = {"Authorization": f"Bearer {token}"}
        self._base = f"{API}/accounts/{account_id}/workers/scripts"
        self._request = request or _default_request
        self._timeout = timeout

    def _call(self, method, path, body=None):
        try:
            res = self._request(method, f"{self._base}{path}", headers=self._headers, json=body, timeout=self._timeout)
        except Exception as exc:  # network errors from requests; the URL holds no secret
            raise CloudflareError(f"Cloudflare could not be reached: {type(exc).__name__}") from None
        try:
            data = res.json()
        except ValueError:
            raise CloudflareError(f"Cloudflare answered {res.status_code} without JSON.") from None
        if res.status_code >= 400 or not data.get("success"):
            errors = data.get("errors") or []
            msg = "; ".join(str(e.get("message", "")) for e in errors if isinstance(e, dict)) or f"HTTP {res.status_code}"
            raise CloudflareError(f"Cloudflare refused the request: {msg}")
        return data.get("result")

    def scripts(self):
        """Names of the Workers in the account."""
        return sorted(s["id"] for s in self._call("GET", "") or [])

    def secret_names(self, script):
        """Secret names bound to one Worker."""
        return sorted(s["name"] for s in self._call("GET", f"/{quote(script, safe='')}/secrets") or [])

    def put_secret(self, script, name, value):
        """Add or replace one secret. The value goes in the body only."""
        self._call("PUT", f"/{quote(script, safe='')}/secrets", {"name": name, "text": value, "type": "secret_text"})

    def delete_secret(self, script, name):
        self._call("DELETE", f"/{quote(script, safe='')}/secrets/{quote(name, safe='')}")
