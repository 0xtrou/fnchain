{
    "name": "Gumpbox Theme",
    "version": "19.0.1.0.0",
    "category": "Hidden/Tools",
    "summary": "Gumpbox colors, Geist font, logo and sign-in page for the Odoo back office",
    "description": "Light theme that matches the Gumpbox site and console: ink and lime brand colors, Geist fonts, white navbar with the Gumpbox mark, a centered sign-in card and the browser title Gumpbox Admin.",
    "author": "Gumpbox",
    "license": "LGPL-3",
    "depends": ["web"],
    "assets": {
        "web._assets_primary_variables": [
            ("prepend", "gumpbox_theme/static/src/scss/primary_variables.scss"),
        ],
        "web.assets_backend": [
            "gumpbox_theme/static/src/scss/fonts.scss",
            "gumpbox_theme/static/src/scss/backend.scss",
            "gumpbox_theme/static/src/js/branding.js",
        ],
        "web.assets_frontend": [
            "gumpbox_theme/static/src/scss/fonts.scss",
            "gumpbox_theme/static/src/scss/login.scss",
        ],
    },
    "installable": True,
    "application": False,
    "auto_install": False,
}
