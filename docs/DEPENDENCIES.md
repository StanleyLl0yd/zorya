# Dependencies

## Rarog Web Engine

Zorya consumes public Rarog crates from:

https://github.com/StanleyLl0yd/rarog

The dependency is pinned to exact commit:

`8c6b12cb4fb99e8e35204bc166719571fe20335d`

`rarog-compositor`, `rarog-engine`, `rarog-fetch`, `rarog-host`, `rarog-resources`, `rarog-types`, and `rarog-url` are portable integration dependencies. On Windows, Zorya additionally uses `rarog-compositor-wgpu` and `rarog-platform-windows` for the public GPU/presentation boundary. Every Rarog crate uses the same exact revision.

Windows browser chrome directly uses the already resolved `wgpu 31.0.1`, `font-kit 0.14.3` and `pathfinder_geometry 0.5.1` packages. It shares the existing DX12 device and uses installed system fonts through safe APIs; no second GPU stack or separate browser-chrome font bundle is introduced. Rarog #361 now embeds DejaVu Sans Mono and DejaVu Sans for document glyph painting; the packager retains the exact nested LICENSE-DejaVu.txt from the resolved rarog-paint crate in the canonical license inventory and fails on incomplete bundled font evidence. The root lockfile edges must pass Cargo locked validation and the unchanged Windows license-inventory baseline.

The native Windows shell also uses exact `winit = 0.30.13` and `pollster = 1.0.3`, matching the supported Rarog host boundary used by Zorya. `winit` is restricted to the Windows platform adapter and does not become browser-model identity. Safe winit window-handle access is thread-affine on Windows, so Rarog native-surface creation/replacement is performed on the event-loop thread while GPU-device initialization stays on the worker. `pollster` is used only on the render worker, never to block the UI event loop.

The bounded static PNG document-image adapter uses the existing locked png 0.17.16 and the already-resolved public rarog-resources crate; both are portable. No new package version is proposed. Require locked Cargo validation of the new root edge and the exact Windows inventory before integration.

Do not change any Rarog dependency to a floating main or branch dependency.

### December 2026 security integration

The candidate advances all eight direct Rarog pins together to the signed upstream remediation
commit from Rarog PR #356, retaining the existing Host/Fetch and View interfaces. The upstream
change fixes url 2.5.7 to 2.5.9 (RUSTSEC-2026-0592); the lockfile also retains the corrected
QUIC versions and updates Tokio to 1.54.1. Cargo's actual locked graph is retained from
candidate resolution run 47327636363 (artifact 15838350532).
This is an integration candidate, not an assertion of newly supported Web APIs. Newly resolved
Rarog storage, accessibility, IPC, worker and media dependencies must pass the full browser
verification and reviewed Windows license inventory before merge. Clipboard remains deny-only.

### December 2026 readable document text integration

Rarog #361 merged at `9f8dc3d8ad38eaa3a6828a0ca4262bbe51da168d`, replacing text placeholders with antialiased glyph outlines via the existing View/frame boundary. The engine includes DejaVu fonts and uses its OpenType shaper with skrifa and zeno. CSS family matching and proportional advances remain outside this bounded preview. Regenerate the lock from Cargo, review every resolved change and the Windows license inventory, and require upstream and downstream exact-main verification. Physical Windows acceptance remains separate; a distinct-pixel regression is not proof of readable native presentation.

### Graphics integration candidate

Rarog #320 requires Rust 1.87 and queue-based presentation. Resolve both gpu-allocator and wgpu-hal with windows 0.62.2. The lock also updates rustix to 1.1.6 for RUSTSEC-2026-0486.

