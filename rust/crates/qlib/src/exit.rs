//! The exit-code table (C-EXIT-1; 03-commands.md § 4). A command returns its code from `main`; only `q`'s
//! `main` calls `process::exit`.

/// Done / PASS.
pub const OK: i32 = 0;
/// Refused, failed, findings.
pub const FAIL: i32 = 1;
/// Bad use (`q kb`: also an error).
pub const USAGE: i32 = 2;
/// `q kb`: several nodes have this name.
pub const KB_SEVERAL: i32 = 3;
/// `q kb`: no node has this name.
pub const KB_NONE: i32 = 4;
/// `q flow task`: a STOP is pending.
pub const FLOW_STOP_PENDING: i32 = 4;
/// `q setup`: disk or arguments changed since `plan`.
pub const SETUP_CHANGED: i32 = 3;
/// `q setup`: rollback did not restore the same bytes.
pub const SETUP_ROLLBACK_MISMATCH: i32 = 5;
/// `q design` / `q video`: no browser found, or the browser prints nothing headless; `chart`: no SVG form.
pub const DESIGN_TOOL: i32 = 3;
/// `q design`: the HTML loads from the network or holds code, nothing written.
pub const DESIGN_UNSAFE_HTML: i32 = 4;
