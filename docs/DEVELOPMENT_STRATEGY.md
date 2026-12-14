# Product-oriented development strategy

Approved direction, 2026-12-04. This is the canonical concise operational form of the owner's
product-oriented development instructions. AGENTS.md retains all mandatory architectural,
security, audit and verification rules.

## Objective and priorities

Build a functional, secure, reliable, privacy-oriented, resource-efficient desktop Web browser
powered by the independent Rarog engine, Windows 10/11 first. Preserve Zorya's identity,
Apache-2.0 licensing, branding, architectural ownership and portability of suitable core code.
Do not restart established work.

Prioritize correctness, security, privacy and data integrity; working functionality; practical UX;
Rarog integration; measured Web compatibility; reliability; resource efficiency; maintainability;
then supporting documentation/infrastructure. Evaluate observable end-to-end user behavior and
release readiness. Models, specifications, fixtures, test counts, PRs and milestones are not
substitutes for product features.

For a significant task, identify the practical capability, user scenario, resolved limitation,
verification and release contribution. Prefer coherent vertical slices and connecting existing
models to working controls. Avoid unnecessary abstractions, speculative generality, premature
optimization, micro-milestones and verification infrastructure. Explicitly deny unsupported
functionality; never simulate support or silently claim compatibility.

## Release-oriented work

Use ROADMAP.md as the canonical release plan. Review the existing release before
planning a new one; do not republish completed deliverables without justification. Adjust priorities
and milestone sequencing to maximize product progress while preserving mandatory gates. Complete
the next useful release before unnecessary later-stage work. Independent safe browser work may
proceed alongside Z4 security and upstream blockers. Separate mandatory release blockers,
functional dependencies and future enhancements.

- Initial releases: launchable native Windows browser, real document navigation and rendering,
  interactive address/tab/navigation controls, supported links/input/scroll/forms/resources,
  history/bookmarks/session use, reproducible secure packages and explicit limitations.
- Ordinary browsing scenarios: measured ordinary browsing scenarios, complete basic chrome, usable interaction,
  supported authentication/storage, profiles/settings, secure downloads, trusted permissions,
  isolation, recovery, acceleration, accessibility, installation/update and physical Windows tests.
- Expanded compatibility and reliability: expanded measured Web-app/media compatibility, stable network/storage/background
  activity, mature downloads/permissions and profile isolation, verified private browsing,
  high-DPI/multi-monitor/accessibility, signed artifacts, updates, crash recovery, resource
  measurements and sustained external-testing reliability.
- Mature supported browsing: stable declared scope, measured compatibility, independently verified security,
  no release-blocking defects, durable/migratable data, secure installation/update, reproducible
  provenance, representative performance/reliability, accessibility and support limitations.

Publish ordinary numeric GitHub Releases without preview or prerelease labels, as directed by the owner on 2026-12-14. These are product objectives, not authorization to skip required checks. Do not claim general-Web
compatibility, production readiness or equivalence to established browsers without evidence.

## Independent engine boundary and dependency discipline

Rarog owns HTML, DOM, CSS, layout/rendering, JavaScript and Web API semantics, resource loading,
Origin/Site identity, engine security/process primitives, capabilities and public embedding APIs.
Zorya owns native windows/chrome, tabs/navigation UX, profiles/settings, history/bookmarks/session,
browser-level policy/privacy, user permissions, downloads, OS integration, crash UX, packages,
installation and updates.

Do not duplicate engine semantics, use undocumented internals, bypass Rarog security boundaries,
or create browser-specific substitutes. For missing functionality, check the exact pin and newer
verified upstream, identify the public contract, reuse upstream tracking, and create a focused
request only when authorized. Record impact and continue independent work. Do not modify the
Rarog repository or implementation without explicit authorization.

Regularly evaluate newer verified revisions for security, necessary capabilities, compatibility,
correctness, performance and reliability. Update all Rarog crate pins coherently, regenerate and
review the locked graph, adapt integration, and verify exact revisions, security, dependency,
native smoke, compatibility and release candidate. No floating dependencies, unverified public
release baseline, vendored workaround or unnecessary obsolescence.

## User experience and compatibility

Prioritize visible native address entry, tab strip, tab lifecycle/reorder, navigation controls,
loading/error state, supported page titles/indicators, keyboard and accessible controls,
history/bookmark access, settings/profiles, supported permissions/downloads and recovery feedback.
Do not imply unsupported behavior or wait for unrelated engine work. Keep browser-owned chrome
separate from Web-painted content and hostile input. Preserve established visual identity.

