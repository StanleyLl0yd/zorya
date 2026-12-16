<p align="center">
  <img src="assets/branding/zorya-icon.png" alt="Zorya" width="160" height="160">
</p>

<h1 align="center">Zorya 0.3.1 Technical Preview</h1>

<p align="center">
  Early Windows technical preview powered by the Rarog Web Engine.
</p>

This package is an experimental Windows build of Zorya, a desktop browser powered by the Rarog Web Engine. It is a technical preview, not a general-purpose or production-ready browser.

## What this build proves

- a real native Windows application window and Zorya-owned multi-tab browser model;
- one Rarog View per materialized tab with identity/generation-safe activation and close handoff;
- off-UI-thread Rarog rendering and native DX12 presentation through Rarog's public platform/compositor boundary;
- deterministic `about:blank` startup for a fresh profile and real HTTP(S) document navigation through Rarog's supported Fetch/navigation contract;
- locked, versioned profile persistence for settings, browsing history, bookmarks and session restore through a bounded background worker;
- stale-safe profile replacement and committed-session restoration into fresh runtime browser identities;
- a release-mode executable built from the locked dependency graph and packaged with provenance and third-party license evidence.

## Known limitations

- The Rarog #361 integration replaces the horizontal text placeholders observed during earlier Windows acceptance (#235) with antialiased glyph painting using bundled DejaVu Sans Mono and DejaVu Sans and per-grapheme fallback. The supported preview targets readable Latin and Cyrillic; layout still uses fixed cell metrics rather than CSS font-family matching or proportional advances. Successful navigation and frame presentation alone do not certify visual readability; physical Windows acceptance of this candidate remains required.

- Browser-owned address entry, tab strip and navigation controls are available. Full editing, accessibility, clipboard, IME and mouse drag-and-drop tab reorder remain unavailable.
- Vertical wheel scrolling of committed HTTP(S) documents uses Rarog's root-scroll API. Supported same-origin links activate with an unmodified primary click at the same presented viewport pixel; bounded same-origin document redirects follow the Rarog exchange policy. Linked same-origin UTF-8 CSS and static PNG images load asynchronously after the first frame under explicit resource limits. Subresource redirects, cross-origin resources, scripts, external fonts and other image codecs are not supported. Nested/horizontal scrolling and general Web keyboard, pointer and IME dispatch remain unavailable.
- Committed page titles appear in tab labels when safely representable by the ASCII chrome font; other titles retain the URL fallback. Titles do not identify the security origin. New committed-page bookmarks still start with an empty title; users can rename them.
- Full GPU device-loss recovery is not available yet pending a stable Rarog recovery contract.
- Profile/settings/history/bookmark/session persistence exists. This build includes paged native History and Bookmarks access and a committed-page Save/Remove control; profile creation and rename are available; profile deletion and broader management UI remain incomplete.
- Downloads, installer and updater are not implemented yet.
- The executable is not code-signed, so Windows may show a reputation or SmartScreen warning.

These limitations are intentional. Zorya does not reproduce missing Web-engine behavior inside the browser repository just to make the preview appear more complete.

## Run

Windows 10/11 x86-64 is the first release target.

Extract the ZIP and double-click `zorya.exe` in Explorer. The Windows GUI executable does not allocate a console at normal launch. From PowerShell, use a pipeline to capture command output and wait for completion. If interactive startup or later fatal failure exits the application, detailed diagnostics remain available through `.\zorya.exe 2>&1 | Out-String`. A best-effort, fixed, non-overwriting `%TEMP%\Zorya-launch-failure.txt` marker records only a generic failure; it is not a log of URLs or raw errors. An existing marker is retained, so it may describe an earlier launch.

A fresh profile starts from the committed `about:blank` browser state. A profile with a persisted session can restore its committed window/tab order, locations and active selection using fresh process-local browser identities.

Explicit HTTP(S) startup navigation:

    zorya.exe --open https://example.com/

