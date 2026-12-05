from odoo import _, api, fields, models
from odoo.exceptions import ValidationError

from ..lib import domains

ACTIONS = [
    ("send_mail", "Send email"),
    ("create_activity", "Create activity"),
    ("move_stage", "Move lead to stage"),
    ("tag", "Tag lead"),
]


class SnapfzzWorkflow(models.Model):
    _name = "snapfzz.workflow"
    _description = "Snapfzz workflow definition"
    _order = "name, id"

    name = fields.Char(required=True)
    code = fields.Char(required=True, copy=False, index=True)
    active = fields.Boolean(default=True)
    description = fields.Text()
    trigger = fields.Selection(
        [("schedule", "Schedule"), ("event", "Event"), ("manual", "Manual")], default="schedule", required=True
    )
    rule_model = fields.Selection(
        [("snapfzz.account", "Platform account"), ("crm.lead", "Lead")],
        string="Applies to",
        default="snapfzz.account",
        required=True,
    )
    domain = fields.Char(
        default="[]",
        help="A list of (field, operator, value) terms. Values are plain literals. "
        "Date values can be \"@days_ago:N\" or \"@days_ahead:N\".",
    )
    action = fields.Selection(ACTIONS, default="send_mail", required=True)
    template_id = fields.Many2one("mail.template", string="Email template", ondelete="restrict")
    stage_xmlid = fields.Char("Stage external id", help="For example snapfzz_admin.stage_cancelled.")
    activity_summary = fields.Char()
    activity_user_id = fields.Many2one("res.users", string="Activity for")
    tag_name = fields.Char(
        "Tag", help="A crm.tag name. It is the action when the action is Tag lead, and an extra step after any other action."
    )
    cooldown_days = fields.Integer(default=7, help="Skip a record that this workflow acted on within this many days.")
    max_per_record = fields.Integer(
        "Max actions per record", default=0, help="Stop acting on a record after this many done lines. 0 means no limit."
    )
    max_per_run = fields.Integer(default=50, help="Act on at most this many records per run. 0 means no limit.")
    credits_threshold = fields.Float(
        default=0.0,
        help="Platform accounts only. When above 0, match only accounts whose credits left are under this "
        "share of the plan monthly credits (snapfzz.plan_credits).",
    )
    dry_run = fields.Boolean(
        default=True, help="While on, a run only writes lines marked skipped. Turn it off to act for real."
    )
    run_ids = fields.One2many("snapfzz.workflow.run", "workflow_id")

    _code_unique = models.Constraint("unique(code)", "A workflow code must be unique.")

    @api.constrains("domain")
    def _check_domain(self):
        for rec in self:
            try:
                domains.parse_domain(rec.domain or "")
            except domains.DomainError as exc:
                raise ValidationError(_("Domain of %(name)s is not allowed: %(error)s", name=rec.name, error=exc)) from exc

    @api.constrains("action", "template_id", "stage_xmlid", "activity_summary", "tag_name")
    def _check_action_fields(self):
        for rec in self:
            if rec.action == "send_mail" and not rec.template_id:
                raise ValidationError(_("Workflow %s needs an email template.", rec.name))
            if rec.action == "move_stage" and not rec.stage_xmlid:
                raise ValidationError(_("Workflow %s needs a stage external id.", rec.name))
            if rec.action == "create_activity" and not rec.activity_summary:
                raise ValidationError(_("Workflow %s needs an activity summary.", rec.name))
            if rec.action == "tag" and not rec.tag_name:
                raise ValidationError(_("Workflow %s needs a tag name.", rec.name))

    def _open_run(self, run):
        return {
            "type": "ir.actions.act_window",
            "res_model": "snapfzz.workflow.run",
            "res_id": run.id,
            "view_mode": "form",
            "target": "current",
        }

    def action_run_now(self):
        self.ensure_one()
        return self._open_run(self.env["snapfzz.workflow.engine"].run_workflow(self))

    def action_run_dry(self):
        self.ensure_one()
        return self._open_run(self.env["snapfzz.workflow.engine"].run_workflow(self, dry_run=True))
