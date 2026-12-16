# Releasing Zorya

Zorya release work is browser-product work and follows the same repository trust, dependency and verification rules as the application itself.

## Release stages

A release candidate and a public release are deliberately separate stages.

A **release candidate** is a verified CI artifact. It proves that a particular source revision can produce a package that passes the required release checks.

A **public release** is a tagged, user-facing GitHub Release created only after the corresponding candidate has passed on `main`.

Do not describe a pull-request artifact or an untagged Actions artifact as a released version.

## Version source

The Cargo package version in `Cargo.toml` is authoritative for the application version.

The executable must report exactly:

    Zorya <Cargo version>

through `.\zorya.exe --version | Out-String` in PowerShell. Piping captures output from the GUI-subsystem executable without allocating a console for normal Explorer launch.

A release process must fail rather than publish when the package version, executable version or intended release tag disagree.

## Dependency source

Release candidates are built from `Cargo.lock` and the exact Rarog Git revision declared in `Cargo.toml`.

The candidate workflow performs the dependency fetch first and then runs the release build/package metadata path offline. It must not change dependency versions as part of packaging.

The generated package records the resolved Rarog commit in `BUILD-INFO.txt`.

## Windows release candidate

The first release target is Windows 10/11 x86-64.

The candidate workflow must:

1. validate the packaging script before the expensive release build;
2. resolve the Cargo version;
3. fetch the locked Windows x86-64 dependency graph;
4. run the same packager logic in license-preflight mode and reject missing license evidence before the expensive build;
5. build `zorya.exe` with the Cargo release profile;
6. verify the executable version and Windows x86-64 PE GUI subsystem;
7. run the real native-window/Rarog/DX12 `--native-smoke`;
8. package the executable, Zorya license, release notes, build provenance and third-party license material;
9. create and verify the SHA-256 digest;
10. extract the ZIP into a new directory;
11. repeat the version and native smoke checks against the packaged executable;
12. verify packaged provenance and third-party license index;
13. upload the ZIP and digest only after every previous step succeeds.

The normal CI matrix remains independently required. A release candidate passing does not replace format/check/Clippy/tests/Linux portability/MSRV verification.

## Provenance

`BUILD-INFO.txt` records at least:

- Zorya version;
- exact checkout commit whose tree was built;
- source-head commit represented by that checkout;
- build target;
- release profile;
- exact resolved Rarog commit;
- Rust compiler version;
- Cargo version.

For a pull-request candidate, GitHub Actions normally builds a synthetic merge checkout, so the build checkout and source-head commits are intentionally recorded separately. For a candidate built from `main`, they must identify the same release commit. The public release must be traceable to the source/build commit recorded in its package.

## Licensing

Zorya's Apache-2.0 `LICENSE` is included at the package root.

The packager traverses non-development edges reachable from Zorya in Cargo's Windows x86-64 filtered resolve graph and copies discoverable `LICENSE`, `LICENCE`, `COPYING` and `NOTICE` material into `THIRD_PARTY_LICENSES`. Packaging fails closed when a dependency has neither declared license metadata nor discoverable license/notice text.

Some registry packages deliberately omit license files from the published crate even though their Cargo metadata declares a license. For those cases only, `third_party/licenses/<name>-<version>/` may contain an exact upstream license copy plus mandatory `ORIGIN.txt` provenance. The override is used only after normal package-source discovery found no text and is itself shipped in the package. Do not replace a real missing license obligation with a manually invented attribution.

The Windows release inventory is also guarded against silent drift. The packager derives a canonical target-specific manifest containing dependency identity/source/license metadata plus the filename and SHA-256 of every packaged license, notice and override-origin evidence file. A compact reviewed baseline lives under `third_party/licenses/inventory/`. License preflight fails when the dependency count, evidence-file count or complete canonical-manifest digest changes, so dependency/license changes require an explicit baseline review rather than silently altering the release bundle.

The release-candidate preflight retains the complete canonical manifest as a separate review-evidence artifact, including when a digest mismatch rejects the candidate. It is emitted only after successful evidence discovery and checked against its calculated SHA-256. A retained manifest is not a passing license gate, release candidate, or permission to replace the baseline without review. The original baseline assertion and release-build conditions remain unchanged.

The complete canonical manifest is packaged as `THIRD_PARTY_LICENSES/INVENTORY.tsv` for inspection. The baseline is a review gate, not a substitute for fail-closed evidence discovery: a dependency with missing or conflicting evidence still fails before baseline comparison.

## Publication gate

Before creating a public GitHub Release:

