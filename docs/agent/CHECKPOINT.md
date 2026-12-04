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
- Main independent push runs: CI 47329895792 PASS, Security 47329895809 PASS,
  RC 47329895795 PASS, CodeQL 47329895801 PASS. All four exact-main workflows PASS.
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
Native chrome candidate [draft #207](https://github.com/StanleyLl0yd/zorya/pull/207): browser-owned two-region composition on the existing
WGPU 26 DX12 device, system font glyph rasterization using already locked font-kit and
pathfinder_geometry packages. BrowserApp owns tab and address state; frame snapshots are
bound to exact profile, tab and presentation generation. Visible controls, bounded ASCII
address editing and HTTP(S) submission use the existing navigation and presentation
handoff. The Web staging texture is rendered only inside its separate viewport; the
status row uses the current Rarog Host-minted canonical Origin rather than the address edit.
Only three direct Windows dependency edges were added, no package version changed.
First candidate `106f6639506d8cca90416e20048302610dc02b9b`: Windows RC 47336159820 PASS
(locked resolution, unchanged license inventory, release/packaged native address smoke).
CI 47336160284 failed rustfmt; MSRV 1.85 passed. Security 47336159506, CodeQL 47336159851,
Dependency Review 47336159642 are recorded in the PR. Applied all 48 exact rustfmt hunks,
resumed redraw after cancel acknowledgement and clear cached chrome on view switch.
Verify corrected exact HEAD, including full CI and RC. Current SHA/run IDs are in #207. Native address smoke is wired into developer CI, Windows RC and release
verification, with isolated profile state. A bounded command-dispatch acknowledgement
prevents chrome redraw from racing an occupied navigation command slot. 
Next: finish verification and fix findings; explicitly test click/keyboard and actual
real-machine rendering. Restored unmaterialized tabs remain unavailable, no clipboard,
IME, Web input or accessibility claim. Preserve MSRV 1.85, unsafe_code = "forbid",
all mandatory gates and branding. Do not restart completed dependency integration.

#149 (reqwest) and #204 (actions) remain separate pending reconciliation. #203 Clipboard
design unmerged; #202 and Rarog #352 open. Clipboard stays deny-only. No upstream
implementation changes authorized by Zorya. No physical Windows verification or release.
Complete mandatory release audit, exact-main CI/security/RC/provenance, version/notes
and real browser scenario evidence before publishing. Container has git but no Cargo,
rustc or Windows runtime; use the existing GitHub Actions for verification.

## 2026-12-04 — native chrome integrated; root-scroll candidate
- Protected signed main `94530cdebe79534809fb7c20b4e0cc8ee49b3b1e`, tree `587f1522c61b1c471863c59cc42557abc0e4e86c`. #207 MERGED, branch retired; exact head 12/12 checks PASS, RC 26/26 steps PASS. Exact-main CI 47338128604, RC 47338128438, Security 47338128483, CodeQL 47338128477 pending at branch creation. Rarog pin unchanged.
- Active branch `product/preview-root-scroll`: vertical wheel root scroll through public Rarog View::scroll_root_by, bounded one-slot coalescing, presented document authority and geometry checks, exact live revalidation, portable stale-document regression and extended native address smoke. No DOM events, links/forms, nested scrolling, horizontal wheel, Clipboard, IME or physical Windows support claimed. Verify full exact-head matrix, then integrate only if green. No Rarog changes.
