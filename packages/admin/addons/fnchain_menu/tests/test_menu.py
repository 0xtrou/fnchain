from odoo.tests.common import TransactionCase


class TestMenu(TransactionCase):
    def test_discuss_hidden(self):
        menu = self.env.ref("mail.menu_root_discuss")
        self.assertFalse(menu.active)
        roots = self.env["ir.ui.menu"].search([("parent_id", "=", False)])
        self.assertNotIn(menu, roots)
