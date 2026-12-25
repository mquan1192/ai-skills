# Screens and devices

New in 1.2.0. Design for ranges, not for single devices: browser chrome, Windows scaling and Android "display size" all change the CSS viewport. Confidence: **calc** = computed from resolution and scale; **reported** = from search-result summaries on 2026-11-11, original pages not opened; **known** = prior knowledge, not re-verified; **INFERRED** = our deduction.

Landing-page rules per device are in [screens landing](screens-landing.md).

## 1. Device table

| Group | Device / setting | CSS viewport (w × h) | DPR | Confidence |
|---|---|---|---|---|
| 2K | 2560×1440 at 100 % | 2560 × 1440 | 1 | calc |
| 2K | 2560×1440 at 125 % | 2048 × 1152 | 1.25 | calc |
| 2K | 2560×1440 at 150 % | 1707 × 960 | 1.5 | calc |
| 1080p | 1920×1080 at 100 % | 1920 × 1080 | 1 | calc; most common desktop size, about 20–22 % (reported) |
| 1080p | FHD laptop at 125 % | 1536 × 864 | 1.25 | about 7 % of desktops (reported) |
| 1080p | FHD laptop at 150 % | 1280 × 720 | 1.5 | about 6 % of desktops (reported) |
| iPhone | 17, 17 Pro | 402 × 874 | 3 | reported |
| iPhone | Air | 420 × 912 | 3 | reported |
| iPhone | 17 Pro Max | 440 × 956 | 3 | reported |
| iPhone | 18 Pro Max | 440 × 956 | 3 | INFERRED (panel 1320×2868 reported) |
| iPhone | 16e, 14, 13 | 390 × 844 | 3 | known |
| iPhone | 16, 15 | 393 × 852 | 3 | known |
| iPhone | SE (3rd gen) | 375 × 667 | 2 | known |
| Galaxy | S25, S26 | 360 × 780 | 3 | reported, third-party source |
| Galaxy | S25 Ultra, S26 Ultra | 412 × 891 | 3.5 | reported, third-party source |
| Galaxy | S+ and many A models | 384 × about 832 | about 2.8–3.75 | known |
| Galaxy | Z Fold inner screen | about 600–770 wide | — | known; treat as a small tablet |

## 2. Breakpoint tiers

The two structural breakpoints of the starter (768 / 1200) stay. Two **enhancement tiers** change the frame, column counts and the place of side regions; the page below 1600 stays as it is. All values PROPOSED.

| Tier | Range | Typical screens | Changes | Token |
|---|---|---|---|---|
| mobile | < 768 | phones | 1 column, short KPI cards two per row; drawer; margin 16, top bar 56–64 px | starter |
| intermediate | 768–1199 | tablet, open Fold, small windows | 2 KPI columns; side cards in pairs | starter |
| wide | 1200–1599 | FHD laptops at 125–150 %, MacBooks | 4 KPI columns; chart + side column | starter |
| wide-2 | 1600–2199 | 1920 at 100 %, 2K at 125 / 150 % | frame ≤ 1760; side panel (380 px) beside chart and table | `--q-bp-wide2` (1600) |
| ultra | ≥ 2200 | 2560 at 100 % | frame ≤ 2360; three regions in one row; optional 18 px root | `--q-bp-ultra` (2200), `--q-root-2k` |

Frame: `--q-max` 1760, 2360 from 2200 px; `--q-max-fluid` is the same frame with a side margin. How the extra width is used: [layout](layout-responsive.md). CSS custom properties cannot be used inside media conditions; the `--q-bp-*` tokens document the numbers that CSS and JS must repeat.

Rules that go with the wide tiers:

- Running text stays ≤ 65ch however wide the content is. Tables do not stretch columns to fill space; add columns or leave room.
- Cards, KPIs and charts use **container queries** (`container-type: inline-size` on the card grid): when the sidebar collapses or a side panel opens, cards adapt without a new viewport breakpoint.
- Phone landscape (e.g. 874 × 402): lower topbar, modal scrolls inside, no full-height drawer with fixed bottom content.

