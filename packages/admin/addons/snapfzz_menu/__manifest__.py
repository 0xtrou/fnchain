{
    "name": "Snapfzz Menu",
    "version": "19.0.1.0.0",
    "category": "Hidden/Tools",
    "summary": "Grouped app menu without Discuss and chat",
    "description": "Shows the app switcher in titled groups (Snapfzz, Customers, Finance, Workspace, System), hides the Discuss app and removes the chat icon from the navbar. Record chatter stays.",
    "author": "Snapfzz",
    "license": "LGPL-3",
    "depends": ["web", "mail"],
    "data": ["data/menus.xml"],
    "assets": {
        "web.assets_backend": [
            "snapfzz_menu/static/src/js/app_groups.js",
            "snapfzz_menu/static/src/js/navbar.js",
            "snapfzz_menu/static/src/xml/navbar.xml",
            "snapfzz_menu/static/src/scss/navbar.scss",
        ],
    },
    "uninstall_hook": "uninstall_hook",
    "installable": True,
}
