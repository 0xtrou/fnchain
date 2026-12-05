# DEC-025 · Odoo scope: no HR modules, the team is agentic workflows

- Status: Decided
- Decided: 2026-12-05 by Founder ("Nhân sự bỏ đi em, chỉ có agentic workflow thôi nhé").
- **Decision:** Odoo does not get any HR module: no Employees, Time Off, Recruitment, Attendances, Payroll, Appraisal, Expenses or Fleet. There is no human staff to manage. The work is done by agentic workflows, so Odoo is the system of record for customers, leads, orders and money, and agents operate it through its external API and automated actions.
- In scope ([ADR-023](../adrs/ADR-023-admin-on-odoo.md)): CRM, Contacts, Email Marketing, Invoicing, Project (for agent task tracking if needed), Discuss.
- Out of scope: all HR modules above, plus Manufacturing, Inventory and Purchase (the product has no physical goods).
- Decided by: Founder
- Depends on: DEC-024
- Supersedes: nothing. It narrows the scope DEC-024 left open.
