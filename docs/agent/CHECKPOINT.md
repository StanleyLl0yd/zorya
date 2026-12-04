# Development checkpoint — 2026-12-04

## Objective
Next usable Technical Preview. Z4 security remains open; unrelated safe product work may proceed
in parallel. Published v0.1.0 remains immutable. No Alpha or general Web compatibility claim.

## Integrated baseline and active candidates
- Protected signed main: `64f3892d54bb743c566c30880182501cf67b3e01`, tree
  `86695f0daa0ed39f7f0330d3a7c9d73075505697`. Ruleset 22467045, active, no bypass.
- Main Rarog pin: `331689e7dff02a556d0b96530178def821056e20`.
  Main Cargo audit has four confirmed vulnerabilities; do not release this baseline.
- Rarog #356 merged signed `55da9d3478cb260614e8788573d4fb4e60b9f592`:
  exact PR head `e9036b4101148734ed082d2264ac09b0c678d81e` 16/16 pass;
  exact-main RustSec (workspace and fuzz), Repository audit, Security Gate, MSRV,
  Windows and SpiderMonkey checks pass; Linux and Analyze Rust still running at checkpoint.
  CI 47326451178, Security 47326451208, RustSec 47326451230, CodeQL 47326451157.
  No upstream implementation changes by Zorya.
- [#205](https://github.com/StanleyLl0yd/zorya/pull/205), draft
  `38b5074c02c60a857cba28883552010c00ef34bd`, tree `87a4623e7fcea9ebcae386e3c685bfeae2c84ceb`.
  All eight direct Rarog pins updated coherently, url 2.5.9, form_urlencoded 1.2.3,
  quinn-proto 0.11.19, quinn-udp 0.5.16, Tokio 1.54.1.
  Actual Cargo resolution 47327636363 artifact 15838350532, exact lock blob
  `bdfc13d728be7c98c4cd0d051c4c2852f72af5d1` (357 packages).
  Temporary read-only workflow removed. Complete lockfile delta reviewed.
  License inventory artifacts 15835162802 and 15838136031 compared; all shared
  evidence unchanged except exact Rarog source revision, updated versions retain license
  hashes, new packages have complete evidence; reviewed 246 dependencies/478 files,
  SHA-256 `39da23c00b58a75440d9ea09f6f8937d506a825107a3d093bf6d7ab96435e432`.
  Mandatory RC assertion unchanged. Current runs: CI 47328380193, Security 47328380159,
  RC 47328380168, CodeQL 47328380164, Dependency Review 47328380214.
  Gitleaks, CI Supply Chain, Dependency Review pass; other checks pending.
- [#206](https://github.com/StanleyLl0yd/zorya/pull/206), draft,
  `product/preview-startup-navigation`: this merge commit combines the product
  head `8f9307a37f92c8563f8cb47e5b3e34469e9ad4b0` with the exact security candidate above, using disjoint reviewed
  file changes. Source product code unchanged by merge; no protected main write.
  Prior product exact-head CI 47324835608, RC 47324835610, CodeQL 47324835588,
  Dependency Review 47324835587 pass; Security 47324835609 failed on old dependencies.
  New combined candidate requires its own full exact-head checks. Read actual head and
  runs from #206; this checkpoint cannot contain its own commit hash.
  Prefer merging the combined verified #206 once all applicable gates pass, then close
  superseded #205/#193 only after confirming equivalent integrated changes; if #205 is
  integrated first instead, reconcile #206 against actual main without rewriting history.

## Actual browser behavior and limits
Native Windows shell, DX12/Rarog presentation, tab activation/close, HTTP(S) fixture,
keyboard navigation commands, profile/history/bookmark/session persistence and restoration,
bookmark toggle, profile cycle, color scheme. #206 adds `zorya.exe --open <URL>`
with portable URL/CLI rejection tests and shared native HTTP smoke; hosted Windows and
RC passed at prior product head. Full visual address bar/tab controls, interactive Web input,
title observation, general downloads and real-site compatibility remain incomplete/unmeasured.
No physical Windows verification. No local Cargo or network-accessible local checkout;
use connector and existing GitHub Actions.

## Remaining work
1. Inspect exact combined #206 checks and independent #205 evidence. Fix genuine
   compatibility/verification defects, retain all gates. Require zero blocking RustSec
   advisories; review remaining allowed warnings (rustix, clipboard-win, pin-project-lite).
   Confirm exact Rarog post-merge gates before integrating. Verify protected main after squash.
2. #149 (reqwest) and #204 (actions) remain separate pending reconciliation; #193 (Tokio)
   superseded only once 1.54.1 is integrated. #203 Clipboard design remains unmerged; #202
   and Rarog #352 open. Clipboard stays deny-only; do not enable unsupported engine features.
3. Next product slice: actual native browser-owned address entry, tab strip and navigation
   controls, with a separate trusted viewport/input region. Use a reviewed safe UI
   approach compatible with existing WGPU 26 and MSRV 1.85. egui-wgpu 0.32.x requires
   WGPU 25; 0.33+ raises MSRV and uses newer WGPU. Do not introduce a second GPU stack,
   title-bar imitation, or Web content masquerading as privileged UI.
4. Verify real browsing scenarios and physical Windows as required. Complete mandatory
   release audit, exact-main CI/security/RC/provenance and version/notes before publishing.
