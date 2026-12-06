# DEC-055 · Console without chat, app menu in groups

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("bỏ phần chat đi em, và làm lại menu này đi em, có group và sections nhé")
- Supersedes: none
- Depends on: DEC-053, ADR-023

## Decision
- The Odoo console has no chat. The Discuss app is hidden and the chat icon is removed from the navbar. The chatter on records stays, because it is the record history.
- The app switcher shows apps in titled groups: Snapfzz, Customers, Finance, Workspace, System, and More for anything else.
- Both live in the addon `packages/admin/addons/snapfzz_menu`.
