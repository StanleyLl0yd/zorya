# Development checkpoint — 2026-12-04

## Objective
Next usable Technical Preview. Z4 remains open; unrelated safe product work may proceed.
Published v0.1.0 remains immutable. No Alpha or general Web compatibility claim.

## Integrated baseline
- Protected signed main: `9153bb12ec73bd3698ec03516e773932fba6579c`, tree
  `6933b3c5c7d1868ea0e24dc633897f01a0a30426`. Ruleset 22467045 ACTIVE, no bypass.
- [#206](https://github.com/StanleyLl0yd/zorya/pull/206) MERGED via protected squash;
  exact HEAD `fe30c705c9ce354168ba0d0f61d883b8b9a5d7f9` 12/12 checks PASS,
  main tree identical to reviewed head. CI 47328961753, Security 47328961741,
  RC 47328961744, CodeQL 47328961813, Dependency Review 47328961769.
- Main independent push runs: CI 47329895792 running, Security 47329895809 PASS,
  RC 47329895795 PASS, CodeQL 47329895801 PASS. Read current exact-main evidence.
- Rarog #356 merged signed `55da9d3478cb260614e8788573d4fb4e60b9f592`;
  exact upstream main CI 47326451178, Security 47326451208, RustSec 47326451230,
  CodeQL 47326451157, Repository Full Audit 47326451108 all PASS.
- All eight direct Rarog pins coherent, url 2.5.9, form_urlencoded 1.2.3,
  quinn-proto 0.11.19, quinn-udp 0.5.16, Tokio 1.54.1.
  Actual Cargo resolution 47327636363 artifact 15838350532; lock blob
  `bdfc13d728be7c98c4cd0d051c4c2852f72af5d1` (357 packages).
  Reviewed Windows license inventory 246 dependencies/478 files, SHA-256
  `39da23c00b58a75440d9ea09f6f8937d506a825107a3d093bf6d7ab96435e432`.
  Four previously blocking RustSec vulnerabilities resolved. Three existing allowed
  warnings remain: rustix 1.1.4 RUSTSEC-2026-0486 (xattr unsoundness), yanked
  clipboard-win 5.4.1 and pin-project-lite 0.2.17. No policy waiver or change.
- #205 CLOSED superseded: all seven changed blobs identical to integrated main.
  #193 CLOSED superseded: Tokio 1.54.1 registry checksum identical.
  Do not repeat resolution or license review without a dependency graph change.

## Browser behavior and next work
Native Windows shell, DX12/Rarog presentation, tab activation/close, HTTP(S) fixture,
keyboard navigation commands, profile/history/bookmark/session persistence and restoration,
bookmark toggle, profile cycle, color scheme. Integrated `zorya.exe --open <URL>`
uses the active restored tab and bounded canonical HTTP(S) validation; portable tests and
hosted Windows HTTP startup smoke passed. Physical Windows tests not performed.

Active next topic branch: `product/preview-native-chrome`, based on signed main above.
No native chrome implementation yet. Highest-value slice is trusted browser-owned address
entry, tab strip and navigation controls, separate Web viewport/input region. Use the existing
BrowserApp, WindowChromeSnapshot, TabStripSnapshot, AddressBarState and navigation worker,
not duplicate state. Existing `src/lib.rs::validate_startup_location` supplies the exact HTTP(S)
validation policy to reuse for user-entered addresses; preserve stable tab/profile ownership
and presentation generation, fail closed for unsupported schemes and stale events.
The pinned Rarog public Windows GPU device exposes device/queue, surface acquisition, and
compositor staging texture. A single-device product compositor is feasible in principle;
keep Web pixels clipped to content-only viewport and chrome independently owned.
No toolkit selected or dependencies added: egui-wgpu 0.32.x uses WGPU 25; 0.33 uses WGPU 27
and raises MSRV. native-windows-gui 1.0.13 external HWND wrapping is documented as unsafe
and its release is old. Do not rely on that apparent safe signature to bypass safety policy.
Prefer a narrow reviewed compatible UI adapter; do not introduce a second GPU stack,
title-bar imitation, or Web content as privileged UI. Preserve unsafe_code = "forbid",
MSRV 1.85 and the branding. Do not restart completed dependency integration.

#149 (reqwest) and #204 (actions) remain separate pending reconciliation. #203 Clipboard
design unmerged; #202 and Rarog #352 open. Clipboard stays deny-only. No upstream
implementation changes authorized by Zorya. No physical Windows verification or release.
Complete mandatory release audit, exact-main CI/security/RC/provenance, version/notes
and real browser scenario evidence before publishing. Container has git but no Cargo,
rustc or Windows runtime; use the existing GitHub Actions for verification.