This opens the requested document in the active startup tab, replacing its automatic restored-page reload while keeping the existing session and history. Input is validated using Rarog's canonical URL parser and the existing persistence size limits. Unsupported schemes, embedded credentials and malformed or oversized input fail before native startup. If the document fails to load, the browser keeps the native window and last committed page available, shows a bounded failure category, and permits another address submission. Focusing the address field after failure restores the failed target for editing or explicit retry. Each HTTP exchange has a 15-second connection deadline and a 60-second total deadline; backend error details are not exposed. System proxy auto-discovery is not enabled in this version. The existing native HTTP smoke exercises successful startup, and the isolated address smoke rejects an unsupported initial response before retrying through presented chrome.

Click the address field or press Ctrl+L, Alt+D or F6, enter an absolute HTTP(S) URL or an unambiguous host (for example `example.com`) and press Enter. Host-only input defaults to HTTPS, including explicit host ports, and is never retried automatically over HTTP. Search text, ambiguous locations and unsupported schemes are rejected rather than sent to a search provider. The `--open` command still requires an explicit HTTP(S) URL. Escape cancels editing. After focusing the address field, click within the displayed text to position the caret or Shift-click to extend the selection. Ctrl+A selects all, Shift+Left/Right/Home/End selects a range for replacement or deletion, and F5 uses the same Reload/Stop action as Ctrl+R. The address editor displays its selected range and keeps UTF-8 character boundaries intact; typed input is still ASCII-only. Basic address editing, clickable tab selection/new/close and Back/Forward/Reload/Stop use the same product navigation state. Home or Alt+Home returns to the bundled start page in the current tab, preserving Back navigation. Ctrl+1 through Ctrl+8 select tabs by current full order, including tabs outside the visible strip; Ctrl+9 selects the last tab. Ctrl+PageUp/PageDown cycle through tabs. Unavailable tab numbers are ignored. The independent page-Origin row reflects the actual committed Rarog document, not an edited or pending address. The native address smoke exercises field hit testing, rejection of an unsupported scheme, HTTP navigation, post-commit presentation, vertical root scrolling, Save/Remove, bookmark filter rejection/clear/match and fresh navigation from the actual presented bookmark and history lists.

Closing a native window containing multiple tabs asks for confirmation by default. Choose Cancel (Escape) to keep browsing or Close (Enter) to start graceful shutdown and preserve the session. Repeating the window close request does not confirm it. The Profiles panel provides a per-profile Confirm close toggle. Closing one tab with Ctrl+W is unchanged.

Reopen a recently closed tab with Ctrl+Shift+T or the Reopen button when the library panel is closed. Up to 16 supported committed locations are retained in memory in reverse close order, for the current profile session only. The restored tab is appended and selected using a fresh identity and ordinary Rarog reload; previous back/forward history, pending addresses and Web state are not restored. The list is cleared on profile switch and shutdown.

Move the active tab one position left or right with Ctrl+Shift+PageUp or Ctrl+Shift+PageDown, or the Move buttons on sufficiently wide native chrome. Moving does not wrap at either end, change the selected tab or reload its document. The active profile's session order follows the move. Mouse drag-and-drop remains unavailable.

Use History (Ctrl+H) or Bookmarks (Ctrl+Shift+B) to browse the active profile's entries three at a time; the arrow buttons change pages. On sufficiently tall windows, click Filter and type a case-sensitive address or bookmark-name substring (up to 128 printable ASCII bytes; History matches addresses only). Results update locally, with no network request. Ctrl+A selects the filter text, Backspace edits it, Enter or Escape leaves filter editing, and Clear removes the filter. Closing or switching the panel, tab, or profile discards the filter; it is never persisted. Click an enabled HTTP(S) entry to navigate in the current tab, or Ctrl+click to open a new foreground tab. In unfiltered History, click Clear all and then Clear all visits to remove the active profile's visits; Cancel leaves them intact. Confirmation is bound to the exact profile, presentation and history revision. The empty snapshot is persisted through the ordinary asynchronous history save path. This does not clear bookmarks, open tabs, back/forward history or retained recovery generations. Save/Remove toggles a presented committed HTTP(S) page; Escape closes the list. Other schemes remain unavailable for navigation through this list. On sufficiently tall windows, Rename in Bookmarks opens the existing native name editor with the current title selected. Enter a printable ASCII name (up to 1024 bytes), or erase the name to show only the URL. Save (or Enter) updates only the exact bookmark title; Cancel (or Escape) leaves it unchanged. Named rows display the name and a separately clipped URL; navigation still uses the stored address, never the label. Each History or Bookmarks row has a separate Remove button for that exact entry; it does not navigate or remove other entries at the same address. This is removal from the current library, not secure erasure: recovery generations and other browser data may retain the address.

