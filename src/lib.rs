mod app;
#[cfg(any(target_os = "windows", test))]
mod async_lifecycle;
mod bookmarks;
#[cfg(target_os = "windows")]
mod branding;
mod browsing_history;
mod chrome;
mod commands;
pub mod engine;
mod engine_authority;
mod http_transport;
#[cfg(test)]
mod internal_page_authority_tests;
mod navigation;
mod network_target_policy;
mod platform;
mod presentation_handoff;
mod privileged_request;
mod profile;
mod profile_bookmarks_scheduler;
mod profile_catalog;
mod profile_history_scheduler;
mod profile_lock;
mod profile_metadata;
mod profile_path;
mod profile_runtime;
mod profile_session_restore_scheduler;
mod profile_settings_scheduler;
mod profile_worker;
#[cfg(any(target_os = "windows", test))]
mod recently_closed_tabs;
mod session_restore;
mod session_restore_sync;
mod tab_activation;
mod tab_close;
mod tab_strip;

pub use app::{
    BrowserApp, BrowserModelError, BrowserNavigationCommit, BrowserWindow, BrowserWindowId, Tab,
    TabCloseResult, TabId,
};
pub use bookmarks::{
    BOOKMARKS_SCHEMA_VERSION, Bookmark, BookmarkId, BookmarksCleanupWarning, BookmarksError,
    BookmarksLoad, BookmarksRecovery, BookmarksSave, BookmarksSnapshot, BookmarksStore,
    MAX_BOOKMARK_LOCATION_BYTES, MAX_BOOKMARK_TITLE_BYTES, MAX_BOOKMARKS,
    MAX_BOOKMARKS_RECORD_BYTES,
};
pub use browsing_history::{
    BROWSING_HISTORY_SCHEMA_VERSION, BrowsingHistoryCleanupWarning, BrowsingHistoryError,
    BrowsingHistoryLoad, BrowsingHistoryRecord, BrowsingHistoryRecovery, BrowsingHistorySave,
    BrowsingHistorySnapshot, BrowsingHistoryStore, BrowsingHistoryVisit, BrowsingHistoryVisitId,
    MAX_BROWSING_HISTORY_RECORD_BYTES, MAX_BROWSING_HISTORY_VISITS, MAX_HISTORY_LOCATION_BYTES,
};
pub use chrome::{AddressBarEdit, AddressBarState, AddressBarSubmission, WindowChromeSnapshot};
pub use commands::{BrowserCommand, BrowserCommandEffect};
pub use navigation::{
    HistoryEntry, HistoryEntryId, NavigationControls, NavigationFailure, NavigationId,
    NavigationIntent, NavigationIntentKind, NavigationStart, ReloadControl, TabNavigation,
};
pub use network_target_policy::{EngineNetworkAuthorizationResult, EngineNetworkTargetDecision};
pub use presentation_handoff::{
    CurrentFramePermit, PresentationFramePermit, PresentationGeneration, PresentationHandoffError,
    PresentationTransitionStart, TabPresentationHandoff, TargetFramePermit, WebContentPresentation,
};
pub use privileged_request::{
    DEFAULT_MAX_PENDING_PRIVILEGED_CLIPBOARD_TEXT_BYTES,
    DEFAULT_MAX_PENDING_PRIVILEGED_NETWORK_BODY_BYTES, DEFAULT_MAX_PENDING_PRIVILEGED_REQUESTS,
    EngineClipboardOperationKind, EngineClipboardPermissionRequest,
    EngineClipboardPrivilegedRequest, EngineClipboardRequestDecision,
    EngineNetworkPrivilegedRequest, EnginePrivilegedRequestError, EnginePrivilegedRequestId,
    EnginePrivilegedRequestTracker, MAX_PRIVILEGED_CLIPBOARD_TEXT_BYTES,
    MAX_PRIVILEGED_NETWORK_BODY_BYTES, MAX_PRIVILEGED_NETWORK_DESTINATION_BYTES,
    MAX_PRIVILEGED_NETWORK_HEADER_BYTES, MAX_PRIVILEGED_NETWORK_HEADERS,
    MAX_PRIVILEGED_NETWORK_RESPONSE_BODY_BYTES, MAX_PRIVILEGED_NETWORK_TARGET_BYTES,
};
pub use profile::{
    MAX_SETTING_KEY_BYTES, MAX_SETTING_VALUE_BYTES, MAX_SETTINGS_ENTRIES,
    MAX_SETTINGS_RECORD_BYTES, ProfileStorageError, ProfileStore, SETTINGS_SCHEMA_VERSION,
    SettingsCleanupWarning, SettingsLoad, SettingsRecovery, SettingsSave, SettingsSnapshot,
};
pub use profile_bookmarks_scheduler::{
    ProfileBookmarksSavePolicy, ProfileBookmarksSavePolicyError, ProfileBookmarksSaveScheduler,
    ProfileBookmarksSaveUrgency,
};
pub use profile_catalog::{
    MAX_DISCOVERED_PROFILES, MAX_PROFILE_CATALOG_DIRECTORY_ENTRIES,
    MAX_PROFILE_IDENTITY_DIRECTORY_ENTRIES, PROFILE_IDENTITY_DIRECTORY_NAME,
    PROFILE_IDENTITY_SCHEMA_VERSION, PROFILE_READY_DIRECTORY_NAME, ProfileCatalog,
    ProfileCatalogCreateError, ProfileCatalogCreateIntent, ProfileCatalogDiscoverIntent,
    ProfileCatalogEntry, ProfileCatalogError, ProfileCatalogRenameError,
    ProfileCatalogRenameIntent, ProfileIdentityError, ProfileStorageId, load_profile_storage_id,
};
pub use profile_history_scheduler::{
    ProfileHistorySavePolicy, ProfileHistorySavePolicyError, ProfileHistorySaveScheduler,
    ProfileHistorySaveUrgency,
};
pub use profile_lock::{
    MAX_PROFILE_LOCK_BYTES, PROFILE_LOCK_FILE_NAME, ProfileLock, ProfileLockError, ProfileLockOwner,
};
pub use profile_metadata::{
    MAX_PROFILE_DISPLAY_NAME_BYTES, MAX_PROFILE_METADATA_DIRECTORY_ENTRIES,
    PROFILE_METADATA_DIRECTORY_NAME, PROFILE_METADATA_SCHEMA_VERSION, ProfileDisplayName,
    ProfileDisplayNameError, ProfileMetadata, ProfileMetadataError, load_profile_metadata,
};
pub use profile_runtime::{
    ActiveProfile, ColorSchemePreference, PreparedProfile, ProductSettings,
    ProfileBookmarkToggleOutcome, ProfileBookmarksRuntimeError, ProfileBookmarksSaveCompletion,
    ProfileBookmarksSaveId, ProfileBookmarksSaveIntent, ProfileHistorySaveCompletion,
    ProfileHistorySaveId, ProfileHistorySaveIntent, ProfileId, ProfilePreparationError,
    ProfileRuntime, ProfileRuntimeError, ProfileSelectionCommit, ProfileSelectionCommitError,
    ProfileSelectionId, ProfileSelectionIntent, ProfileSelectionStart,
    ProfileSessionRestoreRuntimeError, ProfileSessionRestoreSaveCompletion,
    ProfileSessionRestoreSaveId, ProfileSessionRestoreSaveIntent, ProfileSettingsError,
    ProfileSettingsSaveCompletion, ProfileSettingsSaveId, ProfileSettingsSaveIntent,
};
pub use profile_session_restore_scheduler::{
    ProfileSessionRestoreSavePolicy, ProfileSessionRestoreSavePolicyError,
    ProfileSessionRestoreSaveScheduler, ProfileSessionRestoreSaveUrgency,
};
pub use profile_settings_scheduler::{
    ProfileSettingsSavePolicy, ProfileSettingsSavePolicyError, ProfileSettingsSaveScheduler,
    ProfileSettingsSaveUrgency,
};
pub use profile_worker::{
    PROFILE_WORKER_COMMAND_QUEUE_CAPACITY, ProfileWorker, ProfileWorkerCompletion,
    ProfileWorkerSpawnError, ProfileWorkerSubmitError,
};
pub use session_restore::{
    MAX_SESSION_LOCATION_BYTES, MAX_SESSION_RESTORE_RECORD_BYTES, MAX_SESSION_TABS,
    MAX_SESSION_TABS_PER_WINDOW, MAX_SESSION_WINDOWS, SESSION_RESTORE_SCHEMA_VERSION,
    SessionRestoreCleanupWarning, SessionRestoreError, SessionRestoreLoad, SessionRestoreRecovery,
    SessionRestoreSave, SessionRestoreSnapshot, SessionRestoreStore, SessionTab, SessionTabId,
    SessionWindow, SessionWindowId,
};
pub use session_restore_sync::{
    ProfileSessionRestoreStartup, ProfileSessionRestoreSync, ProfileSessionRestoreSyncError,
    ProfileSessionRestoreSyncOutcome,
};
pub use tab_activation::{
    TabActivationId, TabActivationIntent, TabActivationStart, TabCycleDirection,
};
pub use tab_close::{
    ActiveTabCloseHandoff, LastTabCloseHandoff, TabCloseCommitError, TabCloseStart,
};
pub use tab_strip::{TabStripItemSnapshot, TabStripSnapshot};

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::Interactive)
}

