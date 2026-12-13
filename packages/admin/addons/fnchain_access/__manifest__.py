{
    "name": "Fnchain Access sign-in",
    "version": "19.0.1.0.0",
    "category": "Hidden/Tools",
    "summary": "Sign in to Odoo with the Cloudflare Access login, no second password",
    "description": "Verifies the Cloudflare Access JWT (RS256, team keys, app audience) on /web/login and signs in the internal user with that email. The normal login form stays as the fallback.",
    "author": "Fnchain",
    "license": "LGPL-3",
    "depends": ["web"],
    "data": ["data/config_parameters.xml"],
    "installable": True,
}
