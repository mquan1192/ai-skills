# Design contract — <project name>

Template, new in 1.2.0. Copy into the target project (e.g. `design/DESIGN-CONTRACT.md`) and fill in from approved sources only. Field meaning: [project design contract](../references/project-design-contract.md). One master section; page sections hold only what differs from the master (a page value wins over the master for that page).

- Owner / approver:
- Approved source and revision (file, Figma, ticket):
- Date:
- Labels used: DECIDED (owner decision + source) · RULE (policy + owning project) · PROPOSED · UNKNOWN

## 1. Master

### Direction
- Direction ([style directions](../references/style-directions.md)) or "existing brand":
- Page types in scope: app / dashboard / landing / marketing

### Colour roles (both modes)
| Role | Light | Dark | Label | Contrast receipt |
|---|---|---|---|---|
| canvas | | | | |
| surface | | | | |
| text / muted | | | | |
| primary / on-primary | | | | |
| focus | | | | |
| positive / warning / danger | | | | |

### Themes
- Light and dark, switch auto / light / dark (required for web UI), place of the switch:
- Auto follows: operating system / sun at latitude, longitude (one known place only):
- Colour lock against dark-mode extensions: on (default) / off, reason:

### Type
- Fonts (heading / body / mono) + licence checked on (date):
- Fallback stack:
- Scale and line heights (interface / running text, per language):
- Root size on 2K (`[data-q-2k]`): off / on

### Space, radius, elevation
- Spacing scale (incl. 40 / 64 / 96 if used):
- Radii (control / card / dialog):
- Shadows (light / dark):

### Layout
- Breakpoints (structural / enhancement):
- Max content width (wide / 1920 / 2560) and what the extra width shows:
- Density (default / compact for mouse):

### Glass
- Tiers used and where (solid / frosted / clear):
- Backdrop description:
- Composite contrast receipt:

### Motion
- Duration scale and easings:
- Effects adopted (IDs from [effects catalog](../references/effects-catalog.md)):
- Reduced-motion behaviour:
- Theme change: instant / reveal

### Accessibility and quality
- Target (e.g. WCAG 2.2 AA):
- Viewport sets that must pass (core / extended / devices):
- Performance budget deviations from [performance](../references/performance.md):

## 2. Page overrides

### <page name>
- Differs from master in:
- Reason / decision source:

## 3. Decisions log
| Date | Decision | By | Source |
|---|---|---|---|
