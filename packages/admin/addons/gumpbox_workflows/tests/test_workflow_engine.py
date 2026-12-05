import datetime

from odoo import fields
from odoo.exceptions import AccessError, UserError, ValidationError
from odoo.tests.common import TransactionCase

TEST_DOMAIN = '[("email", "like", "@wftest.example")]'


class TestWorkflowEngine(TransactionCase):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.engine = cls.env["gumpbox.workflow.engine"]
        cls.template = cls.env.ref("gumpbox_workflows.mail_template_past_due")
        cls.accounts = cls.env["gumpbox.account"]
        for i in range(3):
            cls.accounts |= cls._make_account(i)

    @classmethod
    def _make_account(cls, i, **extra):
        vals = {
            "external_id": "wftest-%s" % i,
            "email": "user%s@wftest.example" % i,
            "status": "past_due",
            "plan": "lite",
            "credits_left": 100,
        }
        vals.update(extra)
        account = cls.env["gumpbox.account"].create(vals)
        account._ensure_partner_and_lead()
        return account

    def _workflow(self, **extra):
        vals = {
            "name": "Test rule",
            "code": "test_rule_%s" % self.env["gumpbox.workflow"].search_count([]),
            "domain": TEST_DOMAIN,
            "action": "send_mail",
            "template_id": self.template.id,
            "dry_run": False,
            "cooldown_days": 0,
            "max_per_run": 0,
        }
        vals.update(extra)
        return self.env["gumpbox.workflow"].create(vals)

    def _mail_count(self):
        return self.env["mail.mail"].search_count([("recipient_ids.email", "like", "@wftest.example")])

    # ---- Domain validation ----

    def test_unsafe_domain_is_rejected_on_create(self):
        for domain in [
            "__import__('os').system('id')",
            "[('email', '=', __import__('os'))]",
            "[('email', 'child_of', 1)]",
            "{'a': 1}",
            "[('a b', '=', 1)]",
        ]:
            with self.assertRaises(ValidationError, msg=domain):
                self._workflow(domain=domain, code="unsafe")

    def test_unsafe_domain_is_rejected_on_write(self):
        workflow = self._workflow()
        with self.assertRaises(ValidationError):
            workflow.domain = "[x for x in range(3)]"

    # ---- Dry run ----

    def test_dry_run_writes_lines_and_no_mail(self):
        workflow = self._workflow(dry_run=True)
        before = self._mail_count()
        run = self.engine.run_workflow(workflow)
        self.assertTrue(run.dry_run)
        self.assertEqual(run.matched, 3)
        self.assertEqual(run.skipped, 3)
        self.assertEqual(run.acted, 0)
        self.assertEqual(run.errors, 0)
        self.assertEqual(set(run.line_ids.mapped("outcome")), {"skipped"})
        self.assertEqual(set(run.line_ids.mapped("message")), {"dry run"})
        self.assertEqual(self._mail_count(), before)

    def test_agent_cannot_turn_dry_run_off(self):
        workflow = self._workflow(dry_run=True)
        run = self.engine.run_workflow(workflow, dry_run=False)
        self.assertTrue(run.dry_run)

    def test_forced_dry_run_on_live_workflow(self):
        workflow = self._workflow(dry_run=False)
        before = self._mail_count()
        run = self.engine.run_workflow(workflow, dry_run=True)
        self.assertTrue(run.dry_run)
        self.assertEqual(self._mail_count(), before)

    # ---- Live run ----

    def test_live_run_queues_mail_and_logs(self):
        workflow = self._workflow()
        before = self._mail_count()
        run = self.engine.run_workflow(workflow)
        self.assertEqual(run.acted, 3)
        self.assertEqual(set(run.line_ids.mapped("outcome")), {"sent"})
        self.assertEqual(self._mail_count(), before + 3)

    def test_partner_without_email_is_skipped(self):
        account = self.accounts[0]
        account.partner_id.email = False
        workflow = self._workflow(domain='[("external_id", "=", "wftest-0")]')
        run = self.engine.run_workflow(workflow)
        self.assertEqual(run.skipped, 1)
        self.assertEqual(run.line_ids.message, "partner has no email")

    def test_error_goes_to_line_and_run(self):
        workflow = self._workflow(
            action="move_stage", stage_xmlid="gumpbox_admin.does_not_exist", domain='[("external_id", "=", "wftest-0")]'
        )
        run = self.engine.run_workflow(workflow)
        self.assertEqual(run.errors, 1)
        self.assertEqual(run.line_ids.outcome, "error")

    def test_bad_field_in_domain_is_recorded_on_run(self):
        workflow = self._workflow(domain='[("no_such_field", "=", 1)]')
        run = self.engine.run_workflow(workflow)
        self.assertEqual(run.errors, 1)
        self.assertIn("Selection failed", run.message)

    # ---- Limits ----

    def test_cooldown_blocks_second_run(self):
        workflow = self._workflow(cooldown_days=3)
        first = self.engine.run_workflow(workflow)
        self.assertEqual(first.acted, 3)
        second = self.engine.run_workflow(workflow)
        self.assertEqual(second.matched, 3)
        self.assertEqual(second.acted, 0)
        self.assertEqual(second.held, 3)
        self.assertFalse(second.line_ids)

    def test_cooldown_expires(self):
        workflow = self._workflow(cooldown_days=3, domain='[("external_id", "=", "wftest-0")]')
        self.engine.run_workflow(workflow)
        old = fields.Datetime.now() - datetime.timedelta(days=4)
        workflow.run_ids.line_ids.write({"done_at": old})
        again = self.engine.run_workflow(workflow)
        self.assertEqual(again.acted, 1)

    def test_dry_run_lines_do_not_start_a_cooldown(self):
        workflow = self._workflow(cooldown_days=3, dry_run=True)
        self.engine.run_workflow(workflow)
        workflow.dry_run = False
        run = self.engine.run_workflow(workflow)
        self.assertEqual(run.acted, 3)

    def test_max_per_record(self):
        workflow = self._workflow(max_per_record=2, domain='[("external_id", "=", "wftest-0")]')
        self.assertEqual(self.engine.run_workflow(workflow).acted, 1)
        self.assertEqual(self.engine.run_workflow(workflow).acted, 1)
        third = self.engine.run_workflow(workflow)
        self.assertEqual(third.acted, 0)
        self.assertEqual(third.held, 1)

    def test_max_per_run(self):
        workflow = self._workflow(max_per_run=2)
        run = self.engine.run_workflow(workflow)
        self.assertEqual(run.matched, 3)
        self.assertEqual(run.acted, 2)
        self.assertEqual(run.held, 1)
        self.assertEqual(len(run.line_ids), 2)

    # ---- Other actions ----

    def test_tag_and_activity_with_extra_tag(self):
        workflow = self._workflow(
            action="create_activity",
            activity_summary="Ask why they left",
            tag_name="wftest-churned",
            domain='[("external_id", "=", "wftest-0")]',
        )
        run = self.engine.run_workflow(workflow)
        self.assertEqual(run.acted, 1)
        lead = self.accounts[0].lead_id
        self.assertEqual(lead.activity_ids.summary, "Ask why they left")
        self.assertIn("wftest-churned", lead.tag_ids.mapped("name"))

    def test_move_stage(self):
        workflow = self._workflow(
            action="move_stage",
            stage_xmlid="gumpbox_admin.stage_cancelled",
            domain='[("external_id", "=", "wftest-0")]',
        )
        self.engine.run_workflow(workflow)
        self.assertEqual(self.accounts[0].lead_id.stage_id, self.env.ref("gumpbox_admin.stage_cancelled"))

    def test_low_credits_threshold(self):
        # lite has 3,000,000 monthly credits in the seed parameter; 10% is 300,000.
        self.accounts[0].credits_left = 100
        self.accounts[1].credits_left = 2000000
        self.accounts[2].credits_left = 299999
        workflow = self._workflow(credits_threshold=0.1)
        run = self.engine.run_workflow(workflow)
        self.assertEqual(run.matched, 2)

    # ---- Audit trail and access ----

    def test_runs_and_lines_cannot_be_deleted(self):
        run = self.engine.run_workflow(self._workflow(dry_run=True))
        with self.assertRaises(UserError):
            run.line_ids.unlink()
        with self.assertRaises(UserError):
            run.unlink()

    def test_agent_api_returns_plain_dicts(self):
        workflow = self._workflow(dry_run=True, code="api_rule")
        result = self.engine.run_by_code("api_rule")
        self.assertEqual(result["workflow"], workflow.code)
        self.assertTrue(result["dry_run"])
        self.assertEqual(result["matched"], 3)
        self.assertEqual(self.engine.list_runs(1)[0]["id"], result["id"])
        summary = self.engine.summary()
        self.assertIn("workflows", summary)
        self.assertIn("accounts_by_status", summary)

    def test_plain_user_cannot_run_workflows(self):
        user = self.env["res.users"].create(
            {"name": "Plain", "login": "wftest_plain", "group_ids": [(6, 0, [self.env.ref("base.group_user").id])]}
        )
        with self.assertRaises(AccessError):
            self.engine.with_user(user).list_runs()
