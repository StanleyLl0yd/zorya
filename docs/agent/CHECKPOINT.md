# Development checkpoint — 2026-12-16

## Public navigation remediation / 0.3.1 release (active)

- Owner requests ordinary 0.3.1 publication before physical retest (ledger #225
  comment7773766491). All technical gates and whole-tree audit remain required.
- Exact main36372d30e278b253c21356102e107dcf92af1604 independent CI49802916335,
  Security49802916168, CodeQL49802916146, RC49802916255 all SUCCESS.
- #258 head edbbbefa: five workflows PASS including public HTTPS; CI49803628740
  FAIL solely on closed loopback endpoint returning Timeout instead of Connection
  on Windows. Both are valid platform outcomes; constrain fixture to those two
  exact categories, retain deterministic deadline and authority tests. Bump only
  the root Cargo version to 0.3.1, update package README and release notes.
  No dependency versions, Rarog revision, proxy/TLS policy or workflows changed.
  Freeze other work. Reconcile full prior audited tree with exact candidate,
  review all changed paths plus workflow/dependency permissions; qualify PR,
  protected squash, verify exact-main four gates, then create publication ref
  only if tag/release absent. Do not claim physical issue #256 resolved.

- #257 protected squash integrated at signed main 36372d30e278b253c21356102e107dcf92af1604,
  tree b2e9e59703b92dc7a86c43bfeb3421b7bf9bcd6a. Exact PR candidate a0128051
  all five mandatory workflows PASS; public compatibility49798229979 also
  PASS on Example Domain, IANA reserved domains, RFC 9110 (3/3 fresh native
  presentations). Candidate artifact16998996715 available for physical testing.
  Independent main CI49802916335, Security49802916168, CodeQL49802916146,
  RC49802916255 all SUCCESS. No physical fix claim.
- Next: bounded transport deadlines and safe connection/timeout/response
  failure categories through existing Host contract; no routing, proxy, TLS,
  dependency, Rarog or privilege changes. Test actual local timeout/refusal,
  exact authority preservation and chrome categories. #256 remains open.

- Ordinary 0.3.0 published at exact 63a1e2eef99d17d28c784c1408b466aa6189d5b9;
  publication run49782401665 SUCCESS, immutable tag retained.
- Physical public browsing FAILED: owner screenshot retained Start/about:blank
  with Navigation failed. Issue #256 and ledger #225 comment7770723821.
  Do not infer transport vs engine cause or claim physical acceptance.
