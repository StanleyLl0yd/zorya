# Development checkpoint — 2026-12-04

## Objective
Next usable Technical Preview. Z4 remains open; unrelated safe product work may proceed.
Published v0.1.0 remains immutable. No Alpha or general Web compatibility claim.

## Integrated baseline
- Protected signed main `07c2c9db65d1704006db5a56a4f38fc5fc12ffe1`, tree `2f2ef498f2751fcc6a4387aaa97ca3e544e15010`.
  Ruleset 22467045 ACTIVE/no bypass. #210 MERGED via protected squash;
  reviewed head f63a38b9dc89759c20686039d173d3b292377665 had 12/12 checks PASS,
  RC 47356974314 26/26, CI 47356974511, Security 47356974459, CodeQL 47356974577,
  Dependency Review 47356974339 PASS. Exact integrated tree matches reviewed head.
  Independent exact-main push CI 47388091506 (all four jobs PASS), Security
  47388091630, CodeQL 47388091901, RC 47388091469 PASS.
- #209 previous signed main a2c87f97218592a44b79bb198e8fde3a21c89e6a independent
  CI 47356167384, Security 47356167414, CodeQL 47356166821, RC 47356167063 all PASS.
  #208 and #207 integrated; prior evidence in merged PRs and checkpoint history.
- Rarog #356 merged signed `55da9d3478cb260614e8788573d4fb4e60b9f592`;
  exact upstream main CI 47326451178, Security 47326451208, RustSec 47326451230,
  CodeQL 47326451157, Repository Full Audit 47326451108 all PASS.
- All eight direct Rarog pins coherent, url 2.5.9, form_urlencoded 1.2.3,
  quinn-proto 0.11.19, quinn-udp 0.5.16, Tokio 1.54.1.
  Actual Cargo resolution 47327636363 artifact 15838350532; lock blob
  bdfc13d728be7c98c4cd0d051c4c2852f72af5d1 (357 packages).
  Current Cargo.lock blob 15f4bda986047a4e5a3669d4ba9bd26f0c77bafe;
  no manifest/lock changes in #211.
  Reviewed Windows license inventory 246 dependencies/478 files, SHA-256
  39da23c00b58a75440d9ea09f6f8937d506a825107a3d093bf6d7ab96435e432.
  Four blocking RustSec vulnerabilities resolved. Three existing allowed warnings:
  rustix 1.1.4 RUSTSEC-2026-0486 (xattr unsoundness), yanked clipboard-win 5.4.1
  and pin-project-lite 0.2.17. No policy waiver. #205 and #193 closed superseded.
  Do not repeat resolution/license review without graph change.

## Browser behavior and next work
Integrated native Windows shell, DX12/Rarog presentation, tab activation/close,
HTTP(S) startup/navigation fixture, bounded native address entry, tab strip,
clickable navigation, actual committed Rarog Origin status, supported vertical root
scrolling, paged native history/bookmarks with committed-page Save/Remove, profile
settings/history/bookmark/session persistence and restoration, existing-profile
picker and native-window theme control. Hosted Windows smokes passed exact #210;
physical Windows acceptance pending.

## Active product slice
Branch `product/preview-profile-management` from exact signed main above. Native Profiles panel adds
New profile and inactive Rename controls and a bounded ASCII name editor with
Enter/Escape/Backspace/Ctrl+A. Separate chrome row remains outside the Web viewport.
No new dependency, engine change, active rename, deletion, or privileged capability.
Exact catalog revision/page/identity/metadata generation revalidated; existing worker
create/rename intents serialized, queue-full exact retry, shutdown drains submitted
work, ordinary target failures preserve active profile and ownership-release failures
are fatal. Rename no longer creates a missing root. Extend existing profile-cycle
native smoke to click New profile, enter name, submit, rename exact new identity and
then switch to it, checking persisted renamed name and clean visible session. Add
portable missing-root regression and Windows layout/editor/stale-target regressions.
#211 initial HEAD d9abf5d6f2f5038f7cee143d2575902b3be18b04: Linux portability
PASS, Windows primary job 145237127039 failed Format before compilation.
Applied all 29 exact rustfmt hunks in the three changed source files, plus exact
editor-target submit/cancel binding, conventional select-all, disabling unrelated
controls while editing, preserving profile selection in short windows, pagination
for smoke target lookup and associated regressions. Fresh exact-head checks/RC
required; do not treat initial-head results as verification of corrected head.

Then activate unmaterialized restored tabs via existing Rarog create_view and exact
activation/reload lifecycle, preserve committed location on failure; representative
real-site verification. #149/#204 separate, #203 Clipboard design unmerged, #202 and
Rarog #352 open. Clipboard remains deny-only. No upstream change authorized. MSRV
1.85, unsafe_code forbid. Full prerelease security audit, exact integrated CI/security/
RC/provenance, version/notes, representative browser scenarios and physical Windows
acceptance mandatory. No release. Actual execution environment Linux/git only,
no Cargo/rustc/rustfmt or Windows; use existing GitHub Actions.

## Following product slice — 2026-12-07
Draft branch `product/preview-restored-tabs` derives from #211 corrected HEAD `2dbcb73ef78146cb72c50f486ed7f709f279aa30`.
#211 prior exact RC 26/26, Linux/MSRV/Security/CodeQL/Dependency Review PASS;
three remaining formatter hunks corrected; new RC 47775869163, CodeQL 47775869131,
Dependency Review 47775869127 PASS, CI 47775869330 and Security 47775869154 pending
at inspection. Keep #211 separate and integrate only after full verification.
Candidate lazily materializes native-window restored tabs on selection/cycle/active-close
fallback, checks exact profile/window/tab/activation before committing, preserves persisted
locations and old active selection on creation failure, replays via Reload, and delays target
frame until dispatch acknowledgement. Extends two-run native session smoke with two saved
background tabs, actual selection, lazy close fallback and cycling. No dependencies, engine,
workflow, privilege or policy changes. All candidate verification pending; reconcile after
#211 protected squash. Physical Windows acceptance and full prerelease audit remain mandatory.
