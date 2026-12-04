# Development checkpoint — 2026-12-04

## Objective

Product-oriented next Technical Preview. Z4 security remains open; unrelated safe product work
may proceed concurrently. Historical v0.1.0 stays immutable. No claim of Alpha readiness.

## Canonical state at branch preparation

- Protected signed main: `64f3892d54bb743c566c30880182501cf67b3e01`, tree
  `86695f0daa0ed39f7f0330d3a7c9d73075505697`. Ruleset 22467045, active, no bypass.
- Pinned Rarog: `331689e7dff02a556d0b96530178def821056e20`.
  Inspected upstream main `3b5747bdaec91a9505f93e6ff94ad6ca0d5a44d4` (R6.10 foundation).
  Both pin exact url 2.5.7; neither inspected embedder exposes a Clipboard permission event.
- Verified baseline: native Windows shell, DX12/Rarog presentation, stable tab activation/close,
  HTTP(S) document fixture, keyboard navigation commands, profile/session/history/bookmark
  persistence and restoration, bookmark toggle, color scheme and profile cycling. Full native
  address/tab controls, interactive Web input, title observation, general downloads and real
  site compatibility are incomplete or unsupported. Hosted Windows smoke is not physical testing.
- #203 documentation-only Clipboard contract: historical exact-head 11/11 pass, not merged;
  #202 and upstream Rarog #352 open. Clipboard remains deny-only. No upstream change authorized.
- #149/#193 dependency PRs have stale bases and failed license inventory gate; #204 CI updates
  has Security failure. Reconcile rather than merge stale or unverified work.

## Active work

- [Security PR #205](https://github.com/StanleyLl0yd/zorya/pull/205), draft,
  head `2393d7093d469a891c0e24d827f917c645265f82`. Official registry-confirmed
  quinn-proto 0.11.19 and quinn-udp 0.5.16 lock update (unchanged dependency/feature declarations).
  [Audit](https://github.com/StanleyLl0yd/zorya/actions/runs/47323347263/job/145008139587):
  three QUIC advisories absent; one vulnerability remains (RUSTSEC-2026-0592, url 2.5.7).
  Four allowed warnings: rustix, tokio unsound; clipboard-win, pin-project-lite yanked.
  [RC](https://github.com/StanleyLl0yd/zorya/actions/runs/47323347267/job/145008138731):
  exact source, expected dependency/evidence counts 235/450 unchanged but inventory digest differs.
  Do not simply copy the observed digest; review the full license evidence first.
  Original HEAD Windows/Linux/MSRV/CodeQL/Dependency Review passed. Latest head
  `3b15892e24afe78d71a2ed413e126cd7b42251bd` adds complete canonical TSV evidence retention
  to existing RC preflight without weakening the assertion. New CI 47324677911, Security
  47324677916, RC 47324677919, CodeQL 47324677942, Dependency Review 47324677974; pending
  at checkpoint. Obtain and review the retained inventory before any baseline change.
- Active branch `product/preview-startup-navigation`: this checkpoint's commit implements
  `zorya.exe --open <URL>` with portable URL/CLI rejection tests and the existing Windows
  HTTP smoke exercising the same startup dispatch path; adds strategy and release roadmap.
  The branch does not change manifests, lockfile, Rarog or workflows.
  Draft #206. Original head `9dde40fbde36e6de78956b201996116d0832722a` compiled on Linux
  and passed MSRV; Clippy failed on items_after_test_module. Moved the test module to the end
  of lib.rs without changing behavior. Original CI 47324332362, RC 47324332715,
  Security 47324332420, CodeQL 47324332466, Dependency Review 47324332365. Read the new
  exact-head runs from the PR, not the superseded revision. No successful native smoke claimed.
- No local Cargo, Windows machine, or network-accessible local Git checkout. GitHub connector
  and Actions are available. No local or physical Windows validation claimed.

## Next actions

1. Reconcile exact-head checks on both development PRs; fix implementation errors without
   waiving security. Recover full reviewed license inventory evidence before baseline update.
2. Resolve RUSTSEC-2026-0592 through a verified upstream revision with fixed url >=2.5.9;
   obtain explicit authorization before changing Rarog. Reevaluate exact engine update and
   other dependency warnings; never bypass the advisory.
3. Independently implement actual native address entry/tab strip/navigation controls, using
   existing product models and trusted native input, not a title-bar or Web-content imitation.
   Confirm real Windows user scenarios and profile durability. Integrate supported Web input
   and resources only via verified Rarog contracts; keep unsupported Clipboard denied.
4. Complete all mandatory integration, security and RC gates, exact-main verification and
   representative browsing/physical Windows evidence before publication. Review upcoming preview
   scope and version, use established release workflow; no public publication yet.