- the release candidate workflow must be green on the exact `main` commit to publish;
- normal CI must be green on that commit;
- the aggregate Security workflow and Rust CodeQL workflow must be green on that commit;
- package hash, source provenance and GitHub artifact attestation must be available;
- release notes must accurately describe current limitations;
- signing status must be stated accurately;
- no open issue may be silently represented as implemented.

Per the owner decision of 2026-12-14, publish ordinary GitHub Releases with numeric three-part versions, title `Zorya <version>`, and prerelease status disabled. Describe the actual supported scope and limitations without implying production readiness. Preserve historical release records and immutable tags.

## Publication procedure

Release publication uses an explicit short-lived `release-publish/v<version>` branch.

The publication branch must be created from the exact current `main` commit after both normal CI and the release-candidate workflow have succeeded for that same commit. The publication workflow rejects a branch whose commit differs from current `main`, whose version differs from Cargo metadata, whose release notes are missing, or whose tag/release already exists.

The publication workflow assumes trusted authorized repository writers and development tools, as explicitly approved by the owner on 2026-12-09 ([audit A3 disposition](https://github.com/StanleyLl0yd/zorya/issues/225#issuecomment-7542788880)), and the reviewed workflow definition. If these trust assumptions change, reopen A3 and require a separately authorized publication boundary before release. Main and immutable-tag rulesets do not by themselves restrict creation of arbitrary publication branches or tags. The in-workflow exact-main check is not an independent authorization boundary against a writer who can change and run a workflow. Do not treat it as one. Before publication, complete the repository-wide prerelease audit (including the second workflow/dependency/permissions review) and physical Windows acceptance. Do not create a publication branch for an unaccepted candidate unless the owner explicitly authorizes a release-specific physical acceptance ordering change, recorded in the qualification ledger. For 0.3.0 only, the owner authorized publication before physical Windows acceptance on 2026-12-16 ([decision and evidence](https://github.com/StanleyLl0yd/zorya/issues/225#issuecomment-7767725033)). This does not waive actual physical testing or any automated, audit, provenance, or attestation gate.

After those guards pass, the publication workflow:

1. queries paginated repository workflow runs for the exact `main` SHA and requires completed successful `push` runs on `main` for all four expected workflow paths (normal CI, release-candidate, Security and CodeQL);
2. fetches the locked Windows x86-64 dependency graph;
3. runs the same fail-closed license preflight used by the candidate;
4. builds the release executable offline from the locked graph;
5. verifies `--version` and runs the native-window/Rarog/DX12 smoke;
6. packages with the same source-controlled packager and verifies the ZIP digest, extracted executable, native smoke, provenance and third-party license index;
7. uploads only the verified ZIP and SHA-256 file as an internal workflow artifact;
8. in a separate least-privilege job with OIDC attestation permission, downloads and re-verifies those exact files and creates GitHub artifact attestations;
9. in a separate publication job with `contents: write`, downloads the already-built artifacts, verifies their checksum and attestations, re-checks that the source commit is still current `main`, and establishes absence of the requested tag/release through successful queries (a query failure is not absence);
10. creates the immutable `v<version>` Git reference through the create-only GitHub API, verifies its exact source commit and re-checks current `main`, then creates the ordinary release using that verified existing tag, without rebuilding product code under a write-capable token;
11. verifies the published tag still resolves to the exact source commit and the ordinary release has the exact numeric title, is not a draft or prerelease, and contains both required assets.

The build job never receives `contents: write`. The attestation job does not check out or execute repository code and is the only release job with `id-token: write`/`attestations: write`.

Do not create the public version tag manually before this workflow runs. The tag is a publication result, not an input that bypasses the publication gate. If publication fails after creating the immutable tag, retain it and stop; ordinary retries must not reuse it, delete it or move it. Recovery requires separately reviewed authorization and verification of the exact tag, candidate and artifacts, or a new version.

## Signing and installer status

The 0.1.0 and 0.2.0 packages are unsigned ZIP packages. They are not installers and do not contain updaters.

Code signing, installer/update design and release-key handling remain later Z5 work. Never commit signing private keys or credentials to the repository.

## 0.1.0 Technical Preview scope

The first Technical Preview demonstrates the verified native Windows/Rarog/DX12 vertical in a release-mode package.

It does not imply:

- general HTTP(S) browsing;
- Web-content input;
- complete browser chrome;
- native multi-tab presentation;
- page-title integration;
- full GPU device-loss recovery;
- browser-profile persistence;
- installer/update support;
- production readiness.
