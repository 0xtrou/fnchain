{
    "name": "Snapfzz Theme",
    "version": "19.0.1.0.0",
    "category": "Hidden/Tools",
    "summary": "Snapfzz colors, Geist font, logo and sign-in page for the Odoo back office",
    "description": "Light theme that matches the Snapfzz site and console: ink and lime brand colors, Geist fonts, white navbar with the Snapfzz mark, a centered sign-in card and the browser title Snapfzz Admin.",
    "author": "Snapfzz",
    "license": "LGPL-3",
    "depends": ["web"],
    "assets": {
        "web._assets_primary_variables": [
            ("prepend", "snapfzz_theme/static/src/scss/primary_variables.scss"),
        ],
        "web.assets_backend": [
            "snapfzz_theme/static/src/scss/fonts.scss",
            "snapfzz_theme/static/src/scss/backend.scss",
            "snapfzz_theme/static/src/js/branding.js",
        ],
        "web.assets_frontend": [
            "snapfzz_theme/static/src/scss/fonts.scss",
            "snapfzz_theme/static/src/scss/login.scss",
        ],
    },
    "installable": True,
    "application": False,
    "auto_install": False,
}
