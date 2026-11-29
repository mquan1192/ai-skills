# Style directions and font pairs

New in 1.2.0. Use only when the target has **no** approved direction ([design contract](project-design-contract.md)): offer two or three directions with contrast receipts and let the owner choose. A direction changes tokens, never the meaning of success / warning / error. The idea of a direction catalogue comes from UI-UX-Pro-Max ([source findings](source-findings.md)); the content is ours. All PROPOSED.

## 1. Directions

| Direction | Use when | Avoid when | Tokens that change |
|---|---|---|---|
| Calm workspace | task tools, long sessions | the product must feel energetic | muted surfaces, green or neutral accent, minimal shadow |
| Analytics console | monitoring, live data, dark rooms | infrequent users, print | dark high-density canvas, tabular numerals, visible pause for live data, `frosted` chrome |
| Commerce desk | orders, invoices, stock | heavy data science | warm neutral surfaces, compact row actions, persistent filters |
| Precise light | finance, admin, reports | brand needs strong colour | near-white tinted canvas, 1 px borders instead of shadows, small radii (8–10) |
| Soft depth | consumer dashboards, onboarding | dense tables | larger radii (20–26), two-layer shadows (`--q-shadow-2l`), `clear` glass on one tile |
| Glass navigation | products with a designed backdrop | unknown backdrops, low-end devices | controlled backdrop + `frosted` / `clear` chrome per [glass](glass.md); data stays `solid` |
| Editorial | content-heavy pages, landing / marketing | dense operational screens | serif or high-contrast display font for headings, generous spacing (64 / 96), 65ch text |
| High contrast | public sector, accessibility-first | — (combine with any) | stronger borders, no glass, 7:1 text where feasible |

## 2. Open-licence font pairs

No font files are packaged. Licences below are **[K] known, not re-verified 2026-11-11 — check the font's repository (LICENSE / OFL.txt) before use**. Self-host from the official release or use the target's approved font service; set `font-display: swap` and a metric-compatible fallback (`size-adjust` where needed).

| Font | Licence [K] | Source to check | Notes |
|---|---|---|---|
| Urbanist | SIL OFL 1.1 | github.com/coreyhu/Urbanist | geometric; seen on Cirrel (OBSERVED, CSS only) |
| Plus Jakarta Sans | SIL OFL 1.1 | github.com/tokotype/PlusJakartaSans | friendly grotesque; seen on Fernly, Ledge |
| Geist / Geist Mono | SIL OFL 1.1 | github.com/vercel/geist-font | neutral UI + mono; seen on Prism |
| Manrope | SIL OFL 1.1 | github.com/sharanda/manrope | compact, good numerals; seen on Coffer |
| Inter | SIL OFL 1.1 | github.com/rsms/inter | dense UI, tabular numerals |
| IBM Plex Sans / Mono | SIL OFL 1.1 | github.com/IBM/plex | technical, wide language coverage |
| Be Vietnam Pro | SIL OFL 1.1 | github.com/bettergui/BeVietnamPro | full Vietnamese diacritics |
| Source Serif 4 | SIL OFL 1.1 | github.com/adobe-fonts/source-serif | editorial headings |
| Noto Sans / Noto Sans JP | SIL OFL 1.1 | github.com/notofonts | CJK and broad coverage |

Suggested pairs (heading / body / numbers):

| Direction | Pair |
|---|---|
| Calm workspace | Plus Jakarta Sans / Plus Jakarta Sans / tabular numerals |
| Analytics console | Geist / Geist / Geist Mono |
| Commerce desk | Manrope / Manrope / tabular numerals |
| Precise light | Inter / Inter / Inter tabular |
| Soft depth | Urbanist / Plus Jakarta Sans |
| Editorial | Source Serif 4 / Inter |
| Vietnamese or Japanese content | Be Vietnam Pro or Noto Sans JP / same, with `system-ui` fallback |

Check every chosen font for the target's languages (Vietnamese diacritics, Japanese glyphs) before adoption; otherwise keep the starter `system-ui` stack.
