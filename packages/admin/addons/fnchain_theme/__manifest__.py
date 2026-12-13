{
    "name": "Fnchain Theme",
    "version": "19.0.1.2.0",
    "category": "Hidden/Tools",
    "summary": "Fnchain colors, Geist font, logo and sign-in page for the Odoo back office",
    "description": "Light theme that matches the Fnchain site and console: ink and lime brand colors, Geist fonts, white navbar with the Fnchain mark, a centered sign-in card and the browser title Fnchain Admin.",
    "author": "Fnchain",
    "license": "LGPL-3",
    "depends": ["web"],
    "assets": {
        "web._assets_primary_variables": [
            ("prepend", "fnchain_theme/static/src/scss/primary_variables.scss"),
        ],
        "web.assets_backend": [
            "fnchain_theme/static/src/scss/fonts.scss",
            "fnchain_theme/static/src/scss/backend.scss",
            "fnchain_theme/static/src/js/branding.js",
        ],
        "web.assets_frontend": [
            "fnchain_theme/static/src/scss/fonts.scss",
            "fnchain_theme/static/src/scss/login.scss",
        ],
    },
    "installable": True,
    "application": False,
    "auto_install": False,
}
