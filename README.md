<p align="center">
  <img src="assets/branding/zorya-icon.png" alt="Zorya" width="192" height="192">
</p>

<h1 align="center">Zorya</h1>

<p align="center">
  <strong>Windows-first browser powered by the Rarog Web Engine.</strong>
</p>

<p align="center"><a href="https://stanleyll0yd.github.io/en/apps/zorya/">Official project page</a></p>

<p align="center">
  <code>#07103B</code> midnight · <code>#6F4CFF</code> violet · <code>#FF9B35</code> sunrise
</p>

Zorya is an experimental desktop browser written in Rust. Its product goals are privacy, security, resource efficiency, and a clean native experience without duplicating the Web engine inside the browser repository.

The first release-quality target is **Windows 10/11**. Zorya uses Rarog for Web-platform semantics and rendering:
https://github.com/StanleyLl0yd/rarog

Z0–Z3 provide verified engineering foundations, including native-shell, navigation and profile integration. Z4 security integration is ongoing; independently safe product work proceeds in parallel. The 0.3.0 source candidate expands the 0.2.0 browser-owned navigation and profile management with supported Web interaction through Rarog. Public availability is determined by the Releases page. Zorya is experimental and not a general-purpose or production-ready browser.

## Repository responsibility

Zorya owns browser-product behavior:

- native browser windows and browser chrome;
- tabs, navigation UX and session lifecycle;
- history, bookmarks, settings and profiles;
- downloads and user-facing permission decisions;
- browser-level security policy and OS integration;
- crash/recovery UX, updates and packaging.

Rarog owns Web-engine behavior:

- HTML, DOM, CSS and layout semantics;
- script/Web-platform behavior;
- display-list, paint, compositor and rendering semantics;
- origin/site identity and engine security primitives;
- portable engine and embedder contracts.

If Zorya needs an engine capability that is not available through a supported Rarog boundary, extend the Rarog embedder API rather than reproduce or reach around engine internals here.

## Current development state

The current developer build has a real Windows native window, a Zorya-owned multi-tab browser model, one Rarog View per materialized tab, deterministic `about:blank` startup for a fresh profile, real HTTP(S) document navigation through Rarog's Fetch/navigation contract, off-UI rendering and DX12 presentation through Rarog's public platform/compositor boundary. Native tab activation, close and rapid-supersession paths are generation/identity guarded and covered by Windows smokes.

Z3 adds a bounded profile I/O worker and lock-owned, versioned persistence for typed settings, browsing history, bookmarks and session restore. Profile selection/replacement is stale-safe; storage writes are generation-safe and scheduler-driven; graceful shutdown coordinates dirty state without moving filesystem I/O onto the event loop. Windows consumes the persisted color-scheme setting, supports profile cycling, toggles bookmarks for the exact committed page, and restores persisted windows/tabs into fresh process-local browser identities while preserving stable persisted session identities.

    Zorya browser/profile state + native window
                       |
                       v
              bounded workers
              /             \
             v               v
      profile persistence   EngineHost
                              |
                              v
                         Rarog View(s)
                              |
                              v
                 Rarog compositor / DX12

The 0.3.0 source includes browser-owned visual chrome: a tab strip, clickable Back/Forward/Reload/Stop controls, and a bounded HTTP(S) address field. Press Ctrl+L or click the field, enter an absolute HTTP(S) URL or an unambiguous host (HTTPS by default), and press Enter; Escape cancels editing. Home or Alt+Home returns to the bundled start page in the current tab; Back can return to the preceding page. Command-line startup navigation remains restricted to absolute HTTP(S) URLs. The separate page-Origin status row is derived from the committed Rarog document, not the address edit. In current development, failed navigation displays a bounded diagnostic category and focusing the address field restores the failed target for explicit editing or retry, without changing committed origin or history. HTTP exchanges have a 15-second connection deadline and a 60-second total deadline; connection and timeout failures are distinguished without logging backend details. The chrome supports basic ASCII keyboard editing and pointer caret/selection. Clipboard, IME and accessibility remain unavailable. Tabs can be moved one position with Ctrl+Shift+PageUp/PageDown or the Move controls without reloading; drag-and-drop is not implemented. Restored background tabs materialize on selection or active-tab close fallback. Reopen restores the last recently closed supported location with a fresh tab identity, not its old navigation history. Vertical wheel scrolling of committed HTTP(S) documents uses Rarog's existing root-scroll API. The 0.3.0 source adds supported same-origin painted-link activation in the current document on an unmodified primary click (press and release at the same viewport pixel). The browser uses the normal navigation, history and address-bar lifecycle; supported same-origin HTTP(S) document redirects use Rarog's bounded exchange policy, with the final committed address recorded in history. Same-origin linked UTF-8 CSS and bounded static PNG images load asynchronously through Rarog's document subresource API after the first frame. Cross-origin resources, scripts, fonts, animated PNG, JPEG, GIF, WebP and other image formats are not rendered by this slice. General cross-site links or redirects, fragments, downloads, forms, nested scrolling, and general Web keyboard/pointer/IME dispatch are not enabled by this slice. The 0.3.0 source observes the committed title through Rarog's public View API after its first successful frame. Tabs show safe, bounded ASCII titles when available; missing, unsupported or non-ASCII titles and pending navigations retain the URL fallback with the actual address and origin separate. Titles are not persisted or used as security identity; new bookmarks still start with an empty user-editable title.

