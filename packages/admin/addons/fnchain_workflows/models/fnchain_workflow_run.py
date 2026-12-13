from odoo import _, api, fields, models
from odoo.exceptions import UserError


class FnchainWorkflowRun(models.Model):
    _name = "fnchain.workflow.run"
    _description = "Fnchain workflow run"
    _order = "started desc, id desc"

    workflow_id = fields.Many2one("fnchain.workflow", required=True, index=True, ondelete="restrict")
    started = fields.Datetime(required=True, default=fields.Datetime.now, index=True)
    finished = fields.Datetime()
    dry_run = fields.Boolean()
    matched = fields.Integer(help="Records that matched the domain.")
    acted = fields.Integer(help="Records the action was done for.")
    skipped = fields.Integer(help="Records that got a skipped line, such as dry run.")
    errors = fields.Integer()
    held = fields.Integer(help="Matched records left out by the cooldown, the per-record limit or the per-run cap.")
    message = fields.Char()
    line_ids = fields.One2many("fnchain.workflow.run.line", "run_id")

    @api.depends("workflow_id.name", "started")
    def _compute_display_name(self):
        for rec in self:
            rec.display_name = "%s %s" % (rec.workflow_id.name or "", rec.started or "")

    @api.ondelete(at_uninstall=False)
    def _unlink_never(self):
        raise UserError(_("Workflow runs are an audit trail and cannot be deleted."))


class FnchainWorkflowRunLine(models.Model):
    _name = "fnchain.workflow.run.line"
    _description = "Fnchain workflow run line"
    _order = "id desc"

    run_id = fields.Many2one("fnchain.workflow.run", required=True, index=True, ondelete="restrict")
    workflow_id = fields.Many2one(related="run_id.workflow_id", store=True, index=True)
    model = fields.Char(required=True, index=True)
    res_id = fields.Integer(required=True, index=True)
    record_name = fields.Char()
    outcome = fields.Selection(
        [("sent", "Done"), ("skipped", "Skipped"), ("error", "Error")], required=True, index=True
    )
    message = fields.Char()
    done_at = fields.Datetime(default=fields.Datetime.now, required=True, index=True)

    @api.ondelete(at_uninstall=False)
    def _unlink_never(self):
        raise UserError(_("Workflow run lines are an audit trail and cannot be deleted."))
