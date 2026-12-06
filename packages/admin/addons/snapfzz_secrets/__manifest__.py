{
    "name": "Snapfzz Secrets",
    "version": "19.0.1.0.0",
    "category": "Administration",
    "summary": "See and set the secrets of every Snapfzz Worker through the Cloudflare API",
    "description": "Lists each Cloudflare Worker with the secrets deploy/production.json says it needs, shows which are missing, and sets a secret on every Worker that uses it. Values are never stored or shown: Cloudflare returns names only.",
    "author": "Snapfzz",
    "license": "LGPL-3",
    "depends": ["snapfzz_admin"],
    "data": [
        "security/ir.model.access.csv",
        "data/config_parameters.xml",
        "wizard/set_secret_views.xml",
        "views/secret_views.xml",
        "views/menu.xml",
    ],
    "installable": True,
}
