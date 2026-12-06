from unittest.mock import patch

from odoo.exceptions import UserError
from odoo.tests import TransactionCase, tagged

from ..lib import cloudflare


class FakeCloudflare:
    """Cloudflare in memory: {worker: {name: value}}."""

    def __init__(self, workers, fail=()):
        self.workers = workers
        self.fail = set(fail)

    def scripts(self):
        return sorted(self.workers)

    def secret_names(self, script):
        return sorted(self.workers[script])

    def put_secret(self, script, name, value):
        if script in self.fail:
            raise cloudflare.CloudflareError("Cloudflare refused the request: test")
        self.workers[script][name] = value

    def delete_secret(self, script, name):
        self.workers[script].pop(name)


@tagged("post_install", "-at_install")
class TestSecrets(TransactionCase):
    def setUp(self):
        super().setUp()
        names = ["snapfzz-billing-billing", "snapfzz-feedback-feedback", "snapfzz-security-security", "snapfzz-gateway-gateway", "snapfzz-identity-auth"]
        self.cf = FakeCloudflare({n: {} for n in names})
        self.cf.workers["snapfzz-billing-billing"] = {"INTERNAL_SECRET": "a", "SNAPFZZ_ADMIN_TOKEN": "old", "OLD_THING": "x"}
        self.cf.workers["snapfzz-gateway-gateway"] = {"KEY_PEPPER": "p"}
        for target in ("odoo.addons.snapfzz_secrets.models.secret.client", "odoo.addons.snapfzz_secrets.wizard.set_secret.client"):
            p = patch(target, return_value=self.cf)
            p.start()
            self.addCleanup(p.stop)

    def _wizard(self, name, **vals):
        return self.env["snapfzz.secret.set.wizard"].create({"secret_name": name, **vals})

    def test_sync_marks_missing_and_unexpected(self):
        self.env["snapfzz.secret.worker"].action_sync()
        billing = self.env["snapfzz.secret.worker"].search([("name", "=", "snapfzz-billing-billing")])
        states = {b.name: b.state for b in billing.binding_ids}
        self.assertEqual(states["INTERNAL_SECRET"], "ok")
        self.assertEqual(states["OLD_THING"], "unexpected")
        self.assertEqual(states["POLAR_ACCESS_TOKEN"], "missing")
        status = self.env["snapfzz.secret.worker"].search([("name", "=", "snapfzz-status-probe")])
        self.assertFalse(status.deployed)

    def test_generated_admin_token_reaches_every_worker_and_odoo(self):
        self._wizard("SNAPFZZ_ADMIN_TOKEN", source="generate").action_apply()
        values = {w: self.cf.workers[w].get("SNAPFZZ_ADMIN_TOKEN") for w in ["snapfzz-billing-billing", "snapfzz-feedback-feedback", "snapfzz-security-security"]}
        self.assertEqual(len(set(values.values())), 1)
        token = values["snapfzz-billing-billing"]
        self.assertNotEqual(token, "old")
        self.assertEqual(self.env["ir.config_parameter"].sudo().get_param("snapfzz.admin_token"), token)
        log = self.env["snapfzz.secret.log"].search([], limit=1)
        self.assertEqual((log.name, log.action, log.outcome), ("SNAPFZZ_ADMIN_TOKEN", "generate", "done"))
        self.assertNotIn(token, (log.workers or "") + (log.message or ""))

    def test_entered_value_is_cleared_from_the_form(self):
        wiz = self._wizard("GOOGLE_CLIENT_SECRET", source="enter", value="  g-secret\n")
        wiz.action_apply()
        self.assertEqual(self.cf.workers["snapfzz-identity-auth"]["GOOGLE_CLIENT_SECRET"], "g-secret")
        self.assertFalse(wiz.value)

    def test_key_pepper_is_refused_once_set(self):
        with self.assertRaises(UserError):
            self._wizard("KEY_PEPPER", source="generate").action_apply()
        self.assertEqual(self.cf.workers["snapfzz-gateway-gateway"]["KEY_PEPPER"], "p")

    def test_provider_secret_cannot_be_generated(self):
        with self.assertRaises(UserError):
            self._wizard("GOOGLE_CLIENT_SECRET", source="generate").action_apply()

    def test_partial_failure_is_logged(self):
        self.cf.fail = {"snapfzz-feedback-feedback"}
        self._wizard("SNAPFZZ_ADMIN_TOKEN", source="generate").action_apply()
        log = self.env["snapfzz.secret.log"].search([], limit=1)
        self.assertEqual(log.outcome, "partial")
        self.assertIn("snapfzz-feedback-feedback", log.message)

    def test_only_unexpected_secrets_can_be_removed(self):
        self.env["snapfzz.secret.worker"].action_sync()
        Binding = self.env["snapfzz.secret.binding"]
        with self.assertRaises(UserError):
            Binding.search([("name", "=", "INTERNAL_SECRET"), ("worker_id.name", "=", "snapfzz-billing-billing")]).action_remove()
        Binding.search([("name", "=", "OLD_THING")]).action_remove()
        self.assertNotIn("OLD_THING", self.cf.workers["snapfzz-billing-billing"])