History and Bookmarks (Ctrl+H and Ctrl+Shift+B) expose paged profile-local entries, local URL-substring filtering (also by bookmark name) and HTTP(S) reopening. Ctrl+click a supported History or Bookmarks entry to open it in a new foreground tab without replacing the current page. In unfiltered History, Clear all followed by explicit confirmation removes all visits in the active profile; bookmarks and tab navigation history are unchanged. This is library removal, not secure erasure. Save/Remove toggles the currently presented committed HTTP(S) page through the existing bookmark store; bookmark entries can be renamed or removed from the library. Names are user-defined and never replace the actual navigation URL. The paged native Profiles picker exposes existing profiles, native window theme and the multi-tab window-close confirmation preference. Profile preparation is bound to the selected persisted identity before user data is read. The bounded ASCII profile name editor supports creation and active/inactive rename without moving the root or switching profiles; active rename preserves the open session. Profile deletion, broader bookmark/settings management, downloads, installer/updater and full GPU device-loss recovery remain future work. These development changes are not part of the historical published 0.1.0 ZIP.

Current tracked upstream boundaries include:

- issue #6 — stable Rarog GPU device-loss recovery contract;
- issue #16 — supported Rarog View input dispatch;

Broader Unicode chrome rendering and dynamic title updates remain future work.

## Build

Requirements:

- Rust stable;
- Rust 1.87 or newer;
- Windows 10/11 is the primary target.

    cargo check --locked
    cargo test --locked
    cargo build --locked --bin zorya
    cargo run --locked
    cargo run --locked -- --open https://example.com/
    cargo run --locked -- --version | Out-String
    cargo run --locked -- --native-smoke
    cargo run --locked -- --native-http-navigation-smoke
    cargo run --locked -- --native-profile-cycle-smoke
    cargo run --locked -- --native-session-restore-persistence-smoke

The Windows executable uses the GUI subsystem for ordinary launch without a console. In PowerShell, pipe `--version` or diagnostic output to `Out-String`; the `--version` path exits before native window or GPU initialization. The earlier candidate failed physical Windows acceptance because Rarog painted text placeholders (#235). The #361 engine integration provides bounded antialiased Latin/Cyrillic glyph painting through the same View path, with bundled DejaVu fonts and fixed preview cell metrics. Renewed physical Windows acceptance is required before publication. On Windows, the native smokes exercise the real native-window/Rarog/DX12 path plus targeted navigation, tab lifecycle and profile-persistence scenarios. Windows CI runs the complete smoke matrix before retaining the debug executable as an artifact named `zorya-windows-dev-<commit SHA>` for 14 days. Linux remains a portability compile/test target where practical, even though Windows is the first product platform.

## Technical Preview release

Zorya Technical Preview packages target Windows 10/11 x86-64 and are intentionally not described as general-purpose or production-ready browsers. The 0.3.0 candidate is described in [release notes](docs/releases/0.3.0.md); public availability is determined by the [GitHub Releases page](https://github.com/StanleyLl0yd/zorya/releases). The historical [0.1.0 prerelease](https://github.com/StanleyLl0yd/zorya/releases/tag/v0.1.0) remains immutable.

The release-candidate workflow builds `target/release/zorya.exe` from the locked dependency graph, verifies the exact Cargo/binary version, runs the release-mode native smoke matrix, generates a dependency license bundle, packages the executable with preview notes and licenses, records a SHA-256 digest, extracts the resulting ZIP, and repeats packaged verification before retaining the candidate artifact.

Technical Preview packages are unsigned and have no installer or updater. The repository has advanced substantially since the original preview release; the package notes shipped by current release-candidate builds describe the current executable rather than preserving old pre-Z3 limitations. The historical release notes under `docs/releases/0.1.0.md` remain historical provenance for the published prerelease.

See `README-TECHNICAL-PREVIEW.md` for the package-specific current scope and known limitations.

## Rarog dependency

Zorya pins every Rarog crate to the same specific Git commit in `Cargo.toml` for reproducible builds. Engine updates are intentional dependency changes: update the revision, review the upstream changes, regenerate `Cargo.lock`, and run the full Zorya verification matrix including dependency/security gates.

See `docs/DEPENDENCIES.md`.

## Project documents

- `docs/ARCHITECTURE.md` — ownership and trust boundaries;
- `docs/ROADMAP.md` — release-oriented product milestones;
- `docs/DEVELOPMENT_STRATEGY.md` — product execution strategy;
- `docs/agent/CHECKPOINT.md` — current implementation and verification checkpoint;
- `docs/RELEASING.md` — release-candidate and publication gates;
- `docs/BRANDING.md` — project icon, palette and visual-language rules;
- `AGENTS.md` — mandatory rules for automated coding agents;
- `CONTRIBUTING.md` — contribution workflow;
- `SECURITY.md` — vulnerability reporting guidance.

## License

Apache License 2.0.
