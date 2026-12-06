"""Verifies a Cloudflare Access JWT (the `Cf-Access-Jwt-Assertion` header).

Pure Python plus `cryptography`, so it runs with plain `python3 -m unittest` and inside Odoo.
Access signs with RS256; the public keys are the JWKS at
`https://<team>.cloudflareaccess.com/cdn-cgi/access/certs`.
"""

import base64
import json
import time

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import padding, rsa

LEEWAY = 60  # seconds of clock skew allowed on exp and nbf


class AccessError(Exception):
    """The token is missing, malformed, unsigned by Access, or not for this app."""


def _b64(part):
    return base64.urlsafe_b64decode(part + "=" * (-len(part) % 4))


def _int(part):
    return int.from_bytes(_b64(part), "big")


def public_keys(jwks):
    """`{kid: RSAPublicKey}` from a JWKS document."""
    keys = {}
    for k in jwks.get("keys", []):
        if k.get("kty") == "RSA" and k.get("kid") and k.get("n") and k.get("e"):
            keys[k["kid"]] = rsa.RSAPublicNumbers(_int(k["e"]), _int(k["n"])).public_key()
    return keys


def verify(token, keys, team_domain, audience, now=None):
    """Claims of a valid token for `audience`, issued by `https://<team_domain>`. Raises AccessError."""
    if not token or not team_domain or not audience:
        raise AccessError("not configured or no token")
    parts = token.split(".")
    if len(parts) != 3:
        raise AccessError("malformed token")
    try:
        header = json.loads(_b64(parts[0]))
        claims = json.loads(_b64(parts[1]))
        signature = _b64(parts[2])
    except (ValueError, TypeError) as exc:
        raise AccessError("malformed token") from exc
    if header.get("alg") != "RS256":
        raise AccessError("unexpected algorithm")
    key = keys.get(header.get("kid"))
    if key is None:
        raise AccessError("unknown key")
    try:
        key.verify(signature, f"{parts[0]}.{parts[1]}".encode(), padding.PKCS1v15(), hashes.SHA256())
    except InvalidSignature as exc:
        raise AccessError("bad signature") from exc
    now = time.time() if now is None else now
    if claims.get("iss") != f"https://{team_domain}":
        raise AccessError("wrong issuer")
    aud = claims.get("aud")
    if audience not in (aud if isinstance(aud, list) else [aud]):
        raise AccessError("wrong audience")
    if not isinstance(claims.get("exp"), (int, float)) or claims["exp"] + LEEWAY < now:
        raise AccessError("expired")
    if isinstance(claims.get("nbf"), (int, float)) and claims["nbf"] - LEEWAY > now:
        raise AccessError("not yet valid")
    if not claims.get("email"):
        raise AccessError("no email")
    return claims
