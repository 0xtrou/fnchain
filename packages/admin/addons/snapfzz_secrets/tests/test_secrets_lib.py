"""Pure tests for the policy and the Cloudflare client. They run with plain `python3 -m unittest` and inside Odoo."""

import importlib.util
import json
import pathlib
import unittest

_root = pathlib.Path(__file__).resolve().parent.parent


def _load(name):
    spec = importlib.util.spec_from_file_location(f"snapfzz_secrets_{name}", _root / "lib" / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


policy = _load("policy")
cloudflare = _load("cloudflare")
MANIFEST = policy.load(json.loads((_root / "data" / "workers.json").read_text(encoding="utf-8")))
ACCOUNT = "0" * 32


class Res:
    def __init__(self, status, body):
        self.status_code = status
        self._body = body

    def json(self):
        if self._body is None:
            raise ValueError("no json")
        return self._body


class Recorder:
    def __init__(self, *responses):
        self.calls = []
        self.responses = list(responses)

    def __call__(self, method, url, **kwargs):
        self.calls.append((method, url, kwargs))
        return self.responses.pop(0)


class TestPolicy(unittest.TestCase):
    def test_shared_secret_targets_every_worker_that_lists_it(self):
        workers = policy.targets(MANIFEST, "SNAPFZZ_ADMIN_TOKEN")
        self.assertEqual(workers, ["snapfzz-billing-billing", "snapfzz-feedback-feedback", "snapfzz-security-security"])
        self.assertIn("snapfzz-web-web", policy.targets(MANIFEST, "SECURITY_INGEST_SECRET"))

    def test_admin_token_also_updates_odoo(self):
        _, param = policy.plan(MANIFEST, "SNAPFZZ_ADMIN_TOKEN", "x" * 43, True, [])
        self.assertEqual(param, "snapfzz.admin_token")
        _, param = policy.plan(MANIFEST, "ODOO_WEBHOOK_SECRET", "x" * 43, True, [])
        self.assertEqual(param, "snapfzz.webhook_secret")

    def test_key_pepper_is_locked_once_set(self):
        with self.assertRaises(policy.PolicyError):
            policy.plan(MANIFEST, "KEY_PEPPER", "x" * 43, True, ["snapfzz-gateway-gateway"])
        workers, _ = policy.plan(MANIFEST, "KEY_PEPPER", "x" * 43, True, [])
        self.assertIn("snapfzz-identity-auth", workers)

    def test_provider_secrets_are_never_generated(self):
        with self.assertRaises(policy.PolicyError):
            policy.plan(MANIFEST, "GOOGLE_CLIENT_SECRET", "x", True, [])
        workers, param = policy.plan(MANIFEST, "GOOGLE_CLIENT_SECRET", "value", False, [])
        self.assertEqual(workers, ["snapfzz-identity-auth"])
        self.assertIsNone(param)

    def test_rejects_unknown_names_and_empty_values(self):
        for name in ["", "lower", "NOT_USED_ANYWHERE"]:
            with self.assertRaises(policy.PolicyError):
                policy.plan(MANIFEST, name, "v", False, [])
        with self.assertRaises(policy.PolicyError):
            policy.plan(MANIFEST, "INTERNAL_SECRET", "", False, [])

    def test_generated_value_shape_and_clean(self):
        a, b = policy.generate(), policy.generate()
        self.assertNotEqual(a, b)
        self.assertEqual(len(a), 43)
        self.assertEqual(policy.clean("  -----BEGIN\nkey\n-----END\n"), "-----BEGIN\nkey\n-----END")

    def test_every_platform_name_is_known(self):
        names = set(policy.names(MANIFEST))
        self.assertTrue(policy.PLATFORM <= names)


class TestCloudflare(unittest.TestCase):
    def test_put_sends_value_in_body_only(self):
        rec = Recorder(Res(200, {"success": True, "result": {"name": "A", "type": "secret_text"}}))
        cloudflare.Client("tok", ACCOUNT, request=rec).put_secret("snapfzz-a b", "A", "s3cret")
        method, url, kw = rec.calls[0]
        self.assertEqual(method, "PUT")
        self.assertTrue(url.endswith(f"/accounts/{ACCOUNT}/workers/scripts/snapfzz-a%20b/secrets"))
        self.assertNotIn("s3cret", url)
        self.assertEqual(kw["json"], {"name": "A", "text": "s3cret", "type": "secret_text"})
        self.assertEqual(kw["headers"], {"Authorization": "Bearer tok"})

    def test_lists_names(self):
        rec = Recorder(Res(200, {"success": True, "result": [{"id": "b"}, {"id": "a"}]}), Res(200, {"success": True, "result": [{"name": "Y", "type": "secret_text"}, {"name": "X", "type": "secret_text"}]}))
        c = cloudflare.Client("tok", ACCOUNT, request=rec)
        self.assertEqual(c.scripts(), ["a", "b"])
        self.assertEqual(c.secret_names("a"), ["X", "Y"])

    def test_errors_carry_cloudflare_message_not_value(self):
        rec = Recorder(Res(403, {"success": False, "errors": [{"code": 10000, "message": "Authentication error"}]}))
        with self.assertRaises(cloudflare.CloudflareError) as ctx:
            cloudflare.Client("tok", ACCOUNT, request=rec).put_secret("w", "A", "s3cret")
        self.assertIn("Authentication error", str(ctx.exception))
        self.assertNotIn("s3cret", str(ctx.exception))

    def test_non_json_and_network_errors(self):
        with self.assertRaises(cloudflare.CloudflareError):
            cloudflare.Client("tok", ACCOUNT, request=Recorder(Res(502, None))).scripts()

        def boom(*a, **k):
            raise OSError("down")

        with self.assertRaises(cloudflare.CloudflareError):
            cloudflare.Client("tok", ACCOUNT, request=boom).scripts()

    def test_checks_credentials(self):
        with self.assertRaises(cloudflare.CloudflareError):
            cloudflare.Client("", ACCOUNT)
        with self.assertRaises(cloudflare.CloudflareError):
            cloudflare.Client("tok", "not-an-account")


if __name__ == "__main__":
    unittest.main()