/// Opens an explicitly requested HTTP(S) document in the active startup tab.
pub fn run_open(location: &str) -> Result<(), Box<dyn std::error::Error>> {
    let location = validate_startup_location(location)?;
    platform::run_with_location(platform::RunMode::Interactive, Some(location))
}

fn validate_startup_location(location: &str) -> std::io::Result<String> {
    parse_http_location(location).map(|url| url.as_str().to_owned())
}

fn parse_http_location(location: &str) -> std::io::Result<rarog_url::WebUrl> {
    let invalid = || {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "startup URL must be bounded, absolute HTTP(S), without user credentials or control characters",
        )
    };
    let max = MAX_SESSION_LOCATION_BYTES.min(MAX_HISTORY_LOCATION_BYTES);
    if location.len() > max || location.chars().any(char::is_control) {
        return Err(invalid());
    }
    let url = rarog_url::WebUrl::parse(location).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.as_str().len() > max
    {
        return Err(invalid());
    }
    Ok(url)
}

#[cfg(any(target_os = "windows", test))]
fn validate_address_location(input: &str) -> std::io::Result<String> {
    let invalid = || {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "address must be an HTTP(S) URL or an unambiguous host",
        )
    };
    if input.len() > MAX_SESSION_LOCATION_BYTES.min(MAX_HISTORY_LOCATION_BYTES)
        || input.chars().any(char::is_control)
    {
        return Err(invalid());
    }
    let input = input.trim_matches(' ');
    if let Ok(url) = parse_http_location(input) {
        return Ok(url.as_str().to_owned());
    }
    let authority = input.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty()
        || input.contains('\\')
        || input.chars().any(char::is_whitespace)
        || authority.contains(['@', '%'])
        || (authority.ends_with(':') && input[authority.len()..].starts_with("//"))
    {
        return Err(invalid());
    }
    let url = parse_http_location(&format!("https://{input}")).map_err(|_| invalid())?;
    let unambiguous_host = match url.host() {
        Some(rarog_url::UrlHost::Domain(domain)) => {
            let domain = domain.strip_suffix('.').unwrap_or(&domain);
            domain == "localhost"
                || (domain.contains('.') && domain.split('.').all(|label| !label.is_empty()))
        }
        Some(rarog_url::UrlHost::Ipv4(address)) => {
            authority.split(':').next() == Some(address.to_string().as_str())
        }
        Some(rarog_url::UrlHost::Ipv6(_)) => authority.starts_with('['),
        None => false,
    };
    if !unambiguous_host {
        return Err(invalid());
    }
    Ok(url.as_str().to_owned())
}

