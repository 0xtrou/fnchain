import datetime
import json
import logging

from odoo import SUPERUSER_ID, _, api, fields, models
from odoo.exceptions import AccessError, UserError

from ..lib import domains

_logger = logging.getLogger(__name__)

PLAN_CREDITS_PARAM = "gumpbox.plan_credits"
AGENT_GROUP = "gumpbox_workflows.group_gumpbox_agent"
MANAGER_GROUP = "sales_team.group_sale_manager"


class GumpboxWorkflowEngine(models.AbstractModel):
    """Runs workflow definitions. Public methods are safe to call over /jsonrpc."""

    _name = "gumpbox.workflow.engine"
    _description = "Gumpbox workflow engine"

    # ---- Access ----

    @api.model
    def _check_access(self):
        if self.env.su or self.env.uid == SUPERUSER_ID:
            return
        user = self.env.user
        if not (user.has_group(AGENT_GROUP) or user.has_group(MANAGER_GROUP)):
            raise AccessError(_("Only the Gumpbox Agent group and sales managers can run workflows."))

    # ---- Agent API ----

    @api.model
    def run_by_code(self, code, dry_run=None):
        """Run one active workflow by code. `dry_run=True` forces a dry run; False or None keeps the workflow setting."""
        self._check_access()
        workflow = self.env["gumpbox.workflow"].search([("code", "=", code)], limit=1)
        if not workflow:
            raise UserError(_("No active workflow with code %s.", code))
        return self._run_dict(self.run_workflow(workflow, dry_run=dry_run))

    @api.model
    def list_runs(self, limit=20):
        self._check_access()
        limit = max(1, min(int(limit or 20), 200))
        return [self._run_dict(run) for run in self.env["gumpbox.workflow.run"].search([], limit=limit)]

    @api.model
    def summary(self):
        self._check_access()
        Run = self.env["gumpbox.workflow.run"]
        Workflow = self.env["gumpbox.workflow"]
        now = fields.Datetime.now()
        day_ago = now - datetime.timedelta(hours=24)
        workflows = []
        for wf in Workflow.search([]):
            last = Run.search([("workflow_id", "=", wf.id)], limit=1)
            workflows.append(
                {
                    "code": wf.code,
                    "name": wf.name,
                    "trigger": wf.trigger,
                    "dry_run": wf.dry_run,
                    "last_run": self._run_dict(last) if last else None,
                }
            )
        recent = Run.search([("started", ">=", day_ago)])
        return {
            "workflows_active": Workflow.search_count([]),
            "workflows_live": Workflow.search_count([("dry_run", "=", False)]),
            "runs_last_24h": len(recent),
            "errors_last_24h": sum(recent.mapped("errors")),
            "accounts_by_status": {
                status: self.env["gumpbox.account"].search_count([("status", "=", status)])
                for status in ("active", "past_due", "canceled")
            },
            "workflows": workflows,
        }

    @api.model
    def run_scheduled(self):
        """Cron entry point: run every active workflow whose trigger is schedule."""
        self._check_access()
        for workflow in self.env["gumpbox.workflow"].search([("trigger", "=", "schedule")]):
            self.run_workflow(workflow)

    @api.model
    def _run_dict(self, run):
        return {
            "id": run.id,
            "workflow": run.workflow_id.code,
            "started": fields.Datetime.to_string(run.started) if run.started else None,
            "finished": fields.Datetime.to_string(run.finished) if run.finished else None,
            "dry_run": run.dry_run,
            "matched": run.matched,
            "acted": run.acted,
            "skipped": run.skipped,
            "errors": run.errors,
            "held": run.held,
            "message": run.message or "",
        }

    # ---- Engine ----

    @api.model
    def run_workflow(self, workflow, dry_run=None):
        """Execute one workflow and return its run record. A run never raises for a bad rule or record:
        the problem is written to the run and its lines, and the run error count goes up."""
        self._check_access()
        workflow.ensure_one()
        effective_dry = bool(workflow.dry_run or dry_run)
        run = self.env["gumpbox.workflow.run"].create(
            {"workflow_id": workflow.id, "started": fields.Datetime.now(), "dry_run": effective_dry}
        )
        counts = {"acted": 0, "skipped": 0, "errors": 0}
        try:
            matched = self._match(workflow)
        except Exception as exc:  # noqa: BLE001 - recorded on the run, not swallowed
            _logger.exception("workflow %s: selecting records failed", workflow.code)
            run.write({"errors": 1, "message": ("Selection failed: %s" % exc)[:500], "finished": fields.Datetime.now()})
            return run
        eligible = self._apply_limits(workflow, matched)
        batch = eligible[: workflow.max_per_run] if workflow.max_per_run > 0 else eligible
        for rec in batch:
            try:
                with self.env.cr.savepoint():
                    outcome, message = self._act(workflow, rec, effective_dry)
            except Exception as exc:  # noqa: BLE001 - recorded on the line, not swallowed
                _logger.exception("workflow %s: record %s,%s failed", workflow.code, rec._name, rec.id)
                outcome, message = "error", str(exc)[:500]
            counts["acted" if outcome == "sent" else "errors" if outcome == "error" else "skipped"] += 1
            self.env["gumpbox.workflow.run.line"].create(
                {
                    "run_id": run.id,
                    "model": rec._name,
                    "res_id": rec.id,
                    "record_name": rec.display_name,
                    "outcome": outcome,
                    "message": message,
                    "done_at": fields.Datetime.now(),
                }
            )
        run.write(
            {
                "matched": len(matched),
                "held": len(matched) - len(batch),
                "acted": counts["acted"],
                "skipped": counts["skipped"],
                "errors": counts["errors"],
                "message": "dry run" if effective_dry else "",
                "finished": fields.Datetime.now(),
            }
        )
        return run

    @api.model
    def _plan_credits(self):
        raw = self.env["ir.config_parameter"].sudo().get_param(PLAN_CREDITS_PARAM) or "{}"
        try:
            data = json.loads(raw)
        except ValueError as exc:
            raise UserError(_("System parameter %s is not valid JSON: %s", PLAN_CREDITS_PARAM, exc)) from exc
        return {str(k): int(v) for k, v in data.items()}

    @api.model
    def _match(self, workflow):
        """Return the records that match the stored domain, in id order."""
        parsed = domains.parse_domain(workflow.domain or "")
        domain = domains.resolve_placeholders(parsed, fields.Datetime.now())
        records = self.env[workflow.rule_model].search(domain, order="id")
        if workflow.credits_threshold > 0 and workflow.rule_model == "gumpbox.account":
            credits = self._plan_credits()
            records = records.filtered(
                lambda r: credits.get(r.plan) and r.credits_left < workflow.credits_threshold * credits[r.plan]
            )
        return records

    @api.model
    def _apply_limits(self, workflow, records):
        """Drop records inside the cooldown or past the per-record limit, using earlier run lines."""
        if not records or not (workflow.cooldown_days > 0 or workflow.max_per_record > 0):
            return records
        done = self.env["gumpbox.workflow.run.line"].search(
            [
                ("workflow_id", "=", workflow.id),
                ("model", "=", workflow.rule_model),
                ("res_id", "in", records.ids),
                ("outcome", "=", "sent"),
            ]
        )
        count, last = {}, {}
        for line in done:
            count[line.res_id] = count.get(line.res_id, 0) + 1
            if line.res_id not in last or line.done_at > last[line.res_id]:
                last[line.res_id] = line.done_at
        cutoff = fields.Datetime.now() - datetime.timedelta(days=workflow.cooldown_days)

        def allowed(rec):
            if workflow.max_per_record > 0 and count.get(rec.id, 0) >= workflow.max_per_record:
                return False
            if workflow.cooldown_days > 0 and rec.id in last and last[rec.id] >= cutoff:
                return False
            return True

        return records.filtered(allowed)

    # ---- Actions ----

    @api.model
    def _targets(self, record):
        """Return (partner, lead) for a matched record."""
        if record._name == "crm.lead":
            return record.partner_id, record
        return record.partner_id, record.lead_id

    @api.model
    def _act(self, workflow, record, dry_run):
        """Do the action for one record. Returns (outcome, message). Raises on failure."""
        if dry_run:
            return "skipped", "dry run"
        partner, lead = self._targets(record)
        if workflow.action == "send_mail":
            outcome, message = self._send_mail(workflow, record, partner, lead)
        elif workflow.action == "create_activity":
            outcome, message = self._create_activity(workflow, lead)
        elif workflow.action == "move_stage":
            outcome, message = self._move_stage(workflow, lead)
        elif workflow.action == "tag":
            outcome, message = self._tag(workflow, lead)
        else:
            raise UserError(_("Unknown action %s.", workflow.action))
        if outcome == "sent" and workflow.tag_name and workflow.action != "tag":
            _tag_outcome, tag_message = self._tag(workflow, lead)
            message = "%s; %s" % (message, tag_message)
        return outcome, message

    @api.model
    def _send_mail(self, workflow, record, partner, lead):
        template = workflow.template_id.sudo()
        if template.model == "res.partner":
            target = partner
        elif template.model == "crm.lead":
            target = lead
        elif template.model == record._name:
            target = record
        else:
            raise UserError(_("Template %s is on model %s, which this workflow cannot send to.", template.name, template.model))
        if not target:
            return "skipped", "no %s to send to" % template.model
        if target._name == "res.partner" and not target.email:
            return "skipped", "partner has no email"
        mail_id = template.send_mail(target.id, force_send=False, raise_exception=True)
        return "sent", "mail %s queued" % mail_id

    @api.model
    def _create_activity(self, workflow, lead):
        if not lead:
            return "skipped", "no lead"
        user = workflow.activity_user_id or lead.user_id or self.env.user
        activity_type = self.env["mail.activity.type"].search([("category", "=", "default")], order="sequence, id", limit=1)
        if not activity_type:
            raise UserError(_("No default activity type exists."))
        activity = lead.sudo().activity_schedule(
            activity_type_id=activity_type.id, summary=workflow.activity_summary, user_id=user.id
        )
        return "sent", "activity %s for %s" % (activity.id, user.login)

    @api.model
    def _move_stage(self, workflow, lead):
        if not lead:
            return "skipped", "no lead"
        stage = self.env.ref(workflow.stage_xmlid, raise_if_not_found=False)
        if not stage or stage._name != "crm.stage":
            raise UserError(_("Stage %s does not exist.", workflow.stage_xmlid))
        lead.sudo().write({"stage_id": stage.id})
        return "sent", "moved to %s" % stage.name

    @api.model
    def _tag(self, workflow, lead):
        if not lead:
            return "skipped", "no lead"
        Tag = self.env["crm.tag"].sudo()
        tag = Tag.search([("name", "=", workflow.tag_name)], limit=1) or Tag.create({"name": workflow.tag_name})
        lead.sudo().write({"tag_ids": [(4, tag.id)]})
        return "sent", "tagged %s" % tag.name
