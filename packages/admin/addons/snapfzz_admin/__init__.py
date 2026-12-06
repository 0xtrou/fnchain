from . import controllers, models


def post_init(env):
    """The pipeline follows the product funnel only. Remove Odoo's stock stages so they do not sit beside ours.
    Runs at install, not on upgrade. A stage that leads still use is kept."""
    for xmlid in ("crm.stage_lead1", "crm.stage_lead2", "crm.stage_lead3", "crm.stage_lead4"):
        stage = env.ref(xmlid, raise_if_not_found=False)
        if stage and not env["crm.lead"].with_context(active_test=False).search_count([("stage_id", "=", stage.id)]):
            stage.unlink()
