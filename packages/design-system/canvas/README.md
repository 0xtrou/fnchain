# UI design canvas (snapshot)

A copy of the page files from the UI design canvas (<https://claude.ai/artifact/7VPXk6KgGKYitfSfUVwfKo>, private to the owner), taken on 2026-12-05. They are design references for `packages/web`, not production code.

- `site.css` holds the design tokens (colors, type, spacing) for light and dark mode (`.site[data-theme]`) and the 640 px mobile rules (`m-*`).
- `Nav`, `Footer` and `AppSide` are the shared components.
- Pages: `Main` (home), `Pricing`, `Docs` (connect an agent), `Blog`, `Legal`, `SignIn`, `Dashboard` (overview), `Settings` (API keys), `Billing`, `Draw` (draws), `Pay` (pay link).
- `canvas.json` lists the boards and their sizes.

The `.dc.html` files use the canvas runtime (`<dc-import>`, `{{ }}` bindings). Read them for layout, copy and styles; do not ship them.

The direction is still awaiting the owner's approval (DEC-009).