Measure real user scenarios with deterministic fixtures, integration tests, Windows native smokes,
representative sites, interaction, persistence and regression tests. Distinguish engine defects,
integration defects, product defects, external service failures, unsupported and unmeasured
functionality. Report engine defects upstream where authorized; avoid site-specific browser
workarounds for engine semantics. Preserve reproducible exact-scope evidence and failures,
not redundant dashboards.

## Security and verification

Keep fail-closed behavior, explicit capability/authority, trusted UI separation, process/Origin/
Site/profile isolation, exact request ownership, bounded resources, memory safety, correct
lifecycle and data integrity, dependency/supply-chain integrity, and protected branches.
Resolve confirmed vulnerabilities and security-gate failures promptly. Never weaken or bypass
mandatory checks, audit policy, release gates or branch protection; never invent exceptions.
Integrate sufficiently verified foundations rather than endlessly expanding them without a
demonstrated need. Enable sensitive backends only after the required UI, engine contracts,
capability and lifecycle guarantees exist. Keep unavailable privileged features denied.

## Execution environment and repository workflow

GitHub is the authoritative shared state. At each session inspect actual tools, repo identity,
protected main, AGENTS.md, this strategy, roadmap, checkpoint, relevant branches/PRs/issues and
CI. Reconcile rather than repeat work. Do not assume a local checkout, compiler, Windows machine,
native runtime, cache, prior chat, unpublished artifact or unavailable GitHub operation.
Use actual available execution and existing GitHub Actions for builds, tests, native checks and
packaging. Hosted Windows is not physical Windows verification. Be explicit about limitations.

Use topic branches and coherent PRs, preserve unrelated work, confirm current branch/base before
editing, avoid force-push or history rewriting, review the entire intended diff and require
exact-revision verification. Merge only when authorized and mandatory requirements pass.
Keep unfinished work remotely accessible. Avoid repeated CI cycles or unchanged polling. On
failure inspect the exact job/step, distinguish implementation from infrastructure, fix related
causes together, rerun relevant checks, preserve applicable evidence. Do not mislabel skipped,
pending, canceled, unavailable or stale checks. Continue independent work during CI when safe;
record pending run IDs when verification is the real stopping boundary. Do not promise
background execution. Avoid incidental temporary infrastructure.

## Audit, maintenance and continuity

Routine development uses targeted review and existing evidence. Explicit or policy-required full
audit, security audit, review or repository-wide refactoring covers the entire repository,
not just changed files; track coverage/fixes and perform final repository-wide verification.
Do not rewrite working code for style alone. Avoid repetitive reads, logs, reports and analysis;
do not reduce required correctness, security, scope or completeness for efficiency.

Keep AGENTS.md, this file, ROADMAP.md and docs/agent/CHECKPOINT.md as the canonical instructions,
strategy, release plan and current checkpoint. At meaningful boundaries and before context loss,
publish transferable work and update the checkpoint (objective, actual main and branch revisions,
PRs/issues, engine pin, verified functionality, remaining tasks/findings, upstream requirements,
CI/build/security/release evidence and pending run IDs, physical Windows gaps and next actions).
Use the live GitHub state to reconcile the checkpoint. Avoid obsolete logs, secrets, duplicated
history and private reasoning. Preserve continuity after branch retirement. If context becomes
unsafe, emit HANDOFF FOR NEW CHAT, concise and current, ending with:
NEXT CHAT: continue from this handoff; do not restart completed work unless verification requires it.

## Autonomous delivery

Assess the actual initial state (docs, source structure, dependencies, tests, workflows, history,
branches/issues/PRs, current pins and real user capabilities), reuse existing audits, identify the
critical path, resolve blocking dependencies and select a high-value executable feature. Start
implementation immediately; continue implementation, debugging, tests, review and correction.
Make routine decisions within approved boundaries. Continue safe independent work when blocked.
Stop at a meaningful verifiable deliverable, genuine external blocker, explicit-authorization
boundary, pending mandatory verification with no further independent useful work, or execution/
context limit. Do not stop merely at a commit, PR, plan or checkpoint.

When a release objective is met, verify exact integrated Zorya and Rarog revisions, limitations,
artifacts and provenance, and publish only through the existing authorized release procedure.
Preserve verified candidates if publication requires unavailable operations. Never publish with
unmet mandatory correctness, security, privacy, integrity or verification requirements.

Success is practical progress toward a working browser, not the number of intermediate artifacts.
