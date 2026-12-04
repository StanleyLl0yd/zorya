# Development checkpoint — 2026-12-04

## Objective
Next usable Technical Preview. Z4 remains open; unrelated safe product work may proceed.
Published v0.1.0 remains immutable. No Alpha or general Web compatibility claim.

## Integrated baseline
- Protected signed main: `94530cdebe79534809fb7c20b4e0cc8ee49b3b1e`, tree
  `587f1522c61b1c471863c59cc42557abc0e4e86c`. Ruleset 22467045 ACTIVE, no bypass.
- [#207](https://github.com/StanleyLl0yd/zorya/pull/207) MERGED via protected squash;
  exact HEAD `22aa929f770bcdfed9bc0a3b9b9baae166a16695`, 12/12 checks PASS,
  RC 47337099490 26/26 steps PASS; CI 47337099254, Security 47337099242,
  CodeQL 47337099310, Dependency Review 47337099284 PASS.
  Main tree identical to reviewed head; branch retired.
- Exact-main push runs: CI 47338128604 PASS, RC 47338128438 PASS,
  Security 47338128483 PASS, CodeQL 47338128477 PASS. All four exact-main workflows PASS.
- #206 integrated secure Rarog pins and startup HTTP(S) navigation; previous signed
  main `9153bb12ec73bd3698ec03516e773932fba6579c` independently verified 4/4.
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

#207 adds native address entry, tab strip, clickable navigation, distinct Web viewport
and actual committed Rarog Origin status. Profile/tab/generation-bound chrome snapshots,
bounded deferred actions and navigation dispatch acknowledgement are integrated.
Three direct edges to already locked Windows packages; unchanged license inventory.
Hosted debug/release/packaged address smoke passed. Physical Windows tests pending.

## Active next slice
Branch `product/preview-root-scroll`, [#208](https://github.com/StanleyLl0yd/zorya/pull/208),
corrected HEAD `ac07f88a8aa29d6e8c385f584ea4e181ff9fbc2f`, tree
`0168764ccc1c460b0aad0686d98880c6c2089ea2`, from signed main above.
Windows RC 47339855657 PASS (26/26 steps), Dependency Review 47339855612 PASS;
CI 47339855654, Security 47339855649, CodeQL 47339855688 pending at checkpoint.
Public pinned Rarog
`View::scroll_root_by` supports vertical root scrolling without DOM input dispatch.
Candidate binds bounded coalesced wheel movement to exact presented profile, tab,
generation, viewport and Host-minted committed-document authority; revalidates live
document on worker; rejects stale/nonfinite/oversized input; clears pending movement
on transitions. Native address smoke exercises Web scrolling on tall HTTP fixture.
Portable regression checks actual translation and same-URL replacement/pending/closed
document rejection. Verify full exact-head CI and RC before protected squash.
No DOM events, links/forms, nested scrolling, horizontal wheel, IME or Clipboard claim.
No unmaterialized restored-tab activation or accessibility claim.
#16/#18 closed historical records do not establish input/title support in current pin.

#149 (reqwest) and #204 (actions) remain separate pending reconciliation. #203 Clipboard
design unmerged; #202 and Rarog #352 open. Clipboard stays deny-only. No upstream
implementation changes authorized by Zorya. No physical Windows verification or release.
Complete mandatory release audit, exact-main CI/security/RC/provenance, version/notes
and real browser scenario evidence before publishing. Container has git but no Cargo,
rustc or Windows runtime; use the existing GitHub Actions for verification.


## Following product slice (draft, dependent on #208)
Branch `product/preview-library`, [#209](https://github.com/StanleyLl0yd/zorya/pull/209),
derives from #208 corrected source `ac07f88a8aa29d6e8c385f584ea4e181ff9fbc2f`.
Candidate adds native History and Bookmarks panels, three entries per page, stable
entry ID + exact profile mutation revision + current page revalidation, canonical HTTP(S) reopening,
and Save/Remove on the exact presented committed remote document. Panels close on
neutral handoffs and do not overlay Web content. Windows unit layout/paging regression covers stale revisions, wrong page and unsupported
locations; extended native address smoke exercises Save,
bookmark reopening, history reopening and Remove through actual chrome hit tests;
all exact-head checks remain required before integration. Keep #208 separate;
retarget/reconcile after its protected squash, then verify exact candidate and review.
No physical Windows or release claim. No new dependencies or upstream changes.

## Verification update
#208 corrected rustfmt HEAD `13eb2503e58b838a2e416ace114d725f5da03653`, tree
`4e0acf9c94a3ef137822168ae8310f313b46f3d9`. Previous ac07 candidate RC,
Dependency Review, Security, CodeQL PASS; Windows CI failed Format only before
compile/tests (job 145072108330). Exact formatter corrections carried into this
library branch with ancestry preserved. Previous library RC 47341353719 PASS
26/26, artifact 15847530100. Review evidence: #209 comment 7413069729.
Fresh full verification required; no release or physical Windows claim.

## Following product slice: existing-profile picker and visible settings
Draft branch `product/preview-profiles` derives from corrected library candidate `6a2a20a9a90ec083b7341f16a7981859affb2d79`.
Adds visible Profiles and Theme controls, paged worker-discovered existing profiles,
exact catalog row and revision validation, and identity-bound existing-root preparation
before reading user data. Active-profile preference uses existing durable save lifecycle.
Portable regression covers wrong/missing identity and successful exact selection; hosted
profile-cycle and theme smoke paths now drive presented controls. No create/rename/delete,
Web theme or general input claim. No new dependencies, no Rarog change. All verification
pending; integrate #208 then #209 before reconciling/retargeting this draft to main.

Source review: use unique per-catalog row ordinals rather than truncated storage IDs;
clip profile status text to control width; reject stale missing/held profile roots with
visible failure without replacing the active profile; clear picker on catalog refresh.
Add row regression for active/disabled identity, stale revision, wrong page, and denial
of profile rows as navigation. Fresh CI/RC required.

## 2026-12-04 integration update
#208 integrated via protected squash, signed main `5f6ca8cc80f0ab8e1cd5b739956f45d451f2be73`,
tree `4e0acf9c94a3ef137822168ae8310f313b46f3d9`, identical to reviewed head.
Independent exact-main CI 47350375656, Security 47350375383, CodeQL 47350375365,
RC 47350375443 all PASS. #209 reconciled on main at df08c861; RC 47350487791,
Security 47350487609, CodeQL 47350487488, Dependency Review 47350487471 PASS;
Linux and MSRV PASS, Windows format failure job 145101304861. Corrected library head
`ef5948d9fc7e89c76d92694ab11f4676a4ab57df`, tree `4daa64d1c86cf8e7d8bd952d92ebeb17449c20ad`.
#210 previous exact-tree RC 47347615463 PASS 26/26. Carry forward all 22 formatter
hunks from library (adapt row label to existing profile-aware entry.text), reconcile
ancestry while retaining existing profile implementation. Fresh verification required.
No physical Windows acceptance, Rarog change, privileged capability or release.

## Profile selection reliability correction
An identity-bound existing-profile preparation now requires persisted metadata; it never
bootstraps a missing metadata record. Target data failures cancel the exact catalog
selection and report Profile unavailable while retaining the active profile; ownership
release failures and stale completions remain fatal. Added portable regressions for missing
metadata (no recreation) and invalid target settings, including lock reacquisition and
preservation of the active identity. Exact candidate verification pending.