#[doc(hidden)]
pub fn run_native_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterFirstPresentation)
}

#[doc(hidden)]
pub fn run_native_tab_activation_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterTabActivation)
}

#[doc(hidden)]
pub fn run_native_tab_close_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterTabClose)
}

#[doc(hidden)]
pub fn run_native_tab_supersession_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterRapidTabActivation)
}

#[doc(hidden)]
pub fn run_native_http_navigation_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterRealHttpNavigation)
}

fn public_document_smoke_location(case: &str) -> std::io::Result<&'static str> {
    match case {
        "example" => Ok("https://example.com/"),
        "iana" => Ok("https://www.iana.org/domains/reserved"),
        "rfc" => Ok("https://www.rfc-editor.org/rfc/rfc9110.html"),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "unsupported public document smoke case",
        )),
    }
}

#[doc(hidden)]
pub fn run_native_public_document_smoke(case: &str) -> Result<(), Box<dyn std::error::Error>> {
    let location = validate_startup_location(public_document_smoke_location(case)?)?;
    platform::run_with_location(platform::RunMode::ExitAfterPublicDocument, Some(location))
}

#[doc(hidden)]
pub fn run_native_address_navigation_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterAddressNavigation)
}

#[doc(hidden)]
pub fn run_native_profile_cycle_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterProfileCycle)
}

