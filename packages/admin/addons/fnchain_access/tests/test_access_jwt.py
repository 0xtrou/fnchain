"""Pure tests for the Access JWT check. They run with plain `python3 -m unittest` and inside Odoo."""

import base64
import importlib.util
import json
import pathlib
import unittest

from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import padding, rsa

_spec = importlib.util.spec_from_file_location(
    "fnchain_access_jwt", pathlib.Path(__file__).resolve().parent.parent / "lib" / "access_jwt.py"
)
access_jwt = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(access_jwt)

TEAM = "team.cloudflareaccess.com"
AUD = "aud-console"
NOW = 1_800_000_000


def _b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def _num(n):
    return _b64(n.to_bytes((n.bit_length() + 7) // 8, "big"))


KEY = rsa.generate_private_key(public_exponent=65537, key_size=2048)
OTHER = rsa.generate_private_key(public_exponent=65537, key_size=2048)
PUB = KEY.public_key().public_numbers()
JWKS = {"keys": [{"kty": "RSA", "kid": "k1", "alg": "RS256", "n": _num(PUB.n), "e": _num(PUB.e)}]}
KEYS = access_jwt.public_keys(JWKS)


def token(claims=None, kid="k1", alg="RS256", signer=KEY):
    body = {"iss": f"https://{TEAM}", "aud": [AUD], "email": "hello@mail.localhost", "exp": NOW + 600, "nbf": NOW - 10}
    body.update(claims or {})
    head = _b64(json.dumps({"alg": alg, "kid": kid}).encode())
    payload = _b64(json.dumps(body).encode())
    sig = signer.sign(f"{head}.{payload}".encode(), padding.PKCS1v15(), hashes.SHA256())
    return f"{head}.{payload}.{_b64(sig)}"


class AccessJwtTest(unittest.TestCase):
    def ok(self, tok):
        return access_jwt.verify(tok, KEYS, TEAM, AUD, now=NOW)

    def refused(self, tok, team=TEAM, aud=AUD):
        with self.assertRaises(access_jwt.AccessError):
            access_jwt.verify(tok, KEYS, team, aud, now=NOW)

    def test_valid_token_gives_the_email(self):
        self.assertEqual(self.ok(token())["email"], "hello@mail.localhost")

    def test_audience_as_a_string(self):
        self.assertEqual(self.ok(token({"aud": AUD}))["email"], "hello@mail.localhost")

    def test_signed_by_another_key(self):
        self.refused(token(signer=OTHER))

    def test_unknown_kid(self):
        self.refused(token(kid="k2"))

    def test_alg_none_or_hs256(self):
        self.refused(token(alg="none"))
        self.refused(token(alg="HS256"))

    def test_tampered_payload(self):
        head, _, sig = token().split(".")
        forged = _b64(json.dumps({"iss": f"https://{TEAM}", "aud": [AUD], "email": "x@evil.test", "exp": NOW + 600}).encode())
        self.refused(f"{head}.{forged}.{sig}")

    def test_wrong_issuer_or_audience(self):
        self.refused(token({"iss": "https://other.cloudflareaccess.com"}))
        self.refused(token({"aud": ["another-app"]}))

    def test_expired_and_not_yet_valid(self):
        self.refused(token({"exp": NOW - access_jwt.LEEWAY - 1}))
        self.refused(token({"nbf": NOW + access_jwt.LEEWAY + 1}))

    def test_no_email(self):
        self.refused(token({"email": ""}))

    def test_not_configured_or_malformed(self):
        self.refused(token(), team="")
        self.refused(token(), aud="")
        self.refused("")
        self.refused("a.b")
        self.refused("!!.!!.!!")


if __name__ == "__main__":
    unittest.main()