The browser includes a Profiles picker and a Theme control. Profiles opens a bounded list of existing complete profiles; select an enabled entry to switch, with the old profile flushed before replacement. Theme cycles System/Light/Dark for the active profile's native window preference; it does not change Web rendering or recolor the custom chrome. The profile-management controls include New profile and Rename for active and inactive profiles. Enter an ASCII name (up to 64 bytes, without leading/trailing whitespace), use Ctrl+A to select all, Backspace to delete, Enter or Create/Save to submit, and Escape or Cancel to discard. The picker refreshes after a successful operation without switching the active profile. Renaming the active profile keeps its tabs, session and data, updates the window title after the metadata write succeeds, and does not move the profile directory. Profile deletion remains unavailable.

To verify the packaged version without opening a window:

    .\zorya.exe --version | Out-String

Expected output for the current package version:

    Zorya 0.3.1

The browser also materializes restored background tabs on selection or active-tab close fallback, replaying the committed location through Rarog on demand.

## Verification

The separate Public document compatibility workflow exercises fixed public HTTPS pages (Example Domain, IANA reserved domains and RFC 9110) through the same startup navigation and native frame path. Each case uses a newly created isolated profile directory and a 90-second process deadline. Direct developer invocations require a fresh absolute `ZORYA_PUBLIC_SMOKE_ROOT` with an existing parent directory; existing roots are refused, normal profiles are never selected, and scratch data is retained for diagnosis. A successful case requires the exact expected committed location, HTTP 200, a nonempty source, current address presentation, remote document authority and a fresh Rarog frame. It does not certify pixel accuracy, resources, links, forms, scripts or general site compatibility. External failures are reported separately from the deterministic mandatory CI gates. Hosted Windows observations at Rarog revision `55da9d3478cb260614e8788573d4fb4e60b9f592`: Example Domain and IANA reserved domains committed and presented; RFC 9110 was rejected with `UnsupportedEncoding` (see [#215](https://github.com/StanleyLl0yd/zorya/issues/215)). That historical run required an explicit UTF-8 HTTP charset; the subsequent reviewed engine integration accepts supported UTF-8 declarations including BOM and HTML metadata. Later fixed public HTTPS observations passed all three cases on the then-current 0.3.0 development pin; the exact final release candidate still requires its own relevant verification. Other encodings and general site compatibility remain unsupported. This diagnostic is not enabled during ordinary browser startup. It runs on its introducing workflow/script PR changes and can be dispatched explicitly after integration.

The release candidate is built with Cargo's release profile and must pass:

- locked dependency resolution and dependency-license preflight;
- release build and exact version check;
- the real native-window/Rarog/DX12 smoke path;
- native tab activation, close and rapid-supersession smokes;
- real HTTP startup and browser address-entry navigation smoke coverage;
- profile-cycle and persisted color-scheme smokes;
- two-run bookmark and session-restore persistence/reload smokes;
- committed-page bookmark-toggle persistence/reload coverage;
- package integrity hashing and third-party license bundle generation;
- provenance recording for the exact Zorya build checkout, source head and resolved Rarog commit;
- extraction and packaged-executable verification.

The package includes `BUILD-INFO.txt` with the exact build-checkout commit, source-head commit, target, Rarog revision and Rust/Cargo tool versions used for that candidate. Pull-request candidates can have different build/source commits because GitHub verifies the proposed source against the current base through a synthetic merge checkout; a release candidate built from `main` records the release commit as both.

The normal repository gates separately enforce formatting, check, Clippy, tests, Linux portability, Rust 1.87 MSRV, Dependency Review, RustSec audit, secret scanning, CodeQL and CI supply-chain policy.

## License

Zorya is licensed under Apache-2.0. The package includes Zorya's `LICENSE` and a generated `THIRD_PARTY_LICENSES` directory containing license/notice evidence for the non-development packages reachable from Zorya in Cargo's Windows x86-64 resolved dependency graph.
