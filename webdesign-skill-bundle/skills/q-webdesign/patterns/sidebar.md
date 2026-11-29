# Sidebar and navigation

PROPOSED pattern; source context: Cirrel navigation/Appearance, research evidence route-000 and route-077. Later browser evidence confirms light sidebar256→84px; exact duration and true mid-flight reversal remain UNKNOWN because locator stability waits and sparse samples limit timing attribution.

Purpose: retain location and a predictable route hierarchy. Anatomy: brand/home, grouped links, current-page indicator, search, compact control, account/theme utilities. Do not make every group a disclosure if it obscures common destinations.

Light/dark: surface, text, muted, border and interactive semantic roles; active item adds aria-current="page" and a visible shape. Preserve contrast in rail tooltips and overlay scrims.

Responsive: wide sidebar is 240px in the example and rail 76px (PROPOSED, distinct from Cirrel measurements). A single grid column animates; main has min-width:0. Below 768px use a modal navigation dialog, not an offscreen focusable aside. The trigger has aria-controls/aria-expanded; hidden navigation is display:none or inert.

States: expanded, rail, current, hover/focus, mobile closed/open. Retain accessible link names when text is visually clipped. Do not persist desktop rail preference as mobile drawer-open state. Close the drawer on route selection and return focus on cancellation; native dialog handles containment.

Motion: 280ms shell column transition with optional label opacity; interrupt/reverse from current width. Mobile panel translation/opacity uses disclosure timing. Reduced motion shows final geometry immediately. Width causes layout: profile if the content tree is large, and do not combine a width change with per-child stagger.

Implementation: examples/Sidebar.tsx is a typed React component; dashboard.html/dashboard.js supply the plain/native-dialog version. Keep routing and account actions in the host. Test quick double-toggle, route change during animation, 390px, 768px, 200% zoom and keyboard focus.

Evidence: Research pack `evidence/cirrel/route-000.png`, `route-077.json`; reference design observed/verified, implementation proposed. Example pixels/timings are not source measurements.

Effects: E-SB-1 rail collapse, E-SB-2 mobile drawer, E-SB-3 current-item indicator; frosted glass tier — see [effects catalog](../references/effects-catalog.md). Optional.