#[doc(hidden)]
pub fn run_native_color_scheme_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterColorSchemeCycle)
}

#[doc(hidden)]
pub fn run_native_bookmarks_persistence_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterBookmarksPersistence)
}

#[doc(hidden)]
pub fn run_native_session_restore_persistence_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterSessionRestorePersistence)
}

#[doc(hidden)]
pub fn run_native_bookmark_toggle_add_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterBookmarkToggleAdd)
}

#[doc(hidden)]
pub fn run_native_bookmark_toggle_remove_smoke() -> Result<(), Box<dyn std::error::Error>> {
    platform::run(platform::RunMode::ExitAfterBookmarkToggleRemove)
}

#[cfg(test)]
mod startup_location_tests {
    use super::*;

    #[test]
    fn accepts_canonical_http_and_https() {
        assert_eq!(
            validate_startup_location("HTTP://Example.COM:80/a/../b").unwrap(),
            "http://example.com/b"
        );
        assert_eq!(
            validate_startup_location("https://example.test/").unwrap(),
            "https://example.test/"
        );
    }

    #[test]
    fn rejects_unsupported_malformed_and_credentialed_input() {
        for input in [
            "",
            "example.test",
            "file:///C:/Windows",
            "data:text/html,hi",
            "javascript:alert(1)",
            "blob:https://example.test/id",
            "https://user:secret@example.test/",
            "https://example.test/\n",
            "https://[invalid]",
        ] {
            assert!(validate_startup_location(input).is_err());
        }
    }

    #[test]
    fn address_entry_infers_https_only_for_unambiguous_hosts() {
        for (input, expected) in [
            ("example.test", "https://example.test/"),
            (
                " Example.COM:8443/path?q=1 ",
                "https://example.com:8443/path?q=1",
            ),
            ("127.0.0.1:8443", "https://127.0.0.1:8443/"),
            ("[::1]:8443", "https://[::1]:8443/"),
            ("localhost:8443", "https://localhost:8443/"),
            ("http://example.test/path", "http://example.test/path"),
            (
                "example.test/?next=https://other.test/",
                "https://example.test/?next=https://other.test/",
            ),
        ] {
            assert_eq!(validate_address_location(input).unwrap(), expected);
        }
        assert!(validate_startup_location("example.test").is_err());
    }

    #[test]
    fn address_entry_rejects_search_text_credentials_and_ambiguous_locations() {
        for input in [
            "",
            "singleword",
            "search words",
            "example.test search",
            "example.test:bad",
            "/example.test",
            "//example.test",
            r"\example.test",
            "@example.test",
            "example.test@other.test",
            "https://user:secret@example.test/",
            "file:///C:/Windows",
            "javascript:alert(1)",
            "data:text/html,test",
            "ftp://example.test/",
            "blob:https://example.test/id",
            "123",
            "0x7f.1",
            "127.1",
            "example..test",
            "%65xample.test",
            "https://[invalid]",
            "https://example.test/\n",
        ] {
            assert!(validate_address_location(input).is_err(), "{input}");
        }
        let max = MAX_SESSION_LOCATION_BYTES.min(MAX_HISTORY_LOCATION_BYTES);
        let oversized = format!("example.test/{}", "a".repeat(max));
        assert!(validate_address_location(&oversized).is_err());
    }

    #[test]
    fn public_document_smoke_accepts_only_fixed_canonical_https_cases() {
        for case in ["example", "iana", "rfc"] {
            let location = public_document_smoke_location(case).unwrap();
            assert!(location.starts_with("https://"));
            assert_eq!(validate_startup_location(location).unwrap(), location);
        }
        for case in ["", "https://example.com/", "EXAMPLE", "../example"] {
            assert!(public_document_smoke_location(case).is_err());
        }
    }

    #[test]
    fn rejects_raw_and_canonical_locations_exceeding_persistence_bounds() {
        let max = MAX_SESSION_LOCATION_BYTES.min(MAX_HISTORY_LOCATION_BYTES);
        let raw = format!("https://example.test/{}", "a".repeat(max));
        assert!(validate_startup_location(&raw).is_err());
        let expanding = format!("https://example.test/{}", "é".repeat(max / 4));
        assert!(expanding.len() < max);
        assert!(validate_startup_location(&expanding).is_err());
    }
}
