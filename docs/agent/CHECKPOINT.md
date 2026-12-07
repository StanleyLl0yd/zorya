# Development checkpoint — 2026-12-07

## Objective
Next usable Technical Preview. Z4 remains open; unrelated safe product work may proceed.
Published v0.1.0 remains immutable. No Alpha or general Web compatibility claim.

## Previous integrated baseline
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

## Integrated profile management — 2026-12-07
#211 protected squash main `24c163c031334aadd54ba67acc7ae19527895726`, tree
`70e518e760e1d5adf6556ef71c9519b89312a6f7`, signed VERIFIED, same reviewed tree as
`2dbcb73ef78146cb72c50f486ed7f709f279aa30`. All 12 checks PASS (CI 47775869330,
Security 47775869154, CodeQL 47775869131, Dependency Review 47775869127,
RC 47775869163). Independent main CI 47795837772, Security 47795837708,
CodeQL 47795837651, RC 47795837601 pending.
Native New profile and inactive Rename, bounded ASCII editor, exact identity and
metadata-generation checks, serial worker and shutdown drain, missing-root refusal,
preserved active session. Hosted profile-cycle smoke passed. No active rename or deletion.

## Active product slice
#212 branch `product/preview-restored-tabs` reconciled with integrated #211 without
rewriting history. Previous exact head `a859a748e0f6d81f99de623c68280aa3b4aeac0e`: RC 47780378370
26/26 PASS including native session restore, Security 47780378378, CodeQL
47780378299, Dependency Review 47780378344, Linux and MSRV PASS; Windows primary
146500328076 failed Format only (remaining checks skipped). Applied all four exact
formatter hunks, retaining existing behavior; rerun full candidate gates.
Lazy View materialization on restored-tab selection/cycle/active-close fallback;
exact profile/window/tab/activation revalidation, preserved committed locations and
old selection on creation failure, Reload and dispatch acknowledgement before target
render. Two-run native session smoke drives actual selection, fallback and cycle.
No dependency, engine, privilege, workflow or policy change.
Next verify independent main, exact #212 gates and targeted review, then protected
squash and independent main verification; representative real-site verification next.
Z4 OPEN, Clipboard deny-only, #149/#204 separate, #203 design unmerged,
#202 and Rarog #352 open. No upstream change authorized. MSRV 1.85, unsafe_code forbid.
Full prerelease audit, exact integrated CI/security/RC/provenance, release notes,
representative browsing scenarios and physical Windows acceptance mandatory. No release.
Use existing hosted GitHub Actions; physical Windows unavailable.
