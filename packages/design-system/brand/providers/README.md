# Provider and app marks

These are the official marks of the sign-in providers and agent apps we link to (DEC-038). Use them only to name that provider or app: on a sign-in button or an "Add to …" link. Don't recolor, redraw or animate them. The web copies them to `/brand/providers/` (`packages/web/scripts/sync-brand.ts`).

| File | Mark | Source | Change made here |
|---|---|---|---|
| `google.svg` | Google "G" | Google Identity sign-in assets (`developers.google.com/static/identity/images/signin-assets.zip`, Android + Web, Light, square, no text) | Button frame removed; viewBox cropped to the G |
| `apple.svg` | Apple | Simple Icons 16.39.0 (`simple-icons/icons/apple.svg`) | None |
| `x.svg` | X | Simple Icons 16.39.0 (`x.svg`) | None |
| `passkey.svg` | FIDO passkey mark | FIDO Alliance (`fidoalliance.org/wp-content/uploads/2024/05/FIDO_Passkey_mark_B_white.svg`) | White tile removed; viewBox cropped to the mark |
| `claude.svg` | Claude | Simple Icons 16.39.0 (`claude.svg`) | Brand color `#D97757` set |
| `vscode.svg` | Visual Studio Code | Microsoft (`code.visualstudio.com/assets/branding/visual-studio-code-icons.zip`) | None |
| `goose.svg` | goose | block/goose (`ui/desktop/src/images/glyph.svg`) | Empty clip path removed; viewBox cropped |
| `grok.svg` | Grok | `grok.com/images/favicon.svg` | None |

The black marks (Apple, X, passkey, goose) are inverted in dark mode by the web's `mono-logo` class.