Windows [run 49573724043](https://github.com/StanleyLl0yd/zorya/actions/runs/49573724043), artifact 16894209725, produced 262 dependencies and 513 evidence files. Independent reconstruction reproduced the previous 251/490 baseline and the new TSV byte for byte (SHA-256 `41f0b630eae6a24b21fdb486899e7ce7b7aacb3b460c3956a44402929128be56`). The Windows graph removed 39 and added 50 package/version pairs. All 212 retained pairs had identical license declarations and evidence hashes. All 233 registry archives matched Cargo checksums. The 29 Rarog packages share the signed engine revision. New naga and wgpu crates include their own license texts.

### Previous 0.3.0 engine integration

All eight exact Rarog pins advance to `838ac707b523ef39c8e9ab2bc0ac4f0699d7ff46`, independently verified upstream. The Cargo-generated lock from run 49259449927 (artifact 16737379499) changes only the 29 Rarog source revisions and four dependency edges to already-resolved packages. No registry package version or package count changes. The Windows license inventory retains 252 dependencies and 491 evidence files; all 747 canonical lines match the prior reviewed manifest after normalizing the Rarog revision in 117 source identity rows. The reviewed digest changes from `644fab5ad113641a0d8f451a56ea128003d0970f22118be836f69447be4bf0c7` to `d50b91fb311f78a328196847fe93a1b308e5c8b747f7a6744033c3a6c51affcf`. Integration tests and full native qualification remain required. Web resource/script capabilities are not implicitly enabled by this dependency update.

### Network and TLS refresh for 0.3.0

The targeted Cargo resolution in run 49275665439 updates 23 registry packages, including reqwest 0.13.5, Tokio 1.54.2, rustls 0.23.49 and the previously yanked pin-project-lite and serde family. It removes fs_extra; no new package identity is introduced. Cargo-generated lock blob `af57aa191a6288e88c0ac9fdb63e28853cd3df72` is retained exactly. The Windows inventory changes from 252 packages / 491 evidence files to 251 / 490. Complete 747-to-745-line manifest review confirmed unchanged declared license expressions and all retained license file contents except base64 LICENSE-MIT, whose upstream v0.23.1 copyright notice changes from 2015 Alice Maz to 2025 Alice Maz, Marshall Pierce; both exact file hashes verified against the upstream tags. Reviewed digest `5a48a270630cdf72c18c70b7d48972091580a893db306b48fa603a2c0c092d36`. All native, MSRV, security and package gates remain required; no transport policy or Rarog pin change.

### Windows build tool refresh

The find-msvc-tools 0.1.12 to 0.1.18 update (#241) passed all five checks on the previous dependency graph. Its reviewed three-row version-only license delta was verified against RC run 49272250980, and the corrected RC run 49275458237 passed. On the integrated network/TLS graph (252 / 491 reduced to 251 / 490 by #246), the same three version changes reproduce the expected combined 745-line manifest with SHA-256 `7bfb20db385945c63163e0bf6d935fad39762101d7bc3408318f36da9401245b`. Both license file hashes are unchanged; the package and evidence counts stay at 251 / 490. The exact previously generated single-package lock delta is applied to the current lock, with fresh locked Cargo, MSRV, native and packaging validation required before integration. No license check is bypassed.

### Windows clipboard dependency refresh

The clipboard-win 5.5.0 registry archive was verified in run 49284667219 (artifact 16751920716): non-yanked registry version, matching archive SHA-256 `9b76efc7832e7f5d7c01ab24ca5cd8041a47dd58e2f6054bfb53a815a2b4bf6f`, clean `.cargo_vcs_info.json` pointing to upstream `a71229f8eab05000491982a0e6b4b3e66b3e0c6c`, BSL-1.0, and no license file in the archive. The exact upstream LICENSE blob `36b7cd93cdfbac762f5be4c6ce276df2ea6305c2` is identical to the reviewed 5.4.1 text. Replace the version-specific override and its provenance, not the license text. Apply the exact one-package Cargo-generated lock delta (clipboard-only lock blob `5fb56295d734509ad43221a8e28657546b3fd4e8`) alongside the reviewed find-msvc-tools update. The current network plus MSVC inventory was confirmed by RC 49286663801. Recomputed the combined 745-line Windows inventory with the three clipboard rows changed; Windows checkout CRLF hashes of the previous source-controlled files independently match the actual manifest. New expected digest `75030083c7733eeb1b37c153c9a6744432bb4953e72e0b4fa9e8f6123cc445f0`, 251 packages / 490 evidence files. Combined locked Cargo, MSRV, RustSec, native and packaging validation remain required. This replaces the last yanked version from the initial 363-record review without adding clipboard access or changing Web permission policy.


### Compatible dependency resolution candidate

Run 49611407324 resolved the full locked graph using Cargo's Rust 1.87 compatibility fallback. The generated lock blob `815e3bf9a70b7c93775f4c6add61466c7ccc9100` contains 376 records, with 95 added and 92 removed relative to the 373-record baseline. All 346 candidate registry entries matched registry checksums and were not yanked. Of these, 263 match the latest observed stable release and 83 remain older. The full inventory is retained in [#243](https://github.com/StanleyLl0yd/zorya/issues/243#issuecomment-7745223290). ICU 2.2 is compatible with the current MSRV; ICU 2.4 requires Rust 1.88. Actual Windows license evidence and incoming dependency constraints are collected in run 49613421040. The candidate must not be merged until the entire changed license inventory and remaining version deferrals have been reviewed, locked Cargo validation and the full qualification gates pass. This registry resolution was obtained at the preceding Rarog revision and introduces no independent GPU-stack upgrades.

The subsequent Windows diagnostic 49613421040 resolved all 376 packages and retained their actual incoming manifest requirements, but correctly failed license preflight: pathfinder_simd 0.5.7 ships no discoverable license or notice. No new license baseline was accepted. The subsequent diagnostic 49627667961 validated the exact combined locked graph, verified the 0.5.7 archive checksum and resolved the already-reviewed 0.5.6 using Cargo. The generated lock blob `0cfc9f4664ff4a0eb19b41229dbcbd329a0e075b` is applied exactly before the root-only 0.3.0 version edit. No other dependency changes. The 376-record graph has 94 added and 91 removed registry records relative to main. The new Windows canonical inventory has 262 packages and 514 evidence files, SHA-256 `b3fc9a2f10cf827e67a86a72015471ac47bc2e3651210532bebddda06163dca0`. Independently compared the downloaded old and new artifacts against their recorded digests: 199 retained version pairs have unchanged declared license expressions and file hashes; 63 replaced pairs, of which 60 have unchanged license text/expressions and three required actual source-text review (lazy_static, siphasher and new utf_types; tinyvec_macros removed). The old baseline correctly rejected the new inventory. Final text-evidence run 49649953546, job 152919708129, verified all five exact registry archives against Cargo checksums, validated the 0.3.0 locked graph (blob `eb44c85060904f3bb85752a3294877d2eed17f13`) and reproduced the same canonical inventory byte for byte. Downloaded evidence artifact 16930243527 SHA-256 `952a6e127eca2bc4525a8c874da15c1fad5dd8e81b80fe9b4ae13b6d9b3550a0` matches the recorded digest; previous combined artifact 16923215374 SHA-256 `a11fcb9cbb49d4209b0208e76631c839372c752900b3a65453c0def25197ed9b`. Actual text review: lazy_static 1.5.1 removes the prior copyright line from its MIT file, but the separately offered Apache-2.0 license is byte-identical; rely on the Apache-2.0 alternative, retain both supplied license texts and any applicable notices. Do not invent a replacement copyright notice. siphasher 1.0.5 retains identical COPYING (copyright attribution intact), includes both full license texts and normalizes the dual-license expression. New utf_types 1.0.0 ships the full Apache-2.0 and Mozilla Foundation MIT texts. All changed evidence hashes match the canonical manifest. The new reviewed baseline is therefore 262/514 with digest `b3fc9a2f10cf827e67a86a72015471ac47bc2e3651210532bebddda06163dca0`; the actual final release preflight must pass without any bypass. The additional 84th older record, pathfinder_simd 0.5.6, is retained specifically because 0.5.7 omitted license text. The 83 retained-version records have actual requirements in the diagnostic log; PSL is pinned exactly by rarog-url, not a freely updatable Zorya dependency. The PNG 0.18 migration remains separate from this qualified decoder integration.

### HTML document compatibility candidate

Rarog #371 preserves the HTML tree builder's document mode and uses ASCII case-insensitive ID and class matching only in full quirks mode. Exact upstream revision `070bd56a2d01fa252cbd03414b3e7b320e3a8bdc` passed all six independent workflows (CI 49595959505, Security 49595959621, Security Audit 49595959495, Full Audit 49595959487, CodeQL 49595959493, Selected WPT 49595993578). No upstream manifest or lockfile changes. The combined candidate substitutes the new revision in all nine direct pins (including PNG's rarog-resources edge) and all 29 resolved Rarog source identities of the Cargo-generated compatible registry graph. It retains the full #250 candidate tree and reconciles the one new root dependency edge. The combined lock was validated by Cargo in run 49627667961 and #250 is integrated into signed main `a02f9176c2be89638f795c69e273a6105100ca7d`. The root-only 0.3.0 version edit passed locked metadata and fetch validation in run 49649953546. Require reviewed final license evidence and all native gates before integration. The linked stylesheet fixture exercises legacy, standards and legacy replacement on one View, with actual paint and committed-context checks; it does not duplicate selector semantics in the browser.

### Next HTML/CSS compatibility candidate

The post-0.3.0 candidate advances all nine direct pins and 29 resolved Rarog source identities to signed upstream `8c6b12cb4fb99e8e35204bc166719571fe20335d` (PRs #373 and #374; all six independent upstream workflows PASS: CI 49732438373, Security 49732438269, CodeQL 49732438498, Security Audit 49732438407, Full Audit 49732437910, Selected WPT 49732458383). Upstream comparison has no manifest, lock or license-text change. Rarog implements attribute operators, HTML case rules, HTML-scoped hidden rendering and hidden form control behavior. Zorya only integrates the pin and adds linked-CSS paint/hidden-link hit-testing regression; no general form/input or new Web authority is enabled.

The candidate lock substitutes the exact Git source revision and leaves all other package/version/checksum/edge records unchanged. Actual locked Cargo validation is still required. Independently substituted the 234 old-revision occurrences in the previously verified canonical Windows TSV (29 Rarog package rows and 88 evidence rows, source revision appears twice per row); projected 262/514 digest `a145ee796181278d63f9f590611caca6fa87df5a79ae0f6b889650c8285ac364`. Require exact RC confirmation against this projected baseline before integration. Do not merge this branch into main before 0.3.0 publication; reconcile the actual protected base afterward.

### Upgrade procedure

1. Review the Rarog changes between the current and proposed revisions.
2. Confirm that the public embedder behavior used by Zorya remains compatible.
3. Update the exact Git revision for every Rarog crate in `Cargo.toml`.
4. Regenerate `Cargo.lock` and review the complete lockfile delta.
5. Run Windows-primary, Linux-portability and Rust 1.87 checks.
6. Require Dependency Review and the repository security/supply-chain gates to pass for the dependency delta.
7. Add focused integration coverage for any new or changed engine contract used by Zorya.

Do not copy Rarog source into this repository to work around an API limitation. Add the missing supported boundary upstream.

## GitHub Actions

Third-party actions must be pinned to immutable full commit SHAs. Do not use moving tags such as `v4` in committed workflow files. Checkout credentials must not persist by default, workflow permissions must be explicit and least-privilege, and `scripts/verify_ci_supply_chain.py` must remain a merge gate for workflow changes.

Windows CI uses GitHub's `actions/upload-artifact` at an immutable commit to retain the developer `zorya.exe` after the full Windows verification sequence and explicit binary build. The artifact is CI output only and is not a release, installer or signed distribution package.

The release-candidate workflow reuses immutable checkout/toolchain/upload actions and adds no packaging dependency. It follows the non-development packages reachable from Cargo's Windows x86-64 filtered `resolve` graph after the locked fetch, rather than treating every entry in the unfiltered metadata `packages` array as a Windows dependency. It then collects declared license/notice files from the resolved package sources. Candidate packaging fails if a dependency lacks both license metadata and discoverable license text. When a registry archive declares a license but intentionally omits its license file, an exact source-controlled copy may be stored under `third_party/licenses/<name>-<version>/` only with `ORIGIN.txt` recording the upstream package/version/source revision; the packager uses such a copy only when normal package-source discovery found no license text.

## General dependency policy

Add a dependency only for a concrete product requirement. Prefer small adapters around replaceable platform, UI and storage implementations and avoid allowing third-party types to become the browser authoritative cross-module state model.

Application lockfile changes are committed.

## Automated dependency security

Dependabot covers both Cargo and GitHub Actions dependencies on a weekly schedule. All direct Rarog crates and the exact `wgpu`/`winit`/`pollster` platform-coupled versions are excluded from independent Dependabot version bumps and updated together through reviewed integration. RustSec and Dependency Review still examine the resolved graph. `png` remains on the reviewed 0.17 line until a deliberate compatibility update.

The Security workflow runs RustSec `cargo audit` against the committed `Cargo.lock`, so dependency vulnerability detection does not rely on Dependabot alone. GitHub Dependency Review is a required pull-request gate and rejects introduced vulnerabilities at high severity or above; its license check is intentionally disabled because release packaging performs separate source/license-evidence validation.

Rust CodeQL and Gitleaks provide source and secret-scanning layers, while the CI supply-chain verifier enforces repository workflow policy. These controls are intentionally stack-specific; Zorya does not add Android/Gradle or other unrelated scanners.