## 3. Fluid type and spacing

| Item | Rule (PROPOSED) |
|---|---|
| Root size | 16 px everywhere by default. 18 px on 2K at 100 % is **off**; enable with `[data-q-2k]` on `<html>` (`--q-root-2k`) |
| Page title | `clamp(1.625rem, 1.2rem + 1.2vw, 2.25rem)`: rem bounds respect the user's font setting |
| Smallest text | 12 px; at DPR 1 thin 11 px text is hard to read (INFERRED) |
| Large gap / padding | `clamp(12px, 1.1vw, 20px)` / `clamp(16px, 1.4vw, 24px)` (OBSERVED on Ledge) |
| Mobile inputs | ≥ 16 px so iOS does not zoom on focus |

## 4. Pointer and touch targets

| Context | Control size | Rule |
|---|---|---|
| Mouse (`pointer: fine`), 1080p / 2K | 32–40 px for dense tables and toolbars; 44 px for primary actions | keep 44 px as default, offer a "compact" density for mouse screens |
| Touch (`pointer: coarse`) | ≥ 44 px (iOS), ≥ 48 px (Android); ≥ 8 px apart | see [design rules](design-rules.md) R-ST5 |
| Everywhere | hit area ≥ 24×24 even for small icons (extend with padding / pseudo-element) | WCAG 2.5.8 |
| Touch | no hover: row actions always visible; tooltips never hold required information | starter rule |

## 5. iPhone / Safari

| Topic | Rule |
|---|---|
| Safe area | `<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">`; add `env(safe-area-inset-*)` to the padding of topbar, bottom bar, toast and drawer |
| Height | write `height: 100vh` then `height: 100dvh` on the next line; stable regions (hero, drawer) may use `svh`; do not tie large regions to `dvh` that recompute while scrolling |
| Focus zoom | inputs ≥ 16 px; never `user-scalable=no` |
| Scrolling | `overscroll-behavior: contain` in modals and drawers; `touch-action: manipulation` on controls |
| Glass | declare `-webkit-backdrop-filter` too; test fast scrolling under a glass topbar on a real device |
| Images | DPR 3: `srcset` + `sizes`; icons as SVG |

## 6. Samsung Galaxy / Samsung Internet

| Topic | Rule |
|---|---|
| Narrowest width | design at 360; at 320 nothing breaks and there is no horizontal scroll (WCAG 1.4.10) |
| Forced dark mode | in dark device mode Samsung Internet may recolour the page; code cannot switch this off (the user can, in Labs). Reduce the risk: ship the real dark theme and set `color-scheme` to the resolved value ([themes](light-dark-themes.md)), and test on Samsung Internet in dark mode |
| New CSS | Chromium-based but several versions behind Chrome: view transitions, `@starting-style`, scroll-driven animation always behind `@supports` or a feature check with a fallback |
| `dvh` | available from Samsung Internet 21 (reported) |
| Gesture bar | bottom bars add `env(safe-area-inset-bottom)` as on iOS |
| Performance | A-series phones are common and much weaker than S-series: apply the mobile column of [performance](performance.md) § 3 (INFERRED) |
| Foldables | do not detect devices; content breakpoints and container queries handle them |

## 7. Test matrix

| Set | Viewports | When |
|---|---|---|
| Core (7) | 2560×1440, 1920×1080, 1440×900, 1280×800, 768×1024, 390×844, 360×780 | every UI change |
| Extended | 1536×864, 412×891, 440×956, 874×402 (landscape), 320 wide, 200 % zoom | before release; layout changes |
| Real devices | 1 iPhone, 1 mid-range Galaxy (Samsung Internet, also in dark mode) | when glass or motion is added |

A desktop browser resized to phone width is not a device test. Record which sets actually ran.