- Protected signed main 6b1e3ce84288c94d9b479eaea07f6f029e31c828 (#254),
  Rarog8c6b12cb4fb99e8e35204bc166719571fe20335d; CI49787200615,
  Security49787200395, CodeQL49787200552, RC49787200444 all SUCCESS.
- #255 bookmark polish draft retained, CI format failed; defer integration
  during navigation remediation. No competing source changes needed.
- Current slice: safe allowlisted navigation failure categories, failed-target
  edit/retry with committed address and origin unchanged, portable and native
  regression, public HTTPS workflow triggers on navigation changes.
  Exact CI/Security/CodeQL/Dependency Review/RC and external observations
  required; physical diagnosis outstanding. No dependency or upstream writes.

## Historical 0.3.0 publication remediation

Live qualification ledger: [#225](https://github.com/StanleyLl0yd/zorya/issues/225).
Owner authorizes ordinary 0.3.0 publication before physical acceptance, which
remains pending (comment 7767725033). No exception to automated or audit gates.

- Signed main ec3d846a24b8d0ea67ec2e40d84a36380258e942 integrated #252,
  independently CI49771193418, Security49771193225, CodeQL49771193414,
  RC49771193194 all SUCCESS. Final candidate artifact16986001928 verified.
- Publish Release 49777447203 attempts 1 and 2 failed before build:
  the per-workflow history query did not return the existing successful
  release-candidate.yml run for exact main. No tag or release created.
- Remediation: query paginated repository workflow history by exact SHA,
  require exact workflow path, main branch, push event, completed/success
  for all four gates. Keep fail-closed behavior and all permissions.
  No product/dependency or version changes. Require protected PR integration,
  fresh exact-main gates, final audit reconciliation, then nonforce advance
  existing release-publish/v0.3.0 branch to the new exact main if tag/release
  still absent. Verify actual publication and physical acceptance.
- Rarog upstream 8c6b12cb4fb99e8e35204bc166719571fe20335d independently
  qualified all six gates; #373/#374 improve attribute selectors and hidden
  content. Defer integration until 0.3.0 publication completes.

## Prior candidate evidence

## Current 0.3.0 candidate

Live qualification ledger: [#225](https://github.com/StanleyLl0yd/zorya/issues/225).
Published v0.2.0 remains immutable; 0.3.0 is not published.

- PNG #250 integrated by protected expected-head squash after all 12
  exact checks passed on 0b03ad6474636b74feffce671d3ea60e1efd6328.
  Signed main `a02f9176c2be89638f795c69e273a6105100ca7d`, tree
  88b16eefb80ed6dce7c84a7870f07a3a947c745c, matches tested synthetic
  merge. Independent CI49649331616, Security49649331753,
  CodeQL49649331618 and RC49649331620 launched; consult live ledger.
- Combined release candidate uses Rarog #371 070bd56a2d01fa252cbd03414b3e7b320e3a8bdc
  (all six upstream workflows PASS), nine exact pins, actual 376-record
  Cargo graph and linked CSS document-mode regression.
- #243 diagnostic49627667961 validated combined lock and generated exact
  pathfinder_simd 0.5.6 fallback lock blob0cfc9f4664ff4a0eb19b41229dbcbd329a0e075b.
  0.5.7 archive had missing license text. New versioned lock
  eb44c85060904f3bb85752a3294877d2eed17f13 (root version only) independently
  validated in run49649953546. Actual registry changes 94 added/91 removed,
  84 older records dispositioned. PSL exact upstream pin; PNG major
  migration deferred pending deliberate API/decoder and build-icon review.
- Old/new Windows inventory downloaded and compared, all identities and
  evidence covered. 199 unchanged pairs; 63 replaced, 60 same evidence,
  three reviewed via five exact checksummed archives. New canonical
  baseline 262 dependencies/514 files SHA-256
  b3fc9a2f10cf827e67a86a72015471ac47bc2e3651210532bebddda06163dca0.
  Two independent diagnostics reproduced byte-identical TSV; diagnostics
  correctly failed the old baseline. Updated reviewed baseline, not a
  disabled assertion. Actual final candidate RC remains mandatory.
- Version 0.3.0, package README, release notes, roadmap and dependency
  policy updated in the combined candidate. No temporary diagnostic
  workflow included in product branch.
- Next: qualify combined PR with all exact checks, finish full-tree
  audit and final second permissions/workflow review, protected squash,
  independent exact-main qualification and physical Windows acceptance.
  No publication branch until mandatory acceptance. Clipboard stays
  deny-only and unsupported engine input remains unavailable.

## Prior candidate evidence

## Current release candidate preparation

Live canonical qualification ledger: [#225](https://github.com/StanleyLl0yd/zorya/issues/225).
Published v0.2.0 remains immutable; next release 0.3.0 is not published.

- Signed protected main `0fea70b2c760a40edb709eedfcfac7ec417d2832` is the
  AGENTS.md-only #251 integration. CI49620483132, Security49620483098,
  CodeQL49620482919 and RC49620482995 all SUCCESS. Previous #249 main
  816c6155 independently passed CI49610991583, Security49610991417,
  CodeQL49610992549 and RC49610991464.
- PNG #250 head60c4c462 passed all12 checks (CI49613094201,
  Security49613093668, CodeQL49613093671, DependencyReview49613093759,
  RC49613093683). Nonforce synchronized to new main, exact head
  `0b03ad6474636b74feffce671d3ea60e1efd6328`, tree88b16eefb80ed6dce7c84a7870f07a3a947c745c.
  Only AGENTS.md changed; new CI49627421840, Security49627421509,
  CodeQL49627421498, DependencyReview49627421494, RC49627421502 pending
  when recorded. Require all exact gates and protected squash.
- Combined dependency candidate retains exact PNG plus #251 and Rarog #371
  `070bd56a2d01fa252cbd03414b3e7b320e3a8bdc` (six upstream workflows PASS).
  All nine direct pins, 29 resolved Rarog source identities and existing
  376-record registry resolution prepared in 7e7a8243. New linked CSS
  document-mode paint regression is not yet executed.
- #243 diagnostic49613421040 resolved 376 packages and actual requirements
  but failed license discovery for pathfinder_simd 0.5.7. No baseline waiver.
  New read-only diagnostic49627667961 (HEAD2665940f) validates combined
  locked graph, retains archive provenance, uses actual Cargo to resolve
  previously reviewed 0.5.6 fallback, collects exact Windows license evidence
  against unchanged baseline. Review results before accepting any lock/baseline.
  All83 older records have actual parent requirements; PSL is pinned exactly
  upstream, not independently updatable. Keep PNG 0.18 migration separate
  unless explicitly qualified with actual source, graph and native tests.
- Next: qualify and merge #250, review diagnostic fallback/manifest,
  reconcile signed main into combined candidate, verify actual Cargo lock,
  exact license review and complete full repository-wide prerelease audit
  including second permissions/workflow review. Update version and packaged
  README only with a coherent qualified release batch. Physical Win10/11
  acceptance remains mandatory; no Web Clipboard or native clipboard bypass.

## Prior candidate evidence

## Current baseline and continuation

The release target is 0.3.0 interactive browsing. Published v0.2.0 is immutable.
Use [issue #225](https://github.com/StanleyLl0yd/zorya/issues/225) as the live
qualification ledger; reconcile actual GitHub state before resuming.

- Protected signed main `816c6155f59481685f47d5adc73bfc35ae1df59e`, tree
  `f0b2c8bdf34149460dcdc971d6a67ce82e5c49e5`: #249 integrated by expected-head
  squash from `9cd9615d9080b0db025a73ace758a6e780090973`. All 12 checks passed:
  CI 49608931691 (449 Windows and 420 Linux library tests, native debug smokes,
  MSRV 1.87), Security 49608931728, CodeQL 49608931687, Dependency Review
  49608931982, RC 49608931675. Independent main CI 49610991583, Security
  49610991417, CodeQL 49610992549 and RC 49610991464 pending when recorded.
  Titles are observed only after Rarog rendering, with exact committed navigation
  identity. Same-origin linked UTF-8 CSS loads through the bounded public View API.
- Previous main `c46ca1abfa72f31334fd79d4eeca096eee8bfba9` (#248) independently
  passed CI 49606544273, Security 49606544319, CodeQL 49606544447 and RC 49606544328.
  Exact Rarog pin `95fe273552e5b54d69e3371056849581bf3606a6`, wgpu/naga 31.0.1,
  Rust 1.87; reviewed Windows inventory 262 dependencies, 513 evidence files,
  SHA-256 `41f0b630eae6a24b21fdb486899e7ce7b7aacb3b460c3956a44402929128be56`.
- Active candidate on `feature/document-png-images`: bounded same-origin static PNG
  loading via public Rarog Image destination and decoder callback, existing
  png 0.17.16 and already-resolved rarog-resources at the same pin. One additional
  direct lock edge, no version change. Require actual locked Cargo verification,
  portable decoder/pixel/lifetime tests, native PNG smoke, all protected checks
  and exact Windows license inventory. No claim of successful qualification yet.
- Complete #243 dependency modernization and the current full repository-wide
  prerelease audit #225, including the mandatory second workflow/dependency/release
  permission review. Physical Windows 10/11 acceptance is outstanding.
  Keep Z4 Clipboard deny-only (#202/#203, upstream Rarog #352); native address
  clipboard #231 remains blocked by the upstream bounded adapter. Do not edit
  Rarog without authorization or waive release requirements.

## Historical checkpoint (2026-12-08 and earlier)

The sections below retain historical evidence, not the current branch or release state.

## Objective
Next usable Technical Preview. Z4 remains open; unrelated safe product work may proceed.
Published v0.1.0 remains immutable. No Alpha or general Web compatibility claim.

## Graphics qualification for #243

Candidate on base `fbc900b354ecd890c386752384eec2ec5f7e73e0` pins all eight direct engine dependencies to signed [Rarog #320](https://github.com/StanleyLl0yd/rarog/pull/320) at `95fe273552e5b54d69e3371056849581bf3606a6`. The Windows graph resolves wgpu and naga 31.0.1, windows 0.62.2 and pollster 1.0.3. Rust 1.87 is the new MSRV. The reviewed Windows inventory matches artifact 16894209725. Linux passed 430 tests with the merged engine. Verify [#248 checks](https://github.com/StanleyLl0yd/zorya/pull/248/checks), then qualify presentation, resize, recovery, text and input on Windows 10/11 before release. Preserve #247 separately.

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
CodeQL 47795837651, RC 47795837601 all PASS.
Native New profile and inactive Rename, bounded ASCII editor, exact identity and
metadata-generation checks, serial worker and shutdown drain, missing-root refusal,
preserved active session. Hosted profile-cycle smoke passed. Active rename subsequently integrated in #220; deletion remains unavailable.

## Integrated restored tabs — 2026-12-07
#212 protected squash main `5a88a51736f5e6541924ce8b254f1141f9c4c6ca`, tree `d0295553b846084dab8baa279f2b8172a29a8faa`, signed VERIFIED, same reviewed
tree as d743ddb165974220c42989902e322f56c2ed0c87. All 12 checks PASS (CI
47796065068, Security 47796064854, CodeQL 47796065025, Dependency Review
47796065313, RC 47796064997 26/26). Independent main CI 47813274210,
Security 47813274147, RC 47813274246, CodeQL 47813274314 all PASS.
Lazy restored-tab selection/cycle/active-close fallback via existing exact worker,
preserving committed session on failure. Two-run native session smoke passed.

## Previous public-document qualification
Branch `product/public-document-compatibility` adds a fixed public HTTPS document
diagnostic with isolated fresh profile root, exact startup commit/status/source bytes,
current chrome/remote document and fresh frame verification, and bounded per-case
process time. Three initial cases: Example Domain, IANA reserved domains, RFC 9110.
Separate same-repository PR/manual workflow; no changes to deterministic gates.
No ordinary browser network behavior, dependency, lock, Rarog or privilege changes.
No pixel accuracy, general compatibility, script, subresource or interaction claim.
First exact head 7c5628231387d115ae7e56e4b5396ba3f0f5f9a2: RC, Security, CodeQL,
Dependency Review, Linux/MSRV PASS; Windows primary 146617440265 Format FAIL only.
Public compatibility 47814363682 job 146612618819: Example Domain PASS (HTTP 200,
577 bytes), IANA PASS (HTTP 200, 8425 bytes), RFC 9110 FAIL (generic startup navigation
failure). Apply all three exact formatter hunks and report safe typed Fetch or document
navigation failure categories in the explicit diagnostic, never raw response or URL data.
Exact head 10f00b0bd8c6cf0a98b5ea1aee07e006e992d49a: 12/12 deterministic
checks PASS (CI 47818810518, Security 47818810573, CodeQL 47818810446,
Dependency Review 47818810368, RC 47818810348). Public observation 47818810643,
job 146627718829: Example Domain PASS (200/577 bytes), IANA PASS (200/8425 bytes),
RFC 9110 FAIL (UnsupportedEncoding). Pinned Rarog embedder.rs requires explicit
HTTP charset=utf-8; exact RFC header not captured. #215 tracks engine-owned gap;
no upstream modification or Zorya workaround. Preserve negative observation and
nonrequired red diagnostic; never waive mandatory gates.
#214 protected squash main `769c853de8c4116078c21d5bf8525a34cac8cd90`, tree
`a8401b6069a2eadf15086bb123d8ad5605cc3a34`, signed VERIFIED, same reviewed tree as
`5cf702e2062fd4e7388c86057361a98894650a0b`. All 12 checks PASS (CI 47820851266,
Security 47820851063, CodeQL 47820851340, Dependency Review 47820851344,
RC 47820851150 26/26). Ordinary startup document failure keeps the browser alive,
preserves the committed page and allows retry; native address recovery smoke PASS.
#213 subsequently integrated; retain its public observation and #215 as the engine-owned gap.
Z4 OPEN, Clipboard deny-only, #149/#204 separate, #203 design unmerged,
#202 and Rarog #352 open. MSRV 1.85, unsafe_code forbid. Full prerelease security
audit, physical Windows acceptance, exact integrated CI/security/RC/provenance
and truthful release notes mandatory. No release. Existing hosted GitHub Actions
available; local Linux/git only, no Rust compiler/formatter or native Windows.

## Current integrated baseline and next slice — 2026-12-08
Previous protected main `b96a2d64b1ce888ae87317caae697a473c8ca7b4`, tree
`33b72f4547752934672b37cf56e2d7ba75b195b0`, signed VERIFIED, ruleset 22467045 ACTIVE/no bypass.
#219 prior main 67565accf855984e089f2faa3cc8587e10b38c40, independent CI 48001879622, Security 48001879732,
CodeQL 48001879636, RC 48001879638 all PASS. #218 independent main 4/4 PASS.
#220 protected squash merged; exact reviewed head 4101a7b3fa32e11d14ec84b9dced320821a606e4,
same tree as main, 12/12 checks PASS (CI 48012116474, Security 48012116486,
CodeQL 48012116532, Dependency Review 48012116455, RC 48012116849 26/26).
Initial formatter-only failure corrected. Independent exact-main push CI 48013147633,
Security 48013147752, CodeQL 48013147679, RC 48013147771 all PASS.
Active profile rename now preserves runtime, storage root, session and library state.
Rarog pin unchanged; upstream #357 DRAFT head ac100682b4609be8e2055d8d159ea5250b042c56.
#221 protected squash main `99458be3823754714b3373a4f308a1f9d87bf7fe`, tree
`b73125f98c7487abd16cce07c64a23a9790b16c0`, signed VERIFIED, same tree as reviewed head
d2d442ecf4e9fe03350a9069967abc396228c908, 12/12 checks PASS (CI 48016683358,
Security 48016683371, CodeQL 48016683876, Dependency Review 48016683296,
RC 48016683336 26/26). Seven exact rustfmt hunks corrected initial failure.
Multi-tab close confirmation, repeat-close refusal, stale action rejection and
profile preference integrated. Independent exact-main push CI 48017879312,
Security 48017879347, CodeQL 48017879363, RC 48017879287 PASS; CI still in progress.

Active slice: PR #222 DRAFT, `product/reopen-closed-tabs`, functional commit
`2775f3bb5225052380a844de80f734e40ea0ea2e`. Reopen recently closed tabs using
Ctrl+Shift+T and native Reopen button, 16 committed supported locations retained
only for the current profile session. Fresh TabId, exact lazy View creation,
ordinary reload and session synchronization, no old Web authority or history.
Test LIFO, bounds, committed-only and unsupported locations; extend two-run native
session smoke with actual loopback navigation, close, reopen, exact new identity and
existing multi-tab close confirmation. Initial candidate d148aa827d626e8b8ac80b9e5dfecb7571ea4f6d:
Windows Format FAIL (CI 48018715824, job 147314121301), MSRV PASS, Dependency
Review 48018715806 PASS. Security 48018715937, CodeQL 48018715860 and RC
48018715844 require actual results. All three exact formatter hunks applied.
Fresh corrected candidate CI/security/CodeQL/dependency review/RC required.
Next: complete #221 independent main checks and candidate verification, fix findings,
protected integration and exact-main checks. No physical Windows or release claim.

## Address entry continuation — 2026-12-08
Protected signed main `ecce05ec010afee78b992206e2996df62db9a67d`, tree `ae42f684caa20b4c99d51423bb8290db7d3661c8`, VERIFIED. #222 protected squash, identical reviewed tree; exact candidate 12/12 checks PASS, RC 48019033756 26/26, CI 48019033782, Security 48019033779, CodeQL 48019033747, Dependency Review 48019033739. Independent exact-main push CI 48030544352, Security 48030544224, CodeQL 48030544322, RC 48030544257 all PASS.
Active branch `product/address-host-navigation`, original prepared commit `d9c9f2fe424e38272175c4c65d0a5d9dc5817b64`; integrate onto current main preserving #222 and topic history. Native address entry accepts unambiguous host input with HTTPS default, no automatic HTTP fallback or search forwarding. Existing strict startup validation remains. Verify exact candidate portable tests and native Windows/RC, review and protected squash only after required gates. Rarog pin unchanged; Z4/#215, deny-only Clipboard, prerelease security audit and physical Windows acceptance remain mandatory.

## Native address pointer editing — 2026-12-08
#223 protected squash main `e834e0651edb0cf5ba1d9cbb59a5d2a27f4d199f`, tree `f14fe9bafbbb00916929aa034cf084cff54c2073`, signed VERIFIED, same reviewed tree as `99b2c4bddaa07106dc3841d731f0b0b1da326e75`. All 12 checks PASS (CI 48030799084, Security 48030798991, CodeQL 48030799129, Dependency Review 48030799030, RC 48030799054 26/26). Independent main CI 48036078552, Security 48036078600, CodeQL 48036078693, RC 48036078522 all PASS. Next candidate uses a click within an already focused address field to position the caret, Shift-click to extend selection; first focus still selects all. Exact presented chrome/current edit projection and current profile/tab/presentation checks; escaped non-ASCII text maps to valid UTF-8 boundaries. Existing native HTTP recovery/address smoke adds presented mouse caret placement, then continues normal navigation. No Web input, clipboard, Rarog or dependency changes. Verify exact candidate before protected squash; physical Windows and full prerelease audit remain required.

## Local library filtering candidate — 2026-12-08
#224 integrated via protected squash, reviewed head `71510e3faa7b6d194e943a65405cd039acc0b095` 12/12 checks PASS, RC 48036983765 26/26, no unresolved review threads. Protected signed main `8b76b0b26b79500cb32db3e60b131e93c42c1313`, tree `a46bcf4948b3c15812f6fb0a4d966d04772558a7`, VERIFIED, same reviewed candidate tree. Independent exact-main gates pending. Original prepared filter head `e803995b480d69eeed9b2434a2e05d70e732c637` preserved; integrate current main as second parent without force-push. Bounded transient case-sensitive URL substring filter for active-profile History/Bookmarks, result paging and exact selection revision. No network, persistence, dependency, workflow or Rarog change. Candidate adds a Windows test for bounded query/pagination/stale row identity and extends the actual address-navigation smoke with presented bookmark filter no-match, Clear, match and normal navigation (not a new workflow). Exact candidate Windows tests and native smoke required; all #224 functionality preserved in the candidate. Full prerelease security audit and physical Windows acceptance remain required.
Full prerelease audit #225 active, not passed. A1/A2 remediation branch security/prerelease-release-guards at e845fc72bafc37500499a8189f6bc1eb1348a54c; local shell guard scenarios 9/9 with mocked gh, exact workflow verification pending. See #225 for coverage, findings and remaining audit work.

## Prerelease audit continuation — 2026-12-08
Protected signed main `8cb2b18a92a6ae2f61f920017ae5dc6b47ed1fb0`, tree `8380be265bacfb42e0ca76eb44ccc708a1e36bd7`, VERIFIED. #226 and #227 integrated; independent exact-main CI 48076127189, Security 48076127183, CodeQL 48076127177 and RC 48076127167 all PASS. A1/A2 integrated; A3 trusted-repository-writer boundary remains open. See #225 for complete coverage ledger and the outstanding prerelease audit. Candidate remediation binds frame/navigation requests to the issuing EngineHost and attempts both pending and committed authority cleanup on local/internal-page replacement even after an error. Regressions added for both defects; candidate verification pending. Rarog pin unchanged. Physical Windows acceptance, remaining source/contract/workflow/dependency audit and final repository-wide verification remain required. No publication authorized.


## Product continuation — 2026-12-09
#228 integrated through protected squash: main `f15142145f6fbfcfa870901d4919d9baf60ebf5a`, tree `6f39bc54b07752276632c818cffdfda0c708c964`, signed VERIFIED, same tree as reviewed head `8a977ee4b1d1d3715d91cdf0e2dd4bd6b9f17816`. Candidate all five workflows and 12/12 checks PASS. A4–A6 integrated; A7 withdrawn. Independent main verification and final audit disposition tracked in #225. A3 and physical Windows acceptance remain open; no publication authorized. Rarog pin unchanged. Next product slice: browser-owned Home button and Alt+Home, fixed bundled start-page target through ordinary native navigation, no new Web capability. Verify candidate and existing address/library native smoke extended to exercise Home and retained Back history.


## Library navigation continuation — 2026-12-09
Prepared a product branch on corrected Home candidate `1fe598802177c041f4abbb3f13418185a14d4420` (dependent on #229). Ctrl+click a supported History/Bookmarks entry to open a fresh foreground tab, preserving the original page. Capture modifier with the exact chrome action, revalidate profile/selection/revision, obey existing tab bounds, create the View and commit only the bundled local start before issuing ordinary HTTP(S) navigation; no speculative remote commit. Extend the existing address/library native smoke to verify source tab preservation and new tab document authority. No dependency, privileged capability, workflow or Rarog change. Require verified #229 integration and exact combined-tree CI before merge. Physical Windows/A3 still open; see #225.


## Product continuation — history management, 2026-12-09
#229 and #230 each passed all five workflows and 12/12 checks. Integrated both via a single protected squash #230 because its exact verified tree includes #229 and the base was unchanged. Signed main `2ccb87be0a21197487a79ce68c82ad974c9edda8`, tree `bfaf19aa5409ae2f19ae7cd71ed8cd6f4d65487f`, VERIFIED. Independent main verification tracked in #225. A3 accepted/closed by owner decision; physical acceptance remains mandatory at release boundary. Current slice adds confirmed active-profile Clear all visits, tied to the exact presented request, history revision and one-shot confirmation ID. No schema, engine, dependency, permission or workflow change. Retain recovery generations; not secure erasure. Require exact native and persistence verification before merge.


## Product continuation — named bookmarks, 2026-12-09
#232 passed all five workflows and 12/12 checks including native release-mode clear-history cancel/confirm. Protected signed main `a766899d0837712f3162f2a972af797a729b9594`, tree `87539198494b923a9ce4d39bb737dd76c7b19314`, VERIFIED. Independent exact-main checks tracked in #225. Owner-approved A3 is recorded in main docs/RELEASING.md. Named-bookmark slice reuses the bounded native library-name editor and existing bookmark storage/update/save path, displays title and URL separately, filters on title or URL, verifies exact row/profile/revision before editing only the title, and exercises rename/name search/current URL opening in the native library smoke. No schema, engine, dependency, permission or workflow change. Require exact candidate and independent main verification before merge.


## 0.2.0 release qualification — 2026-12-09
Owner explicitly authorized 0.2.0 publication on current Rarog without waiting for #357, and requested immediate release. #233 exact HEAD c3d36ed3838783cd629bebfd77a271361c8ad4a4 passed 5/5 workflows, 12/12 checks, and had no unresolved threads; protected squash into signed main `a0ee53ebe39c41ab8896d03cc1c166b3c42ba205`, tree 310f1209af448fc68a122e13eaa486aad0eaeef1, VERIFIED. Freeze product scope; synchronize Cargo version and root lock entry only, release notes and packaged instructions, roadmap 0.3.0 interactive target. No Rarog, dependency graph, workflow, permissions or code changes. All exact release gates remain mandatory, including repository-wide audit reconciliation and physical Windows acceptance before publication. Owner publication authorization is recorded; physical acceptance is not yet demonstrated. Current evidence and next actions are tracked in #225.


## Physical acceptance remediation — 2026-12-09
0.2.0 exact integrated main `7f6bd31f038acb808e2e261a5b29543bd4dba4e8` (tree 5d5a18335d9c6714149ed0c62a3ceac6b5e24515) passed all four independent workflows. Owner Windows 11 Pro 25H2 build 26200.9711 confirmed version and shell launch; page text was placeholder lines, extra console appeared, remaining manual checklist not completed. #235 tracks P1 (Rarog-owned real glyph painting, also missing from current #357 draft) and P2 (Zorya normal GUI launch). Prepare the GUI subsystem change without new dependencies or unsafe FFI; preserve piped CLI version/errors, exit status, native smoke execution, packager PE subsystem check, and generic bounded non-overwriting failure marker. Explicitly document current engine limitation; no upstream edits, no release authorization bypass, no public 0.2.0 until corrected candidate and physical acceptance. See #225 for exact verification state.


## Readable text integration candidate — 2026-12-10
#236 passed all five workflows and 12/12 checks on synchronized head 2d22dff14803e522a2648272f5e91327cb4a1c71; protected squash into signed main e4f2588947d9c6325cfdd7ed3a1f0227e59b97c5, tree 2c780f0c9749cfb2e82b5aa7d5f875c3f58855f4, VERIFIED. Independent main verification pending. Rarog #361 exact candidate passed all five workflows; merged signed upstream main 9f8dc3d8ad38eaa3a6828a0ca4262bbe51da168d (tree 7994d8ffea762be545464e32cd1f15641d9b5682). Independent upstream verification pending. Prepare exact pin upgrade in integration/rarog-readable-text, initial head 1e461afb4da36f8cea3f4dcafebc1f98f2be9865. All eight pins move together, no new browser-owned Web behavior. Rarog #361 uses bundled DejaVu fonts, fixed cell layout, antialiased OpenType glyph painting. Add exact nested font-license evidence discovery and equal-length Latin/Cyrillic distinct-pixel regression via EngineHost; preserve all release gates. Diagnostic workflow 48515301114 must generate actual Cargo.lock and canonical Windows inventory evidence; review both and remove temporary workflow before PR. No guessed lock or automatic baseline replacement. Scope remains frozen; #235 requires renewed physical Windows acceptance after exact verified candidate. See #225 for current evidence.

Cargo diagnostic 48515301114 generated and validated the exact lock blob 74d444515eed1f86eb66a8d769907c5fba6779e6; reconstructed all 24 logged hunks and matched Cargo's Git blob SHA. Six packages added, no registry-version updates/removals. Windows inventory 252 dependencies/491 evidence files, SHA256 644fab5ad113641a0d8f451a56ea128003d0970f22118be836f69447be4bf0c7; independently hashed all 747 manifest lines, verified font license and NOTICE hashes against exact upstream source, reverse-transformed only six added packages, nested font license, Rarog SHA and NOTICE change to reproduce prior baseline digest exactly. Preflight failed solely on expected old baseline mismatch; update reviewed baseline and remove temporary workflow from final tree. Independent upstream gates all five PASS. #236 main CI had a debug native shell smoke failure (0xc0000409), while format/tests/Linux/MSRV/Security/CodeQL and independent release candidate passed; requested failed-job retry 48514734488, no waiver. See #225 for verification state.
