# snapfzz_menu

The Odoo app switcher for the Snapfzz console, without chat (DEC-055).

## What it changes
- **Grouped app menu.** The apps dropdown (and the side panel on small screens) shows titled groups with the app icons:

  | Group | Apps (by module of the menu xmlid) |
  |---|---|
  | Snapfzz | every `snapfzz_*` addon |
  | Customers | CRM, Sales, Contacts, Email Marketing |
  | Finance | Invoicing, Dashboards |
  | Workspace | Calendar (and Project or Documents if installed) |
  | System | Apps, Settings |
  | More | any other app |

  The groups live in `static/src/js/app_groups.js`. Order inside a group keeps Odoo's menu sequence. Empty groups are not shown.
- **No Discuss.** The Discuss app menu (`mail.menu_root_discuss`) is deactivated. Uninstalling the addon brings it back.
- **No chat icon.** The messaging menu (`mail.messaging_menu`) leaves the navbar systray, so chat windows cannot be opened from it.
- **Chatter stays.** The message and activity log on records (leads, orders, tickets) is unchanged; it is the record history.

## Files
```
data/menus.xml                   hides the Discuss app
static/src/js/app_groups.js      the groups and groupApps()
static/src/js/navbar.js          removes the chat icon, adds NavBar.appGroups
static/src/xml/navbar.xml        grouped apps dropdown and side panel
static/src/scss/navbar.scss      group headers and icons
```

## Install or upgrade
```bash
docker compose -p snapfzz-admin run --rm -T odoo odoo -d snapfzz -i snapfzz_menu --stop-after-init --no-http
```
Then hard-refresh the browser.
