{
    "name": "Fnchain Menu",
    "version": "19.0.1.0.0",
    "category": "Hidden/Tools",
    "summary": "Grouped app menu without Discuss and chat",
    "description": "Shows the app switcher in titled groups (Fnchain, Customers, Finance, Workspace, System), hides the Discuss app and removes the chat icon from the navbar. Record chatter stays.",
    "author": "Fnchain",
    "license": "LGPL-3",
    "depends": ["web", "mail"],
    "data": ["data/menus.xml"],
    "assets": {
        "web.assets_backend": [
            "fnchain_menu/static/src/js/app_groups.js",
            "fnchain_menu/static/src/js/navbar.js",
            "fnchain_menu/static/src/xml/navbar.xml",
            "fnchain_menu/static/src/scss/navbar.scss",
        ],
    },
    "uninstall_hook": "uninstall_hook",
    "installable": True,
}
