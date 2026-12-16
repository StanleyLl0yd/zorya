use super::RunMode;
use super::chrome_layout::{
    AddressCursor, AddressKey, ChromeAction, ChromeFrame, ChromeLayout, LibraryChrome,
    LibraryEntryId, LibraryFilter, LibraryKind, LibraryNameEditor, LibraryNameTarget,
    LibrarySelection, ProfileChrome, WindowClosePrompt, home_available,
};
use super::chrome_renderer::ChromeRenderer;
use crate::async_lifecycle::{
    AsyncRequestSequence, AsyncTarget, CancellationToken, PendingRequest,
};
use crate::branding::application_icon;
use crate::engine::{
    EngineCommittedDocumentAuthority, EngineFrameCause, EngineFrameRequest, EngineHost,
    EngineInternalPage, EngineNavigationPoll, EngineNavigationRequest, MAX_ROOT_SCROLL_DELTA,
    PNG_SMOKE_FIXTURE, PreparedLinkNavigation, Viewport,
};
use crate::recently_closed_tabs::RecentlyClosedTabs;
use crate::{
    ActiveTabCloseHandoff, BrowserApp, BrowserCommand, BrowserCommandEffect,
    BrowserNavigationCommit, BrowserWindowId, ColorSchemePreference, NavigationId, NavigationStart,
    PreparedProfile, PresentationFramePermit, PresentationGeneration, PresentationHandoffError,
    ProfileBookmarkToggleOutcome, ProfileBookmarksSavePolicy, ProfileBookmarksSaveScheduler,
    ProfileBookmarksSaveUrgency, ProfileCatalogCreateError, ProfileCatalogCreateIntent,
    ProfileCatalogDiscoverIntent, ProfileCatalogEntry, ProfileCatalogRenameError,
    ProfileCatalogRenameIntent, ProfileHistorySavePolicy, ProfileHistorySaveScheduler,
    ProfileHistorySaveUrgency, ProfileId, ProfileLock, ProfileLockOwner, ProfilePreparationError,
    ProfileRuntime, ProfileRuntimeError, ProfileSelectionIntent, ProfileSessionRestoreSavePolicy,
    ProfileSessionRestoreSaveScheduler, ProfileSessionRestoreSaveUrgency,
    ProfileSessionRestoreSync, ProfileSettingsSavePolicy, ProfileSettingsSaveScheduler,
    ProfileSettingsSaveUrgency, ProfileStorageId, ProfileWorker, ProfileWorkerCompletion,
    TabActivationStart, TabCloseStart, TabCycleDirection, TabId, TabPresentationHandoff,
    TargetFramePermit, WebContentPresentation,
};
use pollster::block_on;
use rarog_compositor::{
    CompositorBackend, FrameDecision, FramePlanner, FrameSubmission, SurfaceId, SurfaceSize,
};
use rarog_compositor_wgpu::WgpuCompositorBackend;
use rarog_engine::RequestDestination;
use rarog_platform_windows::{
    WindowsGpuDevice, WindowsGpuError, WindowsGpuSurface, WindowsSurfaceRecovery,
};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Icon, Theme, Window, WindowId};

const START_LOCATION: &str = EngineInternalPage::Start.display_location();
const HTTP_SMOKE_BODY: &str = concat!(
    "<title>HTTP target</title><main>Zorya real HTTP navigation</main>",
    "<div style=\"height:900px;background:#ff0000\"></div>",
    "<div style=\"height:900px;background:#0000ff\"></div>"
);
const NAVIGATION_POLL_INTERVAL: Duration = Duration::from_millis(5);
const PRODUCT_DATA_DIRECTORY: &str = "Zorya";
const PROFILES_DIRECTORY: &str = "Profiles";
const DEFAULT_PROFILE_DIRECTORY: &str = "Default";
const SETTINGS_SAVE_DEBOUNCE_MILLIS: u64 = 1_000;
const SETTINGS_SAVE_MAX_DIRTY_MILLIS: u64 = 10_000;
const SETTINGS_SAVE_MUTATION_THRESHOLD: u64 = 8;
const HISTORY_SAVE_DEBOUNCE_MILLIS: u64 = 5_000;
const HISTORY_SAVE_MAX_DIRTY_MILLIS: u64 = 30_000;
const HISTORY_SAVE_MUTATION_THRESHOLD: u64 = 32;
const BOOKMARKS_SAVE_DEBOUNCE_MILLIS: u64 = 1_000;
const BOOKMARKS_SAVE_MAX_DIRTY_MILLIS: u64 = 10_000;
const BOOKMARKS_SAVE_MUTATION_THRESHOLD: u64 = 8;
const BOOKMARKS_PERSISTENCE_SMOKE_TITLE: &str = "Zorya native bookmark persistence smoke";
const BOOKMARKS_PERSISTENCE_SMOKE_LOCATION: &str =
    "https://example.test/zorya-bookmark-persistence-smoke";
const SESSION_RESTORE_SAVE_DEBOUNCE_MILLIS: u64 = 1_000;
const SESSION_RESTORE_SAVE_MAX_DIRTY_MILLIS: u64 = 10_000;
const SESSION_RESTORE_SAVE_MUTATION_THRESHOLD: u64 = 8;
const SESSION_RESTORE_PERSISTENCE_SMOKE_LOCATION: &str =
    "https://example.test/zorya-session-restore-persistence-smoke";

#[derive(Debug)]
struct NativeProfileClock {
    origin: Instant,
}

impl NativeProfileClock {
    fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }

    fn now_millis(&self) -> u64 {
        u64::try_from(self.origin.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn deadline(&self, millis: u64) -> Option<Instant> {
        self.origin.checked_add(Duration::from_millis(millis))
    }
}

fn native_settings_save_policy() -> ProfileSettingsSavePolicy {
    ProfileSettingsSavePolicy::new(
        SETTINGS_SAVE_DEBOUNCE_MILLIS,
        SETTINGS_SAVE_MAX_DIRTY_MILLIS,
        SETTINGS_SAVE_MUTATION_THRESHOLD,
    )
    .expect("native profile-settings save policy is valid")
}

fn native_history_save_policy() -> ProfileHistorySavePolicy {
    ProfileHistorySavePolicy::new(
        HISTORY_SAVE_DEBOUNCE_MILLIS,
        HISTORY_SAVE_MAX_DIRTY_MILLIS,
        HISTORY_SAVE_MUTATION_THRESHOLD,
    )
    .expect("native browsing-history save policy is valid")
}

fn native_bookmarks_save_policy() -> ProfileBookmarksSavePolicy {
    ProfileBookmarksSavePolicy::new(
        BOOKMARKS_SAVE_DEBOUNCE_MILLIS,
        BOOKMARKS_SAVE_MAX_DIRTY_MILLIS,
        BOOKMARKS_SAVE_MUTATION_THRESHOLD,
    )
    .expect("native bookmarks save policy is valid")
}

fn native_session_restore_save_policy() -> ProfileSessionRestoreSavePolicy {
    ProfileSessionRestoreSavePolicy::new(
        SESSION_RESTORE_SAVE_DEBOUNCE_MILLIS,
        SESSION_RESTORE_SAVE_MAX_DIRTY_MILLIS,
        SESSION_RESTORE_SAVE_MUTATION_THRESHOLD,
    )
    .expect("native session-restore save policy is valid")
}

const fn native_window_theme(preference: ColorSchemePreference) -> Option<Theme> {
    match preference {
        ColorSchemePreference::System => None,
        ColorSchemePreference::Light => Some(Theme::Light),
        ColorSchemePreference::Dark => Some(Theme::Dark),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WorkerNavigationTarget {
    window: BrowserWindowId,
    tab: TabId,
    navigation: NavigationId,
    profile: ProfileId,
}

impl WorkerNavigationTarget {
    const fn new(
        window: BrowserWindowId,
        tab: TabId,
        navigation: NavigationId,
        profile: ProfileId,
    ) -> Self {
        Self {
            window,
            tab,
            navigation,
            profile,
        }
    }
}

enum WorkerNavigationOutcome {
    Committed {
        location: String,
        status: u16,
        source_bytes: usize,
    },
    Failed {
        message: String,
    },
    InternalFailure {
        message: String,
    },
    Stale,
}

#[derive(Clone, Copy)]
struct PendingWorkerNavigation {
    target: WorkerNavigationTarget,
    engine: EngineNavigationRequest,
}

fn spawn_http_smoke_server(
    request_count: usize,
    reject_first: bool,
    link_smoke: bool,
) -> Result<String, std::io::Error> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    thread::Builder::new()
        .name("zorya-http-smoke".into())
        .spawn(move || {
            for index in 0..request_count {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
                let mut request = [0_u8; 4096];
                let mut count = 0;
                while count < request.len() {
                    match stream.read(&mut request[count..]) {
                        Ok(0) | Err(_) => break,
                        Ok(read) => count += read,
                    }
                    if request[..count].windows(2).any(|bytes| bytes == b"\r\n") {
                        break;
                    }
                }
                let body = if link_smoke && index == 0 {
                    r#"<head><title>Link source</title><link rel="stylesheet" href="/zorya-link.css"></head><body style="margin:0"><a href="/zorya-link-target">Next</a></body>"#
                } else if link_smoke && index == 3 {
                    r#"<title>HTTP target</title><main>Zorya real HTTP navigation</main><img src="/zorya-link.png">"#
                } else {
                    HTTP_SMOKE_BODY
                };
                if link_smoke && index == 4 {
                    if !request[..count].starts_with(b"GET /zorya-link.png HTTP/") {
                        return;
                    }
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        PNG_SMOKE_FIXTURE.len()
                    );
                    let _ = stream.write_all(header.as_bytes());
                    let _ = stream.write_all(PNG_SMOKE_FIXTURE);
                    let _ = stream.flush();
                    continue;
                }
                if link_smoke && index == 1 {
                    if !request[..count].starts_with(b"GET /zorya-link.css HTTP/") {
                        return;
                    }
                    let css = "a {display:block;background:#ff0000;width:100px;height:40px;margin-left:64px}";
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/css; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        css.len(),
                        css
                    );
                    let _ = stream.write_all(response.as_bytes());
                    let _ = stream.flush();
                    continue;
                }
                if link_smoke && index == 2 {
                    if !request[..count].starts_with(b"GET /zorya-link-target HTTP/") {
                        return;
                    }
                    let response = b"HTTP/1.1 302 Found\r\nLocation: /zorya-link-final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = stream.write_all(response);
                    let _ = stream.flush();
                    continue;
                }
                if link_smoke
                    && index == 3
                    && !request[..count].starts_with(b"GET /zorya-link-final HTTP/")
                {
                    return;
                }
                let content_type = if reject_first && index == 0 {
                    "text/plain; charset=utf-8"
                } else {
                    "text/html; charset=utf-8"
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        })?;
    Ok(format!("http://{address}/zorya-http-smoke"))
}

fn profiles_root_from_local_app_data(local_app_data: Option<OsString>) -> io::Result<PathBuf> {
    let local_app_data = local_app_data
        .filter(|value| !value.as_os_str().is_empty())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "LOCALAPPDATA is unavailable for Zorya profiles",
            )
        })?;
    Ok(PathBuf::from(local_app_data)
        .join(PRODUCT_DATA_DIRECTORY)
        .join(PROFILES_DIRECTORY))
}

fn profile_root_from_local_app_data(local_app_data: Option<OsString>) -> io::Result<PathBuf> {
    Ok(profiles_root_from_local_app_data(local_app_data)?.join(DEFAULT_PROFILE_DIRECTORY))
}

fn current_unix_millis() -> Result<u64, String> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("system clock precedes Unix epoch: {error}"))?;
    u64::try_from(elapsed.as_millis())
        .map_err(|_| "system time exceeds browsing-history timestamp range".to_string())
}

fn next_profile_cycle_root(
    entries: &[ProfileCatalogEntry],
    active: ProfileStorageId,
) -> Result<Option<PathBuf>, String> {
    let complete = entries
        .iter()
        .filter(|entry| entry.storage_id().is_some() && entry.metadata().is_some())
        .collect::<Vec<_>>();
    let Some(active_index) = complete
        .iter()
        .position(|entry| entry.storage_id() == Some(active))
    else {
        return Err(format!(
            "active profile storage identity {active} is missing from the discovered catalog"
        ));
    };
    if complete.len() < 2 {
        return Ok(None);
    }
    Ok(Some(
        complete[(active_index + 1) % complete.len()]
            .root()
            .to_owned(),
    ))
}

fn browser_navigation_quiescent(browser: &BrowserApp, window: BrowserWindowId) -> bool {
    browser.window(window).is_some_and(|window| {
        window
            .tabs()
            .iter()
            .all(|tab| tab.navigation().pending().is_none())
    })
}

fn record_profile_navigation_at(
    runtime: &mut ProfileRuntime,
    profile: ProfileId,
    visited_unix_millis: u64,
    commit: BrowserNavigationCommit,
) -> Result<(), String> {
    if commit.location() == START_LOCATION {
        return Ok(());
    }
    runtime
        .record_committed_navigation(profile, visited_unix_millis, commit)
        .map(|_| ())
        .map_err(|error| {
            format!(
                "failed to record committed navigation for profile {}: {error}",
                profile.get()
            )
        })
}

fn public_smoke_data_root(root: Option<OsString>) -> io::Result<OsString> {
    let root = root
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "public document smoke requires a fresh absolute ZORYA_PUBLIC_SMOKE_ROOT",
            )
        })?;
    std::fs::create_dir(&root)?;
    Ok(root.into_os_string())
}

pub(crate) fn run_with_location(
    mode: RunMode,
    location: Option<String>,
) -> Result<(), Box<dyn Error>> {
    let http_smoke_location = if mode == RunMode::ExitAfterPublicDocument {
        Some(
            location
                .clone()
                .ok_or_else(|| io::Error::other("public document smoke has no location"))?,
        )
    } else if matches!(
        mode,
        RunMode::ExitAfterRealHttpNavigation | RunMode::ExitAfterAddressNavigation
    ) {
        let reject_first = mode == RunMode::ExitAfterAddressNavigation;
        let request_count = if reject_first { 4 } else { 5 };
        Some(spawn_http_smoke_server(
            request_count,
            reject_first,
            !reject_first,
        )?)
    } else {
        None
    };
    let startup_location = location
        .or_else(|| {
            if matches!(
                mode,
                RunMode::ExitAfterRealHttpNavigation | RunMode::ExitAfterAddressNavigation
            ) {
                http_smoke_location.clone()
            } else {
                None
            }
        })
        .map(|location| crate::validate_startup_location(&location))
        .transpose()?;
    let mut browser = BrowserApp::bootstrap()?;
    let browser_window = browser
        .windows()
        .next()
        .expect("browser bootstrap creates one window")
        .id();
    let tab = browser
        .window(browser_window)
        .and_then(|window| window.active_tab_id())
        .expect("browser bootstrap creates one active tab");
    let event_loop = EventLoop::<WorkerEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let initial_navigation = browser
        .begin_navigation(browser_window, tab, START_LOCATION)?
        .intent()
        .id();
    let proxy = event_loop.create_proxy();
    let local_app_data = if mode == RunMode::ExitAfterPublicDocument {
        Some(public_smoke_data_root(std::env::var_os(
            "ZORYA_PUBLIC_SMOKE_ROOT",
        ))?)
    } else {
        std::env::var_os("LOCALAPPDATA")
    };
    let initial_profile_root = profile_root_from_local_app_data(local_app_data)?;
    let profiles_root = initial_profile_root
        .parent()
        .expect("default profile root has a Profiles parent")
        .to_owned();
    let mut profile_runtime = ProfileRuntime::new();
    let initial_profile_selection = profile_runtime
        .begin_selection(initial_profile_root)?
        .into_intent();
    let profile_worker = ProfileWorker::spawn({
        let proxy = proxy.clone();
        move |completion| {
            let _ = proxy.send_event(WorkerEvent::Profile(Box::new(completion)));
        }
    })?;
    let startup = NativeShellStartup {
        browser,
        browser_window,
        tab,
        initial_navigation,
        profile_runtime,
        profile_worker,
        initial_profile_selection,
        profiles_root,
        startup_location,
        http_smoke_location,
    };
    let mut shell = NativeShell::new(startup, proxy, mode);
    event_loop.run_app(&mut shell)?;

    if let Some(error) = shell.fatal_error.take() {
        return Err(std::io::Error::other(error).into());
    }
    if mode == RunMode::ExitAfterPublicDocument {
        if !shell.public_smoke_presented {
            return Err(
                io::Error::other("public document smoke exited before verification").into(),
            );
        }
        println!("PUBLIC_DOCUMENT_PRESENTED");
    }

    Ok(())
}

enum WorkerEvent {
    Profile(Box<ProfileWorkerCompletion>),
    GpuReady {
        target: AsyncTarget,
        result: Result<Arc<WindowsGpuDevice>, String>,
    },
    Initialized {
        target: AsyncTarget,
        result: Result<(), String>,
    },
    ViewCreated {
        target: AsyncTarget,
        result: Result<(), String>,
    },
    ViewClosed {
        tab: TabId,
        result: Result<(), String>,
    },
    FrameFinished {
        target: AsyncTarget,
        permit: PresentationFramePermit,
        result: Result<FrameOutcome, String>,
    },
    SurfaceReplaced {
        target: AsyncTarget,
        result: Result<(), String>,
    },
    LinkPrepared {
        click: LinkClick,
        result: Result<Option<PreparedLinkNavigation>, String>,
    },
    LinkDiscarded {
        click: LinkClick,
        result: Result<bool, String>,
    },
    DocumentResourceFinished {
        result: Result<(EngineCommittedDocumentAuthority, RequestDestination), String>,
    },
    NavigationFinished {
        target: WorkerNavigationTarget,
        outcome: WorkerNavigationOutcome,
    },
    NavigationDispatchAccepted {
        target: WorkerNavigationTarget,
    },
    NavigationCancelFinished {
        target: WorkerNavigationTarget,
        result: Result<bool, String>,
    },
    ProfileSessionReset {
        target: AsyncTarget,
        result: Result<(), String>,
    },
}

enum WorkerCommand {
    AttachInitialSurface {
        target: AsyncTarget,
        surface: WindowsGpuSurface,
    },
    CreateView {
        target: AsyncTarget,
    },
    CloseView {
        tab: TabId,
    },
    Render {
        target: AsyncTarget,
        permit: PresentationFramePermit,
        chrome: Box<ChromeFrame>,
        scroll: Option<PendingScroll>,
    },
    ReplaceSurface {
        target: AsyncTarget,
        surface: WindowsGpuSurface,
    },
    PrepareLink {
        click: LinkClick,
    },
    DiscardLink {
        click: LinkClick,
        prepared: PreparedLinkNavigation,
    },
    BeginPreparedLink {
        target: WorkerNavigationTarget,
        click: LinkClick,
        prepared: PreparedLinkNavigation,
    },
    BeginNavigation {
        target: WorkerNavigationTarget,
        location: String,
    },
    CancelNavigation {
        target: WorkerNavigationTarget,
    },
    ResetProfileSession {
        target: AsyncTarget,
        generation: PresentationGeneration,
    },
}

struct PresentedFrame {
    document: Option<EngineCommittedDocumentAuthority>,
    title: Option<(NavigationId, Option<String>)>,
    scroll_changed: bool,
    rendered: bool,
}

enum FrameOutcome {
    Presented(PresentedFrame),
    SurfaceRecoveryNeeded(String),
}

struct WorkerHandle {
    sender: SyncSender<WorkerCommand>,
    thread: JoinHandle<()>,
    cancellation: CancellationToken,
}

impl WorkerHandle {
    fn spawn(
        target: AsyncTarget,
        generation: PresentationGeneration,
        proxy: EventLoopProxy<WorkerEvent>,
    ) -> Result<Self, String> {
        let (sender, receiver) = sync_channel(1);
        let cancellation = CancellationToken::new();
        let worker_cancellation = cancellation.clone();
        let thread = thread::Builder::new()
            .name("zorya-render".into())
            .spawn(move || {
                render_worker_main(target, generation, receiver, proxy, worker_cancellation)
            })
            .map_err(|error| format!("failed to start render worker: {error}"))?;

        Ok(Self {
            sender,
            thread,
            cancellation,
        })
    }

    fn attach_initial_surface(
        &self,
        target: AsyncTarget,
        surface: WindowsGpuSurface,
    ) -> Result<(), String> {
        self.send(WorkerCommand::AttachInitialSurface { target, surface })
    }

    fn create_view(&self, target: AsyncTarget) -> Result<(), String> {
        self.send(WorkerCommand::CreateView { target })
    }

    fn close_view(&self, tab: TabId) -> Result<(), String> {
        self.send(WorkerCommand::CloseView { tab })
    }

    fn render(
        &self,
        target: AsyncTarget,
        permit: PresentationFramePermit,
        chrome: ChromeFrame,
        scroll: Option<PendingScroll>,
    ) -> Result<(), String> {
        self.send(WorkerCommand::Render {
            target,
            permit,
            chrome: Box::new(chrome),
            scroll,
        })
    }

    fn replace_surface(
        &self,
        target: AsyncTarget,
        surface: WindowsGpuSurface,
    ) -> Result<(), String> {
        self.send(WorkerCommand::ReplaceSurface { target, surface })
    }

    fn begin_navigation(
        &self,
        target: WorkerNavigationTarget,
        location: String,
    ) -> Result<(), String> {
        self.send(WorkerCommand::BeginNavigation { target, location })
    }

    fn cancel_navigation(&self, target: WorkerNavigationTarget) -> Result<(), String> {
        self.send(WorkerCommand::CancelNavigation { target })
    }

    fn reset_profile_session(
        &self,
        target: AsyncTarget,
        generation: PresentationGeneration,
    ) -> Result<(), String> {
        self.send(WorkerCommand::ResetProfileSession { target, generation })
    }

    fn send(&self, command: WorkerCommand) -> Result<(), String> {
        if self.cancellation.is_cancelled() {
            return Err("render worker is cancelled".into());
        }

        self.sender.try_send(command).map_err(|error| match error {
            TrySendError::Full(_) => "render worker command queue is full".into(),
            TrySendError::Disconnected(_) => "render worker is unavailable".into(),
        })
    }

    fn shutdown(self) {
        self.cancellation.cancel();
        drop(self.sender);
        drop(self.thread);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProfileLockReleasePurpose {
    RejectedSelection,
    ReplacedProfile,
    ActiveShutdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingProfileLockRelease {
    owner: ProfileLockOwner,
    purpose: ProfileLockReleasePurpose,
}

struct PendingNativeTabCreate {
    target: AsyncTarget,
    kind: NativeTabCreateKind,
}

enum NativeTabCreateKind {
    New {
        profile: ProfileId,
        navigation: NavigationId,
        activate_after_create: bool,
        location: Option<String>,
    },
    Restored {
        profile: ProfileId,
        action: RestoredTabAction,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RestoredTabAction {
    Activate(TabActivationStart),
    Reopen(TabActivationStart),
    CloseFallback(ActiveTabCloseHandoff),
}

impl RestoredTabAction {
    fn activation(self) -> TabActivationStart {
        match self {
            Self::Activate(start) | Self::Reopen(start) => start,
            Self::CloseFallback(close) => close.activation(),
        }
    }

    fn is_current(self, browser: &BrowserApp, window: BrowserWindowId, source: TabId) -> bool {
        let start = self.activation();
        let intent = start.intent();
        start.superseded().is_none()
            && intent.from() == source
            && browser.window(window).is_some_and(|window| {
                window.pending_tab_activation() == Some(intent)
                    && window.active_tab_id() == Some(source)
                    && window.tab(intent.to()).is_some_and(|tab| {
                        tab.navigation().current_entry().is_some()
                            && tab.navigation().pending().is_none()
                    })
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingProfileCatalogDiscovery {
    intent: ProfileCatalogDiscoverIntent,
    submitted: bool,
    picker: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ProfileMutationIntent {
    Create(ProfileCatalogCreateIntent),
    Rename(ProfileCatalogRenameIntent),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PendingProfileMutation {
    intent: ProfileMutationIntent,
    submitted: bool,
}

struct NativeShellStartup {
    browser: BrowserApp,
    browser_window: BrowserWindowId,
    tab: TabId,
    initial_navigation: NavigationId,
    profile_runtime: ProfileRuntime,
    profile_worker: ProfileWorker,
    initial_profile_selection: ProfileSelectionIntent,
    profiles_root: PathBuf,
    startup_location: Option<String>,
    http_smoke_location: Option<String>,
}

#[derive(Clone, Copy)]
struct PendingChromeAction {
    profile: ProfileId,
    tab: TabId,
    generation: PresentationGeneration,
    action: ChromeAction,
    document: Option<EngineCommittedDocumentAuthority>,
    open_library_in_new_tab: bool,
}

#[derive(Clone, Copy)]
struct HistoryClearPrompt {
    id: u64,
    request: PendingChromeAction,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ScrollContext {
    profile: ProfileId,
    generation: PresentationGeneration,
    layout: ChromeLayout,
    document: EngineCommittedDocumentAuthority,
}

impl ScrollContext {
    fn matches(self, frame: &ChromeFrame) -> bool {
        self.profile == frame.profile
            && self.generation == frame.generation
            && self.layout == frame.layout
            && self.document.tab() == frame.tab
            && !frame.loading
            && !frame.editing
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct LinkClick {
    context: ScrollContext,
    x: u32,
    y: u32,
}

#[derive(Clone, Copy)]
struct PendingScroll {
    context: ScrollContext,
    delta_y: f32,
}

#[derive(Clone, Copy)]
enum LibrarySmokeStage {
    Bookmarks,
    BookmarkFilterMissing,
    BookmarkFilterCleared,
    BookmarksFiltered,
    BookmarkNameEdit(LibraryNameTarget),
    BookmarkNameSave(LibraryNameTarget),
    BookmarkNamed(LibraryNameTarget),
    BookmarkTitleFiltered,
    BookmarkNewTab {
        source: TabId,
        previous: EngineCommittedDocumentAuthority,
    },
    History,
    HistoryNavigation(EngineCommittedDocumentAuthority),
    RemoveHistory,
    RemoveBookmark,
    Home,
    HistoryClearRequest(bool),
    HistoryClearConfirmation {
        cancel: bool,
        revision: u64,
    },
    HistoryCleared,
}

struct NativeShell {
    browser: BrowserApp,
    browser_window: BrowserWindowId,
    profile_runtime: ProfileRuntime,
    profile_worker: Option<ProfileWorker>,
    settings_scheduler: ProfileSettingsSaveScheduler,
    history_scheduler: ProfileHistorySaveScheduler,
    bookmarks_scheduler: ProfileBookmarksSaveScheduler,
    session_restore_scheduler: ProfileSessionRestoreSaveScheduler,
    session_restore_sync: Option<ProfileSessionRestoreSync>,
    profile_clock: NativeProfileClock,
    initial_profile_selection: Option<ProfileSelectionIntent>,
    profiles_root: PathBuf,
    pending_profile_catalog_discovery: Option<PendingProfileCatalogDiscovery>,
    profile_catalog: Vec<ProfileCatalogEntry>,
    profile_catalog_revision: u64,
    profile_unavailable: bool,
    pending_profile_mutation: Option<PendingProfileMutation>,
    library_name_editor: Option<LibraryNameEditor>,
    profile_cycle_smoke_created: Option<ProfileStorageId>,
    profile_cycle_smoke_active_renamed: bool,
    profile_cycle_smoke_renamed: bool,
    profile_cycle_smoke_start: Option<ProfileStorageId>,
    profile_cycle_smoke_target: Option<ProfileStorageId>,
    color_scheme_smoke_start: Option<ColorSchemePreference>,
    applied_color_scheme_preference: Option<ColorSchemePreference>,
    pending_profile_selection_submission: Option<ProfileSelectionIntent>,
    pending_profile_replacement: Option<PreparedProfile>,
    pending_profile_session_reset: PendingRequest,
    tab: TabId,
    presentation: TabPresentationHandoff,
    pending_target_permit: Option<TargetFramePermit>,
    surface_recovery_permit: Option<PresentationFramePermit>,
    pending_tab_create: Option<PendingNativeTabCreate>,
    pending_view_close: Option<TabId>,
    pending_navigation_targets: BTreeMap<TabId, WorkerNavigationTarget>,
    materialized_tabs: BTreeSet<TabId>,
    recently_closed_tabs: RecentlyClosedTabs,
    rapid_smoke_tabs: Vec<TabId>,
    restore_focus_after_activation: bool,
    modifiers: ModifiersState,
    address_cursor: Option<AddressCursor>,
    library: Option<LibrarySelection>,
    library_filter: LibraryFilter,
    history_clear_prompt: Option<HistoryClearPrompt>,
    history_clear_sequence: u64,
    cursor_position: Option<(f64, f64)>,
    pending_chrome_action: Option<PendingChromeAction>,
    close_window_prompt: Option<(ProfileId, WindowClosePrompt)>,
    close_window_prompt_sequence: u64,
    pending_chrome_frame: Option<ChromeFrame>,
    presented_chrome: Option<ChromeFrame>,
    presented_document: Option<EngineCommittedDocumentAuthority>,
    pending_scroll: Option<PendingScroll>,
    link_press: Option<LinkClick>,
    pending_link: Option<LinkClick>,
    link_cancelled: bool,
    link_smoke_source: Option<EngineCommittedDocumentAuthority>,
    link_smoke_stylesheet_ready: bool,
    link_smoke_image_ready: bool,
    link_smoke_target_rendered: Option<EngineCommittedDocumentAuthority>,
    scroll_smoke_pending: bool,
    library_smoke_stage: Option<LibrarySmokeStage>,
    initial_navigation: Option<NavigationId>,
    restored_reload_pending: bool,
    session_restore_smoke_targets: Option<(TabId, TabId, TabId)>,
    session_restore_shortcut_smoke_requested: bool,
    session_restore_reopened_tab: Option<TabId>,
    session_restore_close_smoke_cancelled: bool,
    pending_navigation_cancel: Option<WorkerNavigationTarget>,
    pending_navigation_dispatch: Option<WorkerNavigationTarget>,
    startup_location: Option<String>,
    http_smoke_location: Option<String>,
    startup_navigation: Option<NavigationId>,
    http_smoke_committed: bool,
    http_smoke_frame: Option<AsyncTarget>,
    public_smoke_presented: bool,
    address_smoke_recovered: bool,
    proxy: EventLoopProxy<WorkerEvent>,
    window: Option<Arc<Window>>,
    gpu: Option<Arc<WindowsGpuDevice>>,
    worker: Option<WorkerHandle>,
    requests: AsyncRequestSequence,
    pending_init: PendingRequest,
    pending_frame: PendingRequest,
    pending_surface: PendingRequest,
    worker_ready: bool,
    needs_redraw: bool,
    run_mode: RunMode,
    shutdown_requested: bool,
    rejected_profile_lock: Option<ProfileLock>,
    replaced_profile_lock: Option<ProfileLock>,
    pending_profile_lock_release: Option<PendingProfileLockRelease>,
    profile_lock_release_completed: bool,
    fatal_error: Option<String>,
}

impl NativeShell {
    fn new(
        startup: NativeShellStartup,
        proxy: EventLoopProxy<WorkerEvent>,
        run_mode: RunMode,
    ) -> Self {
        let NativeShellStartup {
            browser,
            browser_window,
            tab,
            initial_navigation,
            profile_runtime,
            profile_worker,
            initial_profile_selection,
            profiles_root,
            startup_location,
            http_smoke_location,
        } = startup;
        Self {
            browser,
            browser_window,
            profile_runtime,
            profile_worker: Some(profile_worker),
            settings_scheduler: ProfileSettingsSaveScheduler::new(native_settings_save_policy()),
            history_scheduler: ProfileHistorySaveScheduler::new(native_history_save_policy()),
            bookmarks_scheduler: ProfileBookmarksSaveScheduler::new(native_bookmarks_save_policy()),
            session_restore_scheduler: ProfileSessionRestoreSaveScheduler::new(
                native_session_restore_save_policy(),
            ),
            session_restore_sync: None,
            profile_clock: NativeProfileClock::new(),
            initial_profile_selection: Some(initial_profile_selection),
            profiles_root,
            pending_profile_catalog_discovery: None,
            profile_catalog: Vec::new(),
            profile_catalog_revision: 0,
            profile_unavailable: false,
            pending_profile_mutation: None,
            library_name_editor: None,
            profile_cycle_smoke_created: None,
            profile_cycle_smoke_active_renamed: false,
            profile_cycle_smoke_renamed: false,
            profile_cycle_smoke_start: None,
            profile_cycle_smoke_target: None,
            color_scheme_smoke_start: None,
            applied_color_scheme_preference: None,
            pending_profile_selection_submission: None,
            pending_profile_replacement: None,
            pending_profile_session_reset: PendingRequest::default(),
            tab,
            presentation: TabPresentationHandoff::new(tab),
            pending_target_permit: None,
            surface_recovery_permit: None,
            pending_tab_create: None,
            pending_view_close: None,
            pending_navigation_targets: BTreeMap::new(),
            materialized_tabs: BTreeSet::new(),
            recently_closed_tabs: RecentlyClosedTabs::default(),
            rapid_smoke_tabs: Vec::new(),
            restore_focus_after_activation: false,
            modifiers: ModifiersState::empty(),
            address_cursor: None,
            library: None,
            library_filter: LibraryFilter::default(),
            history_clear_prompt: None,
            history_clear_sequence: 0,
            cursor_position: None,
            pending_chrome_action: None,
            close_window_prompt: None,
            close_window_prompt_sequence: 0,
            pending_chrome_frame: None,
            presented_chrome: None,
            presented_document: None,
            pending_scroll: None,
            link_press: None,
            pending_link: None,
            link_cancelled: false,
            link_smoke_source: None,
            link_smoke_stylesheet_ready: false,
            link_smoke_image_ready: false,
            link_smoke_target_rendered: None,
            scroll_smoke_pending: false,
            library_smoke_stage: None,
            initial_navigation: Some(initial_navigation),
            restored_reload_pending: false,
            session_restore_smoke_targets: None,
            session_restore_shortcut_smoke_requested: false,
            session_restore_reopened_tab: None,
            session_restore_close_smoke_cancelled: false,
            pending_navigation_cancel: None,
            pending_navigation_dispatch: None,
            startup_location,
            http_smoke_location,
            startup_navigation: None,
            http_smoke_committed: false,
            http_smoke_frame: None,
            public_smoke_presented: false,
            address_smoke_recovered: false,
            proxy,
            window: None,
            gpu: None,
            worker: None,
            requests: AsyncRequestSequence::new(),
            pending_init: PendingRequest::default(),
            pending_frame: PendingRequest::default(),
            pending_surface: PendingRequest::default(),
            worker_ready: false,
            needs_redraw: false,
            run_mode,
            shutdown_requested: false,
            rejected_profile_lock: None,
            replaced_profile_lock: None,
            pending_profile_lock_release: None,
            profile_lock_release_completed: false,
            fatal_error: None,
        }
    }

    fn record_navigation_commit(
        &mut self,
        profile: ProfileId,
        commit: BrowserNavigationCommit,
    ) -> Result<(), String> {
        let visited_unix_millis = current_unix_millis()?;
        record_profile_navigation_at(
            &mut self.profile_runtime,
            profile,
            visited_unix_millis,
            commit,
        )?;
        self.drive_history_save(ProfileHistorySaveUrgency::Normal)
    }

    fn active_profile_id(&self) -> Result<ProfileId, String> {
        self.profile_runtime
            .active_profile()
            .map(|profile| profile.id())
            .ok_or_else(|| "native browser work requires an active profile".to_string())
    }

    fn install_active_profile_session_restore(&mut self) -> Result<(), String> {
        let profile = self.active_profile_id()?;
        let startup = ProfileSessionRestoreSync::restore_browser(&self.profile_runtime, profile)
            .map_err(|error| format!("failed to restore active browser session: {error}"))?;
        let restored = startup.restored();
        let (mut browser, mut sync) = startup.into_parts();
        let first_sync = sync
            .synchronize(&mut self.profile_runtime, &browser)
            .map_err(|error| format!("failed to validate restored browser session: {error}"))?;
        if first_sync.changed() {
            return Err(
                "restored browser session changed persisted state during first synchronization"
                    .into(),
            );
        }

        let native_target = browser
            .windows()
            .find_map(|window| window.active_tab_id().map(|tab| (window.id(), tab)));
        let (browser_window, tab) = match native_target {
            Some(target) => target,
            None if restored => {
                let window = browser
                    .create_window()
                    .map_err(|error| format!("failed to append native restore window: {error}"))?;
                let tab = browser
                    .create_tab(window)
                    .map_err(|error| format!("failed to append native restore tab: {error}"))?;
                (window, tab)
            }
            None => {
                return Err("empty session bootstrap did not provide an active native tab".into());
            }
        };

        let has_committed_location = browser
            .window(browser_window)
            .and_then(|window| window.tab(tab))
            .and_then(|tab| tab.navigation().current_entry())
            .is_some();
        let initial_navigation = if has_committed_location {
            None
        } else {
            Some(
                browser
                    .begin_navigation(browser_window, tab, START_LOCATION)
                    .map_err(|error| {
                        format!("failed to begin native bootstrap navigation: {error}")
                    })?
                    .intent()
                    .id(),
            )
        };

        self.address_cursor = None;
        self.pending_chrome_action = None;
        self.pending_chrome_frame = None;
        self.presented_chrome = None;
        self.presented_document = None;
        self.pending_scroll = None;
        self.library_filter.reset();
        self.library = None;
        self.history_clear_prompt = None;
        self.library_name_editor = None;
        self.profile_catalog.clear();
        self.profile_unavailable = false;
        self.browser = browser;
        self.browser_window = browser_window;
        self.tab = tab;
        self.presentation = TabPresentationHandoff::new(tab);
        self.session_restore_sync = Some(sync);
        self.recently_closed_tabs.clear();
        self.materialized_tabs.clear();
        self.materialized_tabs.insert(tab);
        self.initial_navigation = initial_navigation;
        self.restored_reload_pending = has_committed_location;
        Ok(())
    }

    fn synchronize_session_restore(&mut self) -> Result<bool, String> {
        if self.shutdown_requested {
            return Ok(false);
        }
        let profile = self.active_profile_id()?;
        let outcome = {
            let sync = self.session_restore_sync.as_mut().ok_or_else(|| {
                "native session restore synchronization is not installed".to_string()
            })?;
            if sync.profile() != profile {
                return Err(format!(
                    "native session restore synchronization belongs to profile {} instead of active profile {}",
                    sync.profile().get(),
                    profile.get()
                ));
            }
            sync.synchronize(&mut self.profile_runtime, &self.browser)
                .map_err(|error| format!("failed to synchronize native session restore: {error}"))?
        };
        if outcome.changed() {
            self.drive_session_restore_save(ProfileSessionRestoreSaveUrgency::Normal)?;
        }
        Ok(outcome.changed())
    }

    fn start_restored_reload_if_ready(&mut self) -> Result<bool, String> {
        if !self.restored_reload_pending
            || !self.worker_ready
            || self.profile_transition_in_progress()
        {
            return Ok(false);
        }
        if !self.materialized_tabs.contains(&self.tab) {
            return Err(format!(
                "restored native tab {} has no materialized Rarog View",
                self.tab.get()
            ));
        }
        let active = self
            .browser
            .window(self.browser_window)
            .and_then(|window| window.active_tab_id());
        if active != Some(self.tab) {
            return Err(
                "restored native presentation target is not the committed active tab".into(),
            );
        }
        let start = self
            .browser
            .begin_reload(self.browser_window, self.tab)
            .map_err(|error| format!("failed to begin restored page reload: {error}"))?
            .ok_or_else(|| "restored active tab has no committed page to reload".to_string())?;
        self.dispatch_navigation_start(self.tab, start)?;
        self.restored_reload_pending = false;
        Ok(true)
    }

    fn profile_transition_in_progress(&self) -> bool {
        self.pending_profile_catalog_discovery.is_some()
            || self.pending_profile_mutation.is_some()
            || self.profile_runtime.pending_selection().is_some()
            || self.pending_profile_selection_submission.is_some()
            || self.pending_profile_replacement.is_some()
            || self.pending_profile_session_reset.is_pending()
            || self.replaced_profile_lock.is_some()
            || self.pending_profile_lock_release.is_some_and(|pending| {
                pending.purpose == ProfileLockReleasePurpose::ReplacedProfile
            })
    }

    fn profile_cycle_smoke_trace(&self, stage: &str) {
        if self.run_mode == RunMode::ExitAfterProfileCycle {
            eprintln!("zorya profile-cycle smoke: {stage}");
        }
    }

    fn update_window_title(&self) {
        let title = self
            .profile_runtime
            .active_profile()
            .map(|profile| format!("Zorya — {}", profile.metadata().display_name()))
            .unwrap_or_else(|| "Zorya".to_string());
        if let Some(window) = &self.window {
            window.set_title(&title);
        }
    }

    fn active_color_scheme_preference(&self) -> Result<ColorSchemePreference, String> {
        self.profile_runtime
            .active_profile()
            .map(|profile| profile.settings().color_scheme())
            .ok_or_else(|| "native color-scheme work requires an active profile".to_string())
    }

    fn active_color_scheme_matches_window(&self) -> Result<bool, String> {
        let preference = self.active_color_scheme_preference()?;
        if self.window.is_none() {
            return Err("native window is unavailable for color-scheme validation".to_string());
        }
        Ok(self.applied_color_scheme_preference == Some(preference))
    }

    fn apply_active_color_scheme_preference(&mut self) -> Result<(), String> {
        let preference = self.active_color_scheme_preference()?;
        let window = self
            .window
            .as_ref()
            .ok_or_else(|| "native window is unavailable for color-scheme update".to_string())?;
        window.set_theme(native_window_theme(preference));
        self.applied_color_scheme_preference = Some(preference);
        Ok(())
    }

    fn cycle_active_color_scheme_preference(&mut self) -> Result<ColorSchemePreference, String> {
        let profile = self.active_profile_id()?;
        let current = self.active_color_scheme_preference()?;
        let next = current.cycle_next();
        self.profile_runtime
            .active_settings_mut(profile)
            .map_err(|error| format!("failed to mutate active profile settings: {error}"))?
            .set_color_scheme(next)
            .map_err(|error| format!("failed to update active profile color scheme: {error}"))?;
        self.apply_active_color_scheme_preference()?;
        self.drive_settings_save(ProfileSettingsSaveUrgency::Normal)?;
        Ok(next)
    }

    fn color_scheme_smoke_trace(&self, stage: &str) {
        if self.run_mode == RunMode::ExitAfterColorSchemeCycle {
            eprintln!("zorya color-scheme smoke: {stage}");
        }
    }

    fn toggle_active_committed_bookmark(
        &mut self,
    ) -> Result<Option<ProfileBookmarkToggleOutcome>, String> {
        let target = self
            .browser
            .window(self.browser_window)
            .and_then(|window| window.active_committed_bookmark_target());
        let Some((location, title)) = target else {
            return Ok(None);
        };
        let profile = self.active_profile_id()?;
        let outcome = self
            .profile_runtime
            .toggle_bookmark(profile, title.to_owned(), location.to_owned())
            .map_err(|error| format!("failed to toggle active committed bookmark: {error}"))?;
        self.drive_bookmarks_save(ProfileBookmarksSaveUrgency::Normal)?;
        Ok(Some(outcome))
    }

    fn run_bookmark_toggle_smoke(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let expects_existing = match self.run_mode {
            RunMode::ExitAfterBookmarkToggleAdd => false,
            RunMode::ExitAfterBookmarkToggleRemove => true,
            _ => return Err("bookmark toggle smoke started outside its run mode".into()),
        };
        let location = self
            .browser
            .window(self.browser_window)
            .and_then(|window| window.active_committed_location())
            .ok_or_else(|| "bookmark toggle smoke requires a committed active page".to_string())?
            .to_owned();
        if location != START_LOCATION {
            return Err(format!(
                "bookmark toggle smoke expected committed {START_LOCATION}, found {location}"
            ));
        }

        let profile = self.active_profile_id()?;
        let before_count = self
            .profile_runtime
            .active_bookmarks(profile)
            .map_err(|error| format!("failed to inspect bookmark toggle smoke state: {error}"))?
            .bookmarks()
            .iter()
            .filter(|bookmark| bookmark.location() == location.as_str())
            .count();
        let expected_before = usize::from(expects_existing);
        if before_count != expected_before {
            return Err(format!(
                "bookmark toggle smoke expected {expected_before} persisted matches before toggle, found {before_count}"
            ));
        }
        let before_revision = self
            .profile_runtime
            .bookmarks_mutation_revision(profile)
            .map_err(|error| format!("failed to inspect bookmark toggle revision: {error}"))?;

        if !self.presented_chrome.as_ref().is_some_and(|frame| {
            frame.buttons.iter().any(|button| {
                !button.enabled && button.action == ChromeAction::ToggleBookmark(false)
            })
        }) {
            return Err("local start page must not expose an enabled Save button".into());
        }

        let outcome = self
            .toggle_active_committed_bookmark()?
            .ok_or_else(|| "bookmark toggle smoke lost its committed target".to_string())?;
        match (expects_existing, outcome) {
            (false, ProfileBookmarkToggleOutcome::Added { bookmark }) => {
                let created = self
                    .profile_runtime
                    .active_bookmarks(profile)
                    .map_err(|error| format!("failed to inspect added bookmark: {error}"))?
                    .bookmark(bookmark)
                    .ok_or_else(|| "bookmark toggle smoke lost newly added bookmark".to_string())?;
                if !created.title().is_empty() || created.location() != location {
                    return Err(
                        "bookmark toggle smoke synthesized title or changed committed target"
                            .into(),
                    );
                }
            }
            (true, ProfileBookmarkToggleOutcome::Removed { count: 1 }) => {}
            (_, outcome) => {
                return Err(format!(
                    "bookmark toggle smoke returned unexpected outcome: {outcome:?}"
                ));
            }
        }

        let expected_revision = before_revision
            .checked_add(1)
            .ok_or_else(|| "bookmark toggle smoke revision overflowed".to_string())?;
        let actual_revision = self
            .profile_runtime
            .bookmarks_mutation_revision(profile)
            .map_err(|error| format!("failed to inspect bookmark toggle revision: {error}"))?;
        if actual_revision != expected_revision {
            return Err(format!(
                "bookmark toggle smoke advanced revision to {actual_revision}; expected {expected_revision}"
            ));
        }
        let after_count = self
            .profile_runtime
            .active_bookmarks(profile)
            .map_err(|error| format!("failed to inspect bookmark toggle result: {error}"))?
            .bookmarks()
            .iter()
            .filter(|bookmark| bookmark.location() == location.as_str())
            .count();
        let expected_after = usize::from(!expects_existing);
        if after_count != expected_after {
            return Err(format!(
                "bookmark toggle smoke expected {expected_after} matches after toggle, found {after_count}"
            ));
        }

        self.shutdown(event_loop);
        Ok(())
    }

    fn run_bookmarks_persistence_smoke(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), String> {
        if self.run_mode != RunMode::ExitAfterBookmarksPersistence {
            return Err("bookmarks persistence smoke started outside its run mode".into());
        }
        let profile = self.active_profile_id()?;
        let marker_count = self
            .profile_runtime
            .active_bookmarks(profile)
            .map_err(|error| format!("failed to inspect active bookmarks: {error}"))?
            .bookmarks()
            .iter()
            .filter(|bookmark| {
                bookmark.title() == BOOKMARKS_PERSISTENCE_SMOKE_TITLE
                    && bookmark.location() == BOOKMARKS_PERSISTENCE_SMOKE_LOCATION
            })
            .count();
        if marker_count > 1 {
            return Err("bookmarks persistence smoke found duplicate persisted markers".into());
        }
        if marker_count == 0 {
            self.profile_runtime
                .add_bookmark(
                    profile,
                    BOOKMARKS_PERSISTENCE_SMOKE_TITLE,
                    BOOKMARKS_PERSISTENCE_SMOKE_LOCATION,
                )
                .map_err(|error| format!("failed to create bookmark smoke marker: {error}"))?;
        }
        self.shutdown(event_loop);
        Ok(())
    }

    fn run_session_restore_persistence_smoke(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), String> {
        if self.run_mode != RunMode::ExitAfterSessionRestorePersistence {
            return Err("session-restore persistence smoke started outside its run mode".into());
        }
        if let Some((original, first, fallback)) = self.session_restore_smoke_targets {
            let window = self
                .browser
                .window(self.browser_window)
                .ok_or_else(|| "session smoke lost native window".to_string())?;
            if self.pending_view_close.is_some()
                || window
                    .active_tab()
                    .is_some_and(|tab| tab.navigation().is_loading())
            {
                return Ok(());
            }
            if self
                .presented_chrome
                .as_ref()
                .is_some_and(|frame| frame.loading)
            {
                self.redraw_chrome();
                return Ok(());
            }
            let active = window.active_tab_id();
            let fixture =
                if self.tab == first || self.session_restore_reopened_tab == Some(self.tab) {
                    self.http_smoke_location.as_deref()
                } else {
                    None
                };
            let expected = fixture.unwrap_or(START_LOCATION);
            let history_len = if self.tab == first && fixture.is_some() {
                2
            } else {
                1
            };
            let restored_location_matches = window.active_tab().is_some_and(|tab| {
                tab.navigation().display_location() == Some(expected)
                    && tab.navigation().last_failure().is_none()
                    && tab.navigation().history().len() == history_len
            });
            let chrome_matches = self.presented_chrome.as_ref().is_some_and(|frame| {
                frame.tab == self.tab && frame.address == expected && !frame.failed
            });
            if active != Some(self.tab)
                || self.presentation.content() != WebContentPresentation::Tab(self.tab)
                || !restored_location_matches
                || !chrome_matches
                || (fixture.is_some() && self.presented_document.is_none())
            {
                return Err("restored-tab smoke lost the exact presentation".into());
            }
            if self.session_restore_shortcut_smoke_requested {
                if let Some(reopened) = self.session_restore_reopened_tab {
                    if self.tab != reopened
                        || reopened == first
                        || window.tabs().iter().map(|tab| tab.id()).collect::<Vec<_>>()
                            != [fallback, original, reopened]
                        || self.materialized_tabs.contains(&first)
                        || !self.materialized_tabs.contains(&reopened)
                        || self.recently_closed_tabs.latest().is_some()
                        || self.session_restore_sync.as_ref().is_none_or(|sync| {
                            sync.session_tab(self.browser_window, first).is_some()
                                || sync.session_tab(self.browser_window, reopened).is_none()
                        })
                    {
                        return Err(
                            "reopen smoke did not restore the exact location with a new identity"
                                .into(),
                        );
                    }
                    return self.run_window_close_confirmation_smoke(event_loop);
                }
                if self.tab != fallback
                    || window.tab(first).is_some()
                    || self.materialized_tabs.contains(&first)
                    || !self.materialized_tabs.contains(&fallback)
                {
                    return Err("numbered tab shortcut did not present the exact target".into());
                }
                if self.recently_closed_tabs.latest() != self.http_smoke_location.as_deref()
                    || self.recently_closed_tabs.latest().is_none()
                {
                    return Err("reopen smoke lost the closed fixture location".into());
                }
                self.click_library_smoke_button(event_loop, ChromeAction::ReopenClosedTab)?;
                self.session_restore_reopened_tab = self
                    .pending_tab_create
                    .as_ref()
                    .map(|pending| pending.target.tab());
                if self.session_restore_reopened_tab.is_none() {
                    return Err("reopen smoke did not dispatch View creation".into());
                }
                return Ok(());
            }
            if self.tab == first {
                if !self.materialized_tabs.contains(&first)
                    || self.materialized_tabs.contains(&fallback)
                {
                    return Err("restored-tab smoke materialized unexpected Views".into());
                }
                if self.http_smoke_location.is_none() {
                    let location = spawn_http_smoke_server(2, false, false)
                        .map_err(|error| error.to_string())?;
                    let start = self
                        .browser
                        .begin_navigation(self.browser_window, first, &location)
                        .map_err(|error| error.to_string())?;
                    self.http_smoke_location = Some(location);
                    self.dispatch_navigation_start(first, start)?;
                    return Ok(());
                }
                return self.click_library_smoke_button(event_loop, ChromeAction::CloseTab);
            }
            if self.tab == fallback {
                if window.tab(first).is_some()
                    || self.materialized_tabs.contains(&first)
                    || !self.materialized_tabs.contains(&fallback)
                {
                    return Err("restored close fallback did not retire the exact source".into());
                }
                let order = window.tabs().iter().map(|tab| tab.id()).collect::<Vec<_>>();
                let frame = self
                    .presented_chrome
                    .as_ref()
                    .ok_or_else(|| "tab reorder smoke has no presented chrome".to_string())?;
                let move_enabled = |direction| {
                    frame.buttons.iter().any(|button| {
                        button.enabled && button.action == ChromeAction::MoveTab(direction)
                    })
                };
                if order == [original, fallback] {
                    if !move_enabled(TabCycleDirection::Previous)
                        || move_enabled(TabCycleDirection::Next)
                    {
                        return Err("tab reorder smoke has incorrect trailing controls".into());
                    }
                    return self.click_library_smoke_button(
                        event_loop,
                        ChromeAction::MoveTab(TabCycleDirection::Previous),
                    );
                }
                if order != [fallback, original]
                    || move_enabled(TabCycleDirection::Previous)
                    || !move_enabled(TabCycleDirection::Next)
                {
                    return Err("tab reorder smoke did not present the new order".into());
                }
                let presented_order = frame
                    .buttons
                    .iter()
                    .filter_map(|button| match button.action {
                        ChromeAction::SelectTab(tab) => Some(tab),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                if presented_order != order {
                    return Err("tab reorder smoke presented stale tab identities".into());
                }
                let sync = self
                    .session_restore_sync
                    .as_ref()
                    .ok_or_else(|| "tab reorder smoke lost session synchronization".to_string())?;
                let persisted_window = sync.session_window(self.browser_window);
                let persisted_order = order
                    .iter()
                    .map(|tab| sync.session_tab(self.browser_window, *tab))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| "tab reorder smoke lost persisted tab identities".to_string())?;
                let snapshot = self
                    .profile_runtime
                    .active_session_restore(self.active_profile_id()?)
                    .map_err(|error| error.to_string())?;
                let session_window = persisted_window
                    .and_then(|id| snapshot.window(id))
                    .ok_or_else(|| "tab reorder smoke lost persisted window".to_string())?;
                if session_window
                    .tabs()
                    .iter()
                    .map(|tab| tab.id())
                    .collect::<Vec<_>>()
                    != persisted_order
                    || session_window.active_tab() != persisted_order.first().copied()
                {
                    return Err(
                        "tab reorder smoke did not synchronize the reordered session".into(),
                    );
                }
                return self.click_library_smoke_button(event_loop, ChromeAction::NextTab);
            }
            if self.tab != original
                || window.tab(first).is_some()
                || !self.materialized_tabs.contains(&fallback)
                || window.tabs().iter().map(|tab| tab.id()).collect::<Vec<_>>()
                    != [fallback, original]
            {
                return Err(
                    "restored-tab smoke did not cycle back in the reordered tab strip".into(),
                );
            }
            self.session_restore_shortcut_smoke_requested = true;
            return self.select_numbered_tab(event_loop, "1");
        }
        let profile = self.active_profile_id()?;
        let persisted_markers = self
            .profile_runtime
            .active_session_restore(profile)
            .map_err(|error| format!("failed to inspect active session restore: {error}"))?
            .windows()
            .iter()
            .flat_map(|window| {
                window.tabs().iter().filter_map(move |tab| {
                    (tab.location() == SESSION_RESTORE_PERSISTENCE_SMOKE_LOCATION)
                        .then_some((window.id(), tab.id()))
                })
            })
            .collect::<Vec<_>>();

        match persisted_markers.as_slice() {
            [] => {
                for _ in 0..2 {
                    let tab = self
                        .browser
                        .create_tab(self.browser_window)
                        .map_err(|error| error.to_string())?;
                    let navigation = self
                        .browser
                        .begin_navigation(self.browser_window, tab, START_LOCATION)
                        .map_err(|error| error.to_string())?
                        .intent()
                        .id();
                    self.browser
                        .commit_navigation(self.browser_window, tab, navigation, START_LOCATION)
                        .map_err(|error| error.to_string())?;
                }
                let browser_window = self.browser.create_window().map_err(|error| {
                    format!("failed to create session smoke browser window: {error}")
                })?;
                let browser_tab = self.browser.create_tab(browser_window).map_err(|error| {
                    format!("failed to create session smoke browser tab: {error}")
                })?;
                let navigation = self
                    .browser
                    .begin_navigation(
                        browser_window,
                        browser_tab,
                        SESSION_RESTORE_PERSISTENCE_SMOKE_LOCATION,
                    )
                    .map_err(|error| {
                        format!("failed to begin session smoke browser navigation: {error}")
                    })?
                    .intent()
                    .id();
                self.browser
                    .commit_navigation(
                        browser_window,
                        browser_tab,
                        navigation,
                        SESSION_RESTORE_PERSISTENCE_SMOKE_LOCATION,
                    )
                    .map_err(|error| {
                        format!("failed to commit session smoke browser navigation: {error}")
                    })?;
                if !self.synchronize_session_restore()? {
                    return Err(
                        "session-restore persistence smoke did not publish the BrowserApp marker"
                            .into(),
                    );
                }
                let sync = self.session_restore_sync.as_ref().ok_or_else(|| {
                    "session-restore persistence smoke lost sync bindings".to_string()
                })?;
                if sync.session_window(browser_window).is_none()
                    || sync.session_tab(browser_window, browser_tab).is_none()
                {
                    return Err(
                        "session-restore persistence smoke did not bind the BrowserApp marker"
                            .into(),
                    );
                }
            }
            [(persisted_window, persisted_tab)] => {
                let restored_markers = self
                    .browser
                    .windows()
                    .flat_map(|window| {
                        window.tabs().iter().filter_map(move |tab| {
                            tab.navigation()
                                .current_entry()
                                .is_some_and(|entry| {
                                    entry.location() == SESSION_RESTORE_PERSISTENCE_SMOKE_LOCATION
                                })
                                .then_some((window.id(), tab.id()))
                        })
                    })
                    .collect::<Vec<_>>();
                let [(browser_window, browser_tab)] = restored_markers.as_slice() else {
                    return Err(format!(
                        "session-restore persistence smoke expected one restored BrowserApp marker, found {}",
                        restored_markers.len()
                    ));
                };
                let sync = self.session_restore_sync.as_ref().ok_or_else(|| {
                    "session-restore persistence smoke lost restored bindings".to_string()
                })?;
                if sync.session_window(*browser_window) != Some(*persisted_window)
                    || sync.session_tab(*browser_window, *browser_tab) != Some(*persisted_tab)
                {
                    return Err(
                        "session-restore persistence smoke restored the marker with incorrect persisted bindings"
                            .into(),
                    );
                }
                if self.synchronize_session_restore()? {
                    return Err(
                        "session-restore persistence smoke changed an exactly restored marker"
                            .into(),
                    );
                }
                let restored_tabs = self
                    .browser
                    .window(self.browser_window)
                    .ok_or_else(|| "session smoke lost native window".to_string())?
                    .tabs()
                    .iter()
                    .filter(|tab| !self.materialized_tabs.contains(&tab.id()))
                    .map(|tab| tab.id())
                    .collect::<Vec<_>>();
                let [first, fallback] = restored_tabs.as_slice() else {
                    return Err("session smoke expected two lazy native tabs".into());
                };
                self.session_restore_smoke_targets = Some((self.tab, *first, *fallback));
                return self
                    .click_library_smoke_button(event_loop, ChromeAction::SelectTab(*first));
            }
            _ => {
                return Err(
                    "session-restore persistence smoke found duplicate persisted markers".into(),
                );
            }
        }

        self.shutdown(event_loop);
        Ok(())
    }

    fn run_window_close_confirmation_smoke(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), String> {
        let Some((_, prompt)) = &self.close_window_prompt else {
            self.request_window_close(event_loop)?;
            if self.close_window_prompt.is_none() || self.shutdown_requested {
                return Err("multi-tab close did not request confirmation".into());
            }
            return Ok(());
        };
        let id = prompt.id;
        if !self
            .presented_chrome
            .as_ref()
            .is_some_and(|frame| frame.close_window_prompt == Some(id))
        {
            self.redraw_chrome();
            return Ok(());
        }
        self.request_window_close(event_loop)?;
        if self.shutdown_requested
            || self
                .close_window_prompt
                .as_ref()
                .map(|(_, prompt)| prompt.id)
                != Some(id)
        {
            return Err("repeated window close changed the pending confirmation".into());
        }
        if !self.session_restore_close_smoke_cancelled {
            self.click_library_smoke_button(event_loop, ChromeAction::CancelWindowClose(id))?;
            if self.shutdown_requested || self.close_window_prompt.is_some() {
                return Err("cancel did not preserve the multi-tab window".into());
            }
            self.session_restore_close_smoke_cancelled = true;
            self.queue_chrome_action(event_loop, ChromeAction::ConfirmWindowClose(id))?;
            if self.shutdown_requested {
                return Err("stale close confirmation shut down the window".into());
            }
            return Ok(());
        }
        self.click_library_smoke_button(event_loop, ChromeAction::ConfirmWindowClose(id))?;
        if !self.shutdown_requested {
            return Err("confirmed multi-tab close did not start graceful shutdown".into());
        }
        Ok(())
    }

    fn start_profile_management_smoke(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), String> {
        let active = self
            .profile_runtime
            .active_profile()
            .ok_or_else(|| "profile-management smoke requires an active profile".to_string())?
            .storage_id();
        self.profile_cycle_smoke_start = Some(active);
        self.click_library_smoke_button(
            event_loop,
            ChromeAction::ToggleLibrary(LibraryKind::Profiles),
        )
    }

    fn drive_profile_management_smoke(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), String> {
        if self.profile_transition_in_progress() {
            return Ok(());
        }
        if self.profile_cycle_smoke_target.is_some() {
            return Err("profile picker did not switch to the selected identity".into());
        }
        if let Some(editor) = self.library_name_editor.as_mut() {
            if editor.text().is_empty() {
                let name = match editor.target {
                    LibraryNameTarget::Create { .. } => "Native profile switch smoke",
                    LibraryNameTarget::Rename { storage_id, .. }
                        if Some(storage_id) == self.profile_cycle_smoke_start =>
                    {
                        "Renamed active profile smoke"
                    }
                    LibraryNameTarget::Rename { .. } => "Renamed profile smoke",
                    LibraryNameTarget::Bookmark { .. } => {
                        return Err("profile-management smoke received a bookmark editor".into());
                    }
                };
                if !editor.insert(name) {
                    return Err("profile-management smoke could not enter a name".into());
                }
                self.redraw_chrome();
                return Ok(());
            }
            let target = editor.target;
            return self
                .click_library_smoke_button(event_loop, ChromeAction::SubmitLibraryName(target));
        }
        let created = self.profile_cycle_smoke_created;
        let renamed = self.profile_cycle_smoke_renamed;
        let active_renamed = self.profile_cycle_smoke_active_renamed;
        let action = self.presented_chrome.as_ref().and_then(|frame| {
            frame.buttons.iter().find_map(|button| {
                if !button.enabled {
                    return None;
                }
                let matches_stage = match button.action {
                    ChromeAction::EditLibraryName(LibraryNameTarget::Create { .. }) => {
                        active_renamed && created.is_none()
                    }
                    ChromeAction::EditLibraryName(LibraryNameTarget::Rename {
                        storage_id, ..
                    }) => {
                        if active_renamed {
                            created == Some(storage_id) && !renamed
                        } else {
                            self.profile_cycle_smoke_start == Some(storage_id)
                        }
                    }
                    ChromeAction::SelectProfile { storage_id, .. } => {
                        created == Some(storage_id) && renamed
                    }
                    _ => false,
                };
                matches_stage.then_some(button.action)
            })
        });
        let Some(action) = action else {
            if (!active_renamed || created.is_some()) && self.library_chrome()?.can_next {
                let selection = self
                    .library
                    .ok_or_else(|| "profile-management smoke lost the catalog page".to_string())?;
                return self.click_library_smoke_button(
                    event_loop,
                    ChromeAction::LibraryPage {
                        selection,
                        forward: true,
                    },
                );
            }
            return Err("profile-management smoke did not present the expected control".into());
        };
        if let ChromeAction::SelectProfile { storage_id, .. } = action {
            self.profile_cycle_smoke_target = Some(storage_id);
        }
        self.click_library_smoke_button(event_loop, action)
    }

    fn drive_profile_mutation(&mut self) -> Result<(), String> {
        let Some(pending) = self.pending_profile_mutation.as_ref() else {
            return Ok(());
        };
        if pending.submitted {
            return Ok(());
        }
        let worker = self
            .profile_worker
            .as_ref()
            .ok_or_else(|| "profile worker is unavailable for catalog mutation".to_string())?;
        let submission = match &pending.intent {
            ProfileMutationIntent::Create(intent) => {
                worker.create_profile(intent.clone()).map_err(|error| {
                    let full = error.is_full();
                    let message = error.to_string();
                    (
                        full,
                        ProfileMutationIntent::Create(error.into_work()),
                        message,
                    )
                })
            }
            ProfileMutationIntent::Rename(intent) => {
                worker.rename_profile(intent.clone()).map_err(|error| {
                    let full = error.is_full();
                    let message = error.to_string();
                    (
                        full,
                        ProfileMutationIntent::Rename(error.into_work()),
                        message,
                    )
                })
            }
        };
        match submission {
            Ok(()) => {
                self.pending_profile_mutation
                    .as_mut()
                    .expect("catalog mutation remains pending")
                    .submitted = true;
                Ok(())
            }
            Err((full, returned, message)) => {
                if pending.intent != returned {
                    return Err("profile mutation submission changed its intent".into());
                }
                if full {
                    return Ok(());
                }
                self.pending_profile_mutation = None;
                Err(format!(
                    "failed to submit profile catalog mutation: {message}"
                ))
            }
        }
    }

    fn finish_profile_mutation(
        &mut self,
        event_loop: &ActiveEventLoop,
        intent: ProfileMutationIntent,
        result: Result<ProfileStorageId, (String, bool)>,
    ) {
        let Some(pending) = self.pending_profile_mutation.take() else {
            self.fail(
                event_loop,
                "profile mutation completion has no pending request",
            );
            return;
        };
        if !pending.submitted || pending.intent != intent {
            self.fail(
                event_loop,
                "profile mutation completion does not match the exact pending request",
            );
            return;
        }
        match result {
            Ok(storage_id) => {
                if self.run_mode == RunMode::ExitAfterProfileCycle {
                    match intent {
                        ProfileMutationIntent::Create(_) => {
                            self.profile_cycle_smoke_created = Some(storage_id);
                        }
                        ProfileMutationIntent::Rename(rename) if rename.owned_lock().is_some() => {
                            if self.profile_cycle_smoke_start != Some(storage_id)
                                || self.profile_cycle_smoke_active_renamed
                                || !self
                                    .profile_runtime
                                    .active_profile()
                                    .is_some_and(|profile| {
                                        profile.storage_id() == storage_id
                                            && profile.metadata().display_name().as_str()
                                                == "Renamed active profile smoke"
                                    })
                                || self.presentation.content()
                                    != WebContentPresentation::Tab(self.tab)
                            {
                                self.fail(event_loop, "active profile rename changed its context");
                                return;
                            }
                            self.profile_cycle_smoke_active_renamed = true;
                        }
                        ProfileMutationIntent::Rename(_) => {
                            if self.profile_cycle_smoke_created != Some(storage_id) {
                                self.fail(
                                    event_loop,
                                    "profile-management smoke renamed the wrong identity",
                                );
                                return;
                            }
                            self.profile_cycle_smoke_renamed = true;
                        }
                    }
                }
            }
            Err((message, fatal)) => {
                if fatal
                    || self.shutdown_requested
                    || self.run_mode == RunMode::ExitAfterProfileCycle
                {
                    self.fail(event_loop, message);
                    return;
                }
                self.profile_unavailable = true;
                self.profile_catalog.clear();
                self.library = Some(LibrarySelection::new(LibraryKind::Profiles));
                self.redraw_chrome();
                return;
            }
        }
        if self.shutdown_requested {
            match self.profile_flush_complete() {
                Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                Err(error) => self.fail(event_loop, error),
            }
        } else if let Err(error) = self.begin_profile_catalog_discovery(true) {
            self.fail(event_loop, error);
        }
    }

    fn begin_profile_cycle(&mut self) -> Result<(), String> {
        self.begin_profile_catalog_discovery(false)
    }

    fn begin_profile_catalog_discovery(&mut self, picker: bool) -> Result<(), String> {
        if self.shutdown_requested || self.profile_transition_in_progress() {
            return Ok(());
        }
        self.active_profile_id()?;
        self.profile_cycle_smoke_trace("begin catalog discovery");
        let intent = ProfileCatalogDiscoverIntent::new(self.profiles_root.clone());
        self.profile_unavailable = false;
        self.profile_catalog.clear();
        self.library_filter.reset();
        self.library = None;
        self.history_clear_prompt = None;
        self.library_name_editor = None;
        self.pending_scroll = None;
        self.pending_profile_catalog_discovery = Some(PendingProfileCatalogDiscovery {
            intent,
            submitted: false,
            picker,
        });
        self.drive_profile_catalog_discovery()
    }

    fn drive_profile_catalog_discovery(&mut self) -> Result<(), String> {
        let Some(pending) = self.pending_profile_catalog_discovery.as_ref() else {
            return Ok(());
        };
        if pending.submitted {
            return Ok(());
        }
        let intent = pending.intent.clone();
        let worker = self
            .profile_worker
            .as_ref()
            .ok_or_else(|| "profile worker is unavailable for catalog discovery".to_string())?;
        match worker.discover_profiles(intent) {
            Ok(()) => {
                self.profile_cycle_smoke_trace("catalog discovery submitted");
                self.pending_profile_catalog_discovery
                    .as_mut()
                    .expect("catalog discovery remains pending")
                    .submitted = true;
                Ok(())
            }
            Err(error) if error.is_full() => {
                let returned = error.into_work();
                self.pending_profile_catalog_discovery
                    .as_mut()
                    .expect("catalog discovery remains pending")
                    .intent = returned;
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                let returned = error.into_work();
                let expected = self
                    .pending_profile_catalog_discovery
                    .take()
                    .expect("catalog discovery remains pending")
                    .intent;
                debug_assert_eq!(returned, expected);
                Err(format!(
                    "failed to submit profile catalog discovery: {message}"
                ))
            }
        }
    }

    fn complete_profile_cycle(&mut self, entries: Vec<ProfileCatalogEntry>) -> Result<(), String> {
        let active = self
            .profile_runtime
            .active_profile()
            .ok_or_else(|| "profile catalog selection requires an active profile".to_string())?
            .storage_id();
        let Some(root) = next_profile_cycle_root(&entries, active)? else {
            self.redraw_chrome();
            return Ok(());
        };
        let storage_id = entries
            .iter()
            .find(|entry| entry.root() == root.as_path())
            .and_then(ProfileCatalogEntry::storage_id)
            .ok_or_else(|| "profile cycle lost its catalog identity".to_string())?;
        self.begin_catalog_profile_selection(root, storage_id)
    }

    fn begin_catalog_profile_selection(
        &mut self,
        root: PathBuf,
        storage_id: ProfileStorageId,
    ) -> Result<(), String> {
        let start = self
            .profile_runtime
            .begin_selection_for_storage(root, storage_id)
            .map_err(|error| format!("failed to begin profile selection: {error}"))?;
        if start.superseded().is_some() {
            return Err("profile selection unexpectedly superseded an existing selection".into());
        }
        self.profile_cycle_smoke_trace("catalog selected replacement");
        self.pending_profile_selection_submission = Some(start.into_intent());
        self.drive_pending_profile_selection_submission()
    }

    fn drive_pending_profile_selection_submission(&mut self) -> Result<(), String> {
        let Some(intent) = self.pending_profile_selection_submission.take() else {
            return Ok(());
        };
        let selection = intent.id();
        let worker = self
            .profile_worker
            .as_ref()
            .ok_or_else(|| "profile worker is unavailable for profile selection".to_string())?;
        match worker.prepare(intent) {
            Ok(()) => {
                self.profile_cycle_smoke_trace("selection prepare submitted");
                Ok(())
            }
            Err(error) if error.is_full() => {
                let returned = error.into_work();
                debug_assert_eq!(returned.id(), selection);
                self.pending_profile_selection_submission = Some(returned);
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                let returned = error.into_work();
                debug_assert_eq!(returned.id(), selection);
                self.profile_runtime
                    .cancel_selection(selection)
                    .map_err(|cancel| {
                        format!(
                            "failed to submit profile selection {}: {message}; failed to cancel selection: {cancel}",
                            selection.get()
                        )
                    })?;
                Err(format!(
                    "failed to submit profile selection {}: {message}",
                    selection.get()
                ))
            }
        }
    }

    fn reset_native_session_for_profile_switch(&mut self) -> Result<(), String> {
        if self.pending_profile_session_reset.is_pending() {
            return Err("profile session reset is already pending".into());
        }
        let profile = self.active_profile_id()?;
        let sync = self.session_restore_sync.as_ref().ok_or_else(|| {
            "profile session reset requires installed restore bindings".to_string()
        })?;
        if sync.profile() != profile {
            return Err("profile session reset restore bindings belong to another profile".into());
        }
        if !self.materialized_tabs.contains(&self.tab) {
            return Err("profile session reset target is not materialized".into());
        }

        self.presentation = TabPresentationHandoff::new(self.tab);
        self.pending_target_permit = None;
        self.surface_recovery_permit = None;
        self.pending_tab_create = None;
        self.pending_view_close = None;
        self.pending_navigation_targets.clear();
        self.rapid_smoke_tabs.clear();
        self.restore_focus_after_activation = false;
        self.pending_navigation_cancel = None;
        self.pending_navigation_dispatch = None;
        self.pending_frame.invalidate();
        self.pending_surface.invalidate();
        self.pending_chrome_frame = None;
        self.presented_chrome = None;
        self.presented_document = None;
        self.pending_scroll = None;
        self.address_cursor = None;
        self.pending_chrome_action = None;

        let target = self
            .requests
            .allocate(self.browser_window, self.tab)
            .map_err(|error| error.to_string())?;
        self.pending_profile_session_reset
            .begin(target)
            .map_err(|error| error.to_string())?;
        self.worker_ready = false;
        self.needs_redraw = true;

        let result = self
            .worker
            .as_ref()
            .ok_or_else(|| "render worker is unavailable for profile session reset".to_string())?
            .reset_profile_session(target, self.presentation.generation());
        if let Err(error) = result {
            self.pending_profile_session_reset
                .complete_if_current(target);
            return Err(error);
        }
        self.profile_cycle_smoke_trace("session reset submitted");
        Ok(())
    }

    fn profile_replacement_browser_quiescent(&self) -> bool {
        if self.initial_navigation.is_some()
            || self.pending_tab_create.is_some()
            || self.pending_view_close.is_some()
            || self.pending_navigation_cancel.is_some()
            || self.pending_navigation_dispatch.is_some()
            || !self.pending_navigation_targets.is_empty()
            || self.presentation.pending_activation().is_some()
            || self.pending_target_permit.is_some()
            || self.pending_frame.is_pending()
            || self.pending_surface.is_pending()
        {
            return false;
        }

        browser_navigation_quiescent(&self.browser, self.browser_window)
    }

    fn drive_settings_save(&mut self, urgency: ProfileSettingsSaveUrgency) -> Result<(), String> {
        let Some(profile) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.id())
        else {
            return Ok(());
        };
        let now_millis = self.profile_clock.now_millis();
        let Some(intent) = self
            .settings_scheduler
            .poll(&mut self.profile_runtime, profile, now_millis, urgency)
            .map_err(|error| format!("failed to schedule profile-settings save: {error}"))?
        else {
            return Ok(());
        };
        let save = intent.id();
        let worker = self
            .profile_worker
            .as_ref()
            .ok_or_else(|| "profile worker is unavailable for profile-settings save".to_string())?;

        match worker.save_settings(intent) {
            Ok(()) => Ok(()),
            Err(error) => {
                let queue_full = error.is_full();
                let message = error.to_string();
                let intent = error.into_work();
                debug_assert_eq!(intent.id(), save);
                self.profile_runtime
                    .cancel_settings_save(save)
                    .map_err(|cancel| {
                        format!(
                            "failed to submit profile-settings save {}: {message}; failed to cancel pending save: {cancel}",
                            save.get()
                        )
                    })?;
                if queue_full {
                    Ok(())
                } else {
                    Err(format!(
                        "failed to submit profile-settings save {}: {message}",
                        save.get()
                    ))
                }
            }
        }
    }

    fn drive_history_save(&mut self, urgency: ProfileHistorySaveUrgency) -> Result<(), String> {
        let Some(profile) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.id())
        else {
            return Ok(());
        };
        let now_millis = self.profile_clock.now_millis();
        let Some(intent) = self
            .history_scheduler
            .poll(&mut self.profile_runtime, profile, now_millis, urgency)
            .map_err(|error| format!("failed to schedule browsing-history save: {error}"))?
        else {
            return Ok(());
        };
        let save = intent.id();
        let worker = self
            .profile_worker
            .as_ref()
            .ok_or_else(|| "profile worker is unavailable for browsing-history save".to_string())?;

        match worker.save_history(intent) {
            Ok(()) => Ok(()),
            Err(error) => {
                let queue_full = error.is_full();
                let message = error.to_string();
                let intent = error.into_work();
                debug_assert_eq!(intent.id(), save);
                self.profile_runtime
                    .cancel_browsing_history_save(save)
                    .map_err(|cancel| {
                        format!(
                            "failed to submit browsing-history save {}: {message}; failed to cancel pending save: {cancel}",
                            save.get()
                        )
                    })?;
                if queue_full {
                    Ok(())
                } else {
                    Err(format!(
                        "failed to submit browsing-history save {}: {message}",
                        save.get()
                    ))
                }
            }
        }
    }

    fn drive_bookmarks_save(&mut self, urgency: ProfileBookmarksSaveUrgency) -> Result<(), String> {
        let Some(profile) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.id())
        else {
            return Ok(());
        };
        let now_millis = self.profile_clock.now_millis();
        let Some(intent) = self
            .bookmarks_scheduler
            .poll(&mut self.profile_runtime, profile, now_millis, urgency)
            .map_err(|error| format!("failed to schedule bookmarks save: {error}"))?
        else {
            return Ok(());
        };
        let save = intent.id();
        let worker = self
            .profile_worker
            .as_ref()
            .ok_or_else(|| "profile worker is unavailable for bookmarks save".to_string())?;

        match worker.save_bookmarks(intent) {
            Ok(()) => Ok(()),
            Err(error) => {
                let queue_full = error.is_full();
                let message = error.to_string();
                let intent = error.into_work();
                debug_assert_eq!(intent.id(), save);
                self.profile_runtime
                    .cancel_bookmarks_save(save)
                    .map_err(|cancel| {
                        format!(
                            "failed to submit bookmarks save {}: {message}; failed to cancel pending save: {cancel}",
                            save.get()
                        )
                    })?;
                if queue_full {
                    Ok(())
                } else {
                    Err(format!(
                        "failed to submit bookmarks save {}: {message}",
                        save.get()
                    ))
                }
            }
        }
    }

    fn drive_session_restore_save(
        &mut self,
        urgency: ProfileSessionRestoreSaveUrgency,
    ) -> Result<(), String> {
        let Some(profile) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.id())
        else {
            return Ok(());
        };
        let now_millis = self.profile_clock.now_millis();
        let Some(intent) = self
            .session_restore_scheduler
            .poll(&mut self.profile_runtime, profile, now_millis, urgency)
            .map_err(|error| format!("failed to schedule session-restore save: {error}"))?
        else {
            return Ok(());
        };
        let save = intent.id();
        let worker = self
            .profile_worker
            .as_ref()
            .ok_or_else(|| "profile worker is unavailable for session-restore save".to_string())?;

        match worker.save_session_restore(intent) {
            Ok(()) => Ok(()),
            Err(error) => {
                let queue_full = error.is_full();
                let message = error.to_string();
                let intent = error.into_work();
                debug_assert_eq!(intent.id(), save);
                self.profile_runtime
                    .cancel_session_restore_save(save)
                    .map_err(|cancel| {
                        format!(
                            "failed to submit session-restore save {}: {message}; failed to cancel pending save: {cancel}",
                            save.get()
                        )
                    })?;
                if queue_full {
                    Ok(())
                } else {
                    Err(format!(
                        "failed to submit session-restore save {}: {message}",
                        save.get()
                    ))
                }
            }
        }
    }

    fn settings_flush_complete(&self) -> Result<bool, String> {
        let Some(profile) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.id())
        else {
            return Ok(true);
        };
        if self.profile_runtime.pending_settings_save().is_some() {
            return Ok(false);
        }
        self.profile_runtime
            .settings_is_dirty(profile)
            .map(|dirty| !dirty)
            .map_err(|error| format!("failed to inspect profile-settings dirty state: {error}"))
    }

    fn history_flush_complete(&self) -> Result<bool, String> {
        let Some(profile) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.id())
        else {
            return Ok(true);
        };
        if self
            .profile_runtime
            .pending_browsing_history_save()
            .is_some()
        {
            return Ok(false);
        }
        self.profile_runtime
            .browsing_history_is_dirty(profile)
            .map(|dirty| !dirty)
            .map_err(|error| format!("failed to inspect browsing-history dirty state: {error}"))
    }

    fn bookmarks_flush_complete(&self) -> Result<bool, String> {
        let Some(profile) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.id())
        else {
            return Ok(true);
        };
        if self.profile_runtime.pending_bookmarks_save().is_some() {
            return Ok(false);
        }
        self.profile_runtime
            .bookmarks_is_dirty(profile)
            .map(|dirty| !dirty)
            .map_err(|error| format!("failed to inspect bookmarks dirty state: {error}"))
    }

    fn session_restore_flush_complete(&self) -> Result<bool, String> {
        let Some(profile) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.id())
        else {
            return Ok(true);
        };
        if self
            .profile_runtime
            .pending_session_restore_save()
            .is_some()
        {
            return Ok(false);
        }
        self.profile_runtime
            .session_restore_is_dirty(profile)
            .map(|dirty| !dirty)
            .map_err(|error| format!("failed to inspect session-restore dirty state: {error}"))
    }

    fn profile_flush_complete(&self) -> Result<bool, String> {
        Ok(self.settings_flush_complete()?
            && self.history_flush_complete()?
            && self.bookmarks_flush_complete()?
            && self.session_restore_flush_complete()?)
    }

    fn drive_profile_saves(&mut self, flush: bool) -> Result<(), String> {
        let settings_urgency = if flush {
            ProfileSettingsSaveUrgency::Flush
        } else {
            ProfileSettingsSaveUrgency::Normal
        };
        let history_urgency = if flush {
            ProfileHistorySaveUrgency::Flush
        } else {
            ProfileHistorySaveUrgency::Normal
        };
        let bookmarks_urgency = if flush {
            ProfileBookmarksSaveUrgency::Flush
        } else {
            ProfileBookmarksSaveUrgency::Normal
        };
        let session_restore_urgency = if flush {
            ProfileSessionRestoreSaveUrgency::Flush
        } else {
            ProfileSessionRestoreSaveUrgency::Normal
        };
        self.drive_settings_save(settings_urgency)?;
        self.drive_history_save(history_urgency)?;
        self.drive_bookmarks_save(bookmarks_urgency)?;
        self.drive_session_restore_save(session_restore_urgency)
    }

    fn next_profile_save_due_millis(&self) -> Option<u64> {
        [
            self.settings_scheduler.next_save_due_millis(),
            self.history_scheduler.next_save_due_millis(),
            self.bookmarks_scheduler.next_save_due_millis(),
            self.session_restore_scheduler.next_save_due_millis(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn replacement_flush_requested(&self) -> bool {
        self.pending_profile_replacement.is_some()
    }

    fn drive_replaced_profile_lock_release(&mut self) -> Result<bool, String> {
        if let Some(pending) = self.pending_profile_lock_release {
            if pending.purpose == ProfileLockReleasePurpose::ReplacedProfile {
                return Ok(false);
            }
            return Err(format!(
                "cannot release replaced profile lock while {:?} lock release is pending",
                pending.purpose
            ));
        }

        let Some(lock) = self.replaced_profile_lock.as_ref().cloned() else {
            return Ok(true);
        };
        let owner = lock.owner();
        let worker = self.profile_worker.as_ref().ok_or_else(|| {
            "profile worker is unavailable for replaced profile-lock release".to_string()
        })?;

        match worker.release_lock(lock) {
            Ok(()) => {
                self.pending_profile_lock_release = Some(PendingProfileLockRelease {
                    owner,
                    purpose: ProfileLockReleasePurpose::ReplacedProfile,
                });
                Ok(false)
            }
            Err(error) if error.is_full() => {
                let returned = error.into_work();
                debug_assert_eq!(returned.owner(), owner);
                Ok(false)
            }
            Err(error) => {
                let message = error.to_string();
                let returned = error.into_work();
                debug_assert_eq!(returned.owner(), owner);
                Err(format!(
                    "failed to submit replaced profile-lock release for owner {}:{}: {message}",
                    owner.process_id(),
                    owner.owner_id()
                ))
            }
        }
    }

    fn commit_prepared_profile(
        &mut self,
        event_loop: &ActiveEventLoop,
        selection: crate::ProfileSelectionId,
        prepared: PreparedProfile,
    ) {
        if self.replaced_profile_lock.is_some()
            || self.pending_profile_lock_release.is_some_and(|pending| {
                pending.purpose == ProfileLockReleasePurpose::ReplacedProfile
            })
        {
            self.fail_with_rejected_profile(
                event_loop,
                prepared,
                "profile selection completed before the prior replaced lock was released",
            );
            return;
        }

        if self.profile_runtime.active_profile().is_some()
            && !self.profile_replacement_browser_quiescent()
        {
            if self.pending_profile_replacement.is_some() {
                self.fail_with_rejected_profile(
                    event_loop,
                    prepared,
                    "profile replacement overlapped an existing pending replacement",
                );
                return;
            }
            self.pending_profile_replacement = Some(prepared);
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        let replacing = self.profile_runtime.active_profile().is_some();
        if replacing && let Err(error) = self.enter_native_neutral() {
            self.fail_with_rejected_profile(event_loop, prepared, error);
            return;
        }

        match self.profile_runtime.commit_selection(prepared) {
            Ok(commit) => {
                let replaced = commit
                    .into_replaced_profile()
                    .map(|profile| profile.into_profile_lock());
                debug_assert!(self.pending_profile_replacement.is_none());
                self.replaced_profile_lock = replaced;
                self.profile_cycle_smoke_trace("selection committed");
                if let Err(error) = self.install_active_profile_session_restore() {
                    self.fail(event_loop, error);
                    return;
                }

                if self.replaced_profile_lock.is_some() {
                    if let Err(error) = self.reset_native_session_for_profile_switch() {
                        self.fail(event_loop, error);
                        return;
                    }
                    match self.drive_replaced_profile_lock_release() {
                        Ok(true) => {}
                        Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                        Err(error) => self.fail(event_loop, error),
                    }
                } else if let Err(error) = self.initialize(event_loop) {
                    self.fail(event_loop, error);
                }
            }
            Err(rejection)
                if matches!(
                    rejection.error(),
                    ProfileRuntimeError::ActiveProfileNotDurable { .. }
                ) =>
            {
                let (_, prepared) = rejection.into_parts();
                debug_assert!(self.pending_profile_replacement.is_none());
                if self.pending_profile_replacement.is_some() {
                    self.fail_with_rejected_profile(
                        event_loop,
                        prepared,
                        "profile replacement preparation overlapped an existing replacement",
                    );
                    return;
                }
                self.pending_profile_replacement = Some(prepared);
                if let Err(error) = self.drive_profile_saves(true) {
                    self.fail(event_loop, error);
                    return;
                }
                match self.profile_flush_complete() {
                    Ok(true) => self.continue_profile_replacement(event_loop),
                    Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                    Err(error) => self.fail(event_loop, error),
                }
            }
            Err(rejection) => {
                let (error, prepared) = rejection.into_parts();
                self.fail_with_rejected_profile(
                    event_loop,
                    prepared,
                    format!(
                        "failed to commit prepared profile selection {}: {error}",
                        selection.get()
                    ),
                );
            }
        }
    }

    fn continue_profile_replacement(&mut self, event_loop: &ActiveEventLoop) {
        if self.shutdown_requested {
            return;
        }

        if self.replaced_profile_lock.is_some()
            || self.pending_profile_lock_release.is_some_and(|pending| {
                pending.purpose == ProfileLockReleasePurpose::ReplacedProfile
            })
        {
            match self.drive_replaced_profile_lock_release() {
                Ok(true) => {}
                Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                Err(error) => self.fail(event_loop, error),
            }
            return;
        }

        if !self.profile_replacement_browser_quiescent() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        let Some(prepared) = self.pending_profile_replacement.take() else {
            return;
        };
        let selection = prepared.selection();
        self.commit_prepared_profile(event_loop, selection, prepared);
    }

    fn continue_shutdown_after_profile_flush(&mut self, event_loop: &ActiveEventLoop) {
        if self.profile_lock_release_completed {
            self.finish_shutdown(event_loop);
            return;
        }
        if self.profile_runtime.pending_selection().is_some()
            || self.pending_profile_catalog_discovery.is_some()
            || self.pending_profile_mutation.is_some()
        {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        if self.pending_profile_lock_release.is_some() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }

        if self.replaced_profile_lock.is_some() {
            match self.drive_replaced_profile_lock_release() {
                Ok(true) => {}
                Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                Err(error) => {
                    if self.fatal_error.is_none() {
                        self.fatal_error = Some(error);
                    }
                    self.finish_shutdown(event_loop);
                }
            }
            return;
        }

        if let Some(lock) = self.rejected_profile_lock.take() {
            let owner = lock.owner();
            let Some(worker) = self.profile_worker.as_ref() else {
                self.rejected_profile_lock = Some(lock);
                if self.fatal_error.is_none() {
                    self.fatal_error = Some(
                        "profile worker is unavailable for rejected profile-lock release"
                            .to_string(),
                    );
                }
                self.finish_shutdown(event_loop);
                return;
            };
            match worker.release_lock(lock) {
                Ok(()) => {
                    self.pending_profile_lock_release = Some(PendingProfileLockRelease {
                        owner,
                        purpose: ProfileLockReleasePurpose::RejectedSelection,
                    });
                    event_loop.set_control_flow(ControlFlow::Wait);
                }
                Err(error) if error.is_full() => {
                    let returned = error.into_work();
                    debug_assert_eq!(returned.owner(), owner);
                    self.rejected_profile_lock = Some(returned);
                    event_loop.set_control_flow(ControlFlow::Wait);
                }
                Err(error) => {
                    let message = error.to_string();
                    let returned = error.into_work();
                    debug_assert_eq!(returned.owner(), owner);
                    self.rejected_profile_lock = Some(returned);
                    if self.fatal_error.is_none() {
                        self.fatal_error = Some(format!(
                            "failed to submit rejected profile-lock release for owner {}:{}: {message}",
                            owner.process_id(),
                            owner.owner_id()
                        ));
                    }
                    self.finish_shutdown(event_loop);
                }
            }
            return;
        }

        self.profile_cycle_smoke_trace("submitting active lock release");
        let Some(lock) = self
            .profile_runtime
            .active_profile()
            .map(|profile| profile.profile_lock().clone())
        else {
            self.finish_shutdown(event_loop);
            return;
        };
        let owner = lock.owner();
        let Some(worker) = self.profile_worker.as_ref() else {
            if self.fatal_error.is_none() {
                self.fatal_error =
                    Some("profile worker is unavailable for profile-lock release".to_string());
            }
            self.finish_shutdown(event_loop);
            return;
        };

        match worker.release_lock(lock) {
            Ok(()) => {
                self.profile_cycle_smoke_trace("active lock release submitted");
                self.pending_profile_lock_release = Some(PendingProfileLockRelease {
                    owner,
                    purpose: ProfileLockReleasePurpose::ActiveShutdown,
                });
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            Err(error) if error.is_full() => {
                let returned = error.into_work();
                debug_assert_eq!(returned.owner(), owner);
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            Err(error) => {
                let message = error.to_string();
                let returned = error.into_work();
                debug_assert_eq!(returned.owner(), owner);
                if self.fatal_error.is_none() {
                    self.fatal_error = Some(format!(
                        "failed to submit profile-lock release for owner {}:{}: {message}",
                        owner.process_id(),
                        owner.owner_id()
                    ));
                }
                self.finish_shutdown(event_loop);
            }
        }
    }

    fn fail_with_rejected_profile(
        &mut self,
        event_loop: &ActiveEventLoop,
        prepared: crate::PreparedProfile,
        error: impl std::fmt::Display,
    ) {
        let selection = prepared.selection();
        let cancellation_failure = if self
            .profile_runtime
            .pending_selection()
            .is_some_and(|pending| pending.id() == selection)
        {
            self.profile_runtime
                .cancel_selection(selection)
                .err()
                .map(|cancel| format!("failed to cancel rejected profile selection: {cancel}"))
        } else {
            None
        };
        let message = error.to_string();
        let navigation_failure = self.fail_initial_navigation(&message).err();
        if self.fatal_error.is_none() {
            let mut failures = vec![message];
            if let Some(failure) = cancellation_failure {
                failures.push(failure);
            }
            if let Some(failure) = navigation_failure {
                failures.push(failure);
            }
            self.fatal_error = Some(failures.join("; "));
        }
        debug_assert!(self.rejected_profile_lock.is_none());
        if self.rejected_profile_lock.is_none() {
            self.rejected_profile_lock = Some(prepared.into_profile_lock());
        }
        self.shutdown(event_loop);
    }

    fn submit_initial_profile_selection(&mut self) -> Result<(), String> {
        if self.initial_profile_selection.is_none() {
            return Ok(());
        }
        let worker = self.profile_worker.as_ref().ok_or_else(|| {
            "profile worker is unavailable before initial profile selection".to_string()
        })?;
        let intent = self
            .initial_profile_selection
            .take()
            .expect("initial profile selection was checked");
        let selection = intent.id();

        match worker.prepare(intent) {
            Ok(()) => Ok(()),
            Err(error) => {
                let message = error.to_string();
                let intent = error.into_work();
                debug_assert_eq!(intent.id(), selection);
                self.profile_runtime
                    .cancel_selection(selection)
                    .map_err(|cancel| {
                        format!(
                            "failed to submit initial profile preparation: {message}; failed to cancel selection: {cancel}"
                        )
                    })?;
                Err(format!(
                    "failed to submit initial profile preparation: {message}"
                ))
            }
        }
    }

    fn handle_profile_worker_completion(
        &mut self,
        event_loop: &ActiveEventLoop,
        completion: ProfileWorkerCompletion,
    ) {
        match completion {
            ProfileWorkerCompletion::Prepared { selection, result } => {
                let prepared = match result {
                    Ok(prepared) => *prepared,
                    Err(error) => {
                        let recoverable_catalog_failure = !self.shutdown_requested
                            && self.profile_runtime.active_profile().is_some()
                            && self
                                .profile_runtime
                                .pending_selection()
                                .is_some_and(|intent| {
                                    intent.id() == selection
                                        && intent.expected_storage_id().is_some()
                                })
                            && matches!(
                                &error,
                                ProfilePreparationError::StorageIdentityMismatch { .. }
                                    | ProfilePreparationError::Identity(_)
                                    | ProfilePreparationError::Metadata(_)
                                    | ProfilePreparationError::Storage(_)
                                    | ProfilePreparationError::Settings(_)
                                    | ProfilePreparationError::BrowsingHistory(_)
                                    | ProfilePreparationError::Bookmarks(_)
                                    | ProfilePreparationError::SessionRestore(_)
                                    | ProfilePreparationError::Lock(
                                        crate::ProfileLockError::Held { .. }
                                    )
                                    | ProfilePreparationError::Lock(crate::ProfileLockError::Io {
                                        kind: io::ErrorKind::NotFound,
                                        ..
                                    })
                            );
                        let cancellation = self.profile_runtime.cancel_selection(selection);
                        if recoverable_catalog_failure && cancellation.is_ok() {
                            self.profile_unavailable = true;
                            self.redraw_chrome();
                            return;
                        }
                        let message = match cancellation {
                            Ok(_) => format!(
                                "failed to prepare profile selection {}: {error}",
                                selection.get()
                            ),
                            Err(cancel) => format!(
                                "failed to prepare profile selection {}: {error}; failed to cancel selection: {cancel}",
                                selection.get()
                            ),
                        };
                        self.fail(event_loop, message);
                        return;
                    }
                };

                if prepared.selection() != selection {
                    let actual = prepared.selection();
                    self.fail_with_rejected_profile(
                        event_loop,
                        prepared,
                        format!(
                            "profile worker completion {} returned prepared selection {}",
                            selection.get(),
                            actual.get()
                        ),
                    );
                    return;
                }

                if self.shutdown_requested {
                    if let Err(error) = self.profile_runtime.cancel_selection(selection)
                        && self.fatal_error.is_none()
                    {
                        self.fatal_error = Some(format!(
                            "failed to cancel prepared profile selection {} during shutdown: {error}",
                            selection.get()
                        ));
                    }
                    debug_assert!(self.rejected_profile_lock.is_none());
                    if self.rejected_profile_lock.is_none() {
                        self.rejected_profile_lock = Some(prepared.into_profile_lock());
                    }
                    match self.profile_flush_complete() {
                        Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                        Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                        Err(error) => self.fail(event_loop, error),
                    }
                    return;
                }

                self.profile_cycle_smoke_trace("selection prepared");
                self.commit_prepared_profile(event_loop, selection, prepared);
            }
            ProfileWorkerCompletion::LockReleased { owner, result } => {
                let expected = self.pending_profile_lock_release;
                if expected.map(|pending| pending.owner) != Some(owner) {
                    self.fail(
                        event_loop,
                        format!(
                            "profile-lock release {}:{} is stale; expected {:?}",
                            owner.process_id(),
                            owner.owner_id(),
                            expected
                        ),
                    );
                    return;
                }
                let pending = self
                    .pending_profile_lock_release
                    .take()
                    .expect("profile-lock release owner was validated");
                if let Err(error) = result {
                    if self.fatal_error.is_none() {
                        self.fatal_error = Some(format!(
                            "profile-lock release {}:{} failed on profile worker: {error}",
                            owner.process_id(),
                            owner.owner_id()
                        ));
                    }
                    match pending.purpose {
                        ProfileLockReleasePurpose::ReplacedProfile => {
                            self.replaced_profile_lock = None;
                            self.shutdown(event_loop);
                        }
                        ProfileLockReleasePurpose::RejectedSelection => {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                                Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                                Err(error) => self.fail(event_loop, error),
                            }
                        }
                        ProfileLockReleasePurpose::ActiveShutdown => {
                            self.finish_shutdown(event_loop);
                        }
                    }
                    return;
                }
                match pending.purpose {
                    ProfileLockReleasePurpose::RejectedSelection => {
                        match self.profile_flush_complete() {
                            Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                            Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                            Err(error) => self.fail(event_loop, error),
                        }
                    }
                    ProfileLockReleasePurpose::ReplacedProfile => {
                        self.replaced_profile_lock = None;
                        self.profile_cycle_smoke_trace("replaced lock released");
                        if self.shutdown_requested {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                                Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                                Err(error) => self.fail(event_loop, error),
                            }
                        } else {
                            let replay_started = match self.start_restored_reload_if_ready() {
                                Ok(started) => started,
                                Err(error) => {
                                    self.fail(event_loop, error);
                                    return;
                                }
                            };
                            if !replay_started
                                && self.needs_redraw
                                && !self.profile_transition_in_progress()
                                && let Err(error) = self.start_frame()
                            {
                                self.fail(event_loop, error);
                            }
                        }
                    }
                    ProfileLockReleasePurpose::ActiveShutdown => {
                        self.profile_cycle_smoke_trace("active lock released");
                        self.profile_lock_release_completed = true;
                        self.finish_shutdown(event_loop);
                    }
                }
            }
            ProfileWorkerCompletion::SettingsSaved(completion) => {
                let save = completion.id();
                let storage_error = completion.result().as_ref().err().map(ToString::to_string);
                match self.profile_runtime.complete_settings_save(completion) {
                    Ok(_) => {
                        if let Some(error) = storage_error {
                            if self.fatal_error.is_none() {
                                self.fatal_error = Some(format!(
                                    "profile-settings save {} failed on profile worker: {error}",
                                    save.get()
                                ));
                            }
                            self.begin_shutdown();
                            self.finish_shutdown(event_loop);
                            return;
                        }

                        let flush = self.shutdown_requested || self.replacement_flush_requested();
                        if let Err(error) = self.drive_profile_saves(flush) {
                            self.fail(event_loop, error);
                            return;
                        }
                        if self.shutdown_requested {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                                Ok(false) => {}
                                Err(error) => self.fail(event_loop, error),
                            }
                        } else if self.pending_profile_replacement.is_some() {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_profile_replacement(event_loop),
                                Ok(false) => {}
                                Err(error) => self.fail(event_loop, error),
                            }
                        }
                    }
                    Err(error) => self.fail(
                        event_loop,
                        format!(
                            "failed to reconcile profile-settings save {}: {error}",
                            save.get()
                        ),
                    ),
                }
            }
            ProfileWorkerCompletion::HistorySaved(completion) => {
                let save = completion.id();
                let storage_error = completion.result().as_ref().err().map(ToString::to_string);
                match self
                    .profile_runtime
                    .complete_browsing_history_save(completion)
                {
                    Ok(_) => {
                        if let Some(error) = storage_error {
                            if self.fatal_error.is_none() {
                                self.fatal_error = Some(format!(
                                    "browsing-history save {} failed on profile worker: {error}",
                                    save.get()
                                ));
                            }
                            self.begin_shutdown();
                            self.finish_shutdown(event_loop);
                            return;
                        }

                        let flush = self.shutdown_requested || self.replacement_flush_requested();
                        if let Err(error) = self.drive_profile_saves(flush) {
                            self.fail(event_loop, error);
                            return;
                        }
                        if self.shutdown_requested {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                                Ok(false) => {}
                                Err(error) => self.fail(event_loop, error),
                            }
                        } else if self.pending_profile_replacement.is_some() {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_profile_replacement(event_loop),
                                Ok(false) => {}
                                Err(error) => self.fail(event_loop, error),
                            }
                        }
                    }
                    Err(error) => self.fail(
                        event_loop,
                        format!(
                            "failed to reconcile browsing-history save {}: {error}",
                            save.get()
                        ),
                    ),
                }
            }
            ProfileWorkerCompletion::CatalogDiscovered { intent, result } => {
                self.profile_cycle_smoke_trace("catalog discovery completed");
                let Some(pending) = self.pending_profile_catalog_discovery.take() else {
                    self.fail(
                        event_loop,
                        "stale profile catalog completion has no pending request",
                    );
                    return;
                };
                if !pending.submitted || pending.intent != intent {
                    self.fail(
                        event_loop,
                        "profile catalog completion does not match the exact pending request",
                    );
                    return;
                }
                if self.shutdown_requested {
                    match self.profile_flush_complete() {
                        Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                        Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                        Err(error) => self.fail(event_loop, error),
                    }
                    return;
                }
                if pending.picker {
                    self.profile_catalog_revision =
                        match self.profile_catalog_revision.checked_add(1) {
                            Some(revision) => revision,
                            None => {
                                self.fail(event_loop, "profile catalog revision exhausted");
                                return;
                            }
                        };
                    match result {
                        Ok(entries) => self.profile_catalog = entries,
                        Err(_) => self.profile_unavailable = true,
                    }
                    self.library = Some(LibrarySelection::new(LibraryKind::Profiles));
                    self.pending_scroll = None;
                    self.redraw_chrome();
                    return;
                }
                match result {
                    Ok(entries) => {
                        if let Err(error) = self.complete_profile_cycle(entries) {
                            self.fail(event_loop, error);
                        } else {
                            event_loop.set_control_flow(ControlFlow::Wait);
                        }
                    }
                    Err(error) => self.fail(
                        event_loop,
                        format!("profile catalog discovery failed: {error}"),
                    ),
                }
            }
            ProfileWorkerCompletion::ProfileCreated { intent, result } => {
                let result = result
                    .map_err(|error| {
                        let fatal = matches!(&error, ProfileCatalogCreateError::LockRelease { .. });
                        (format!("profile creation failed: {error}"), fatal)
                    })
                    .and_then(|entry| {
                        let id = entry.storage_id().filter(|id| {
                            entry.metadata().is_some_and(|metadata| {
                                metadata.storage_id() == *id
                                    && metadata.display_name() == intent.display_name()
                            })
                        });
                        id.ok_or_else(|| {
                            (
                                "profile creation returned inconsistent metadata".into(),
                                true,
                            )
                        })
                    });
                self.finish_profile_mutation(
                    event_loop,
                    ProfileMutationIntent::Create(intent),
                    result,
                );
            }
            ProfileWorkerCompletion::BookmarksSaved(completion) => {
                let save = completion.id();
                let storage_error = completion.result().as_ref().err().map(ToString::to_string);
                match self.profile_runtime.complete_bookmarks_save(completion) {
                    Ok(_) => {
                        if let Some(error) = storage_error {
                            if self.fatal_error.is_none() {
                                self.fatal_error = Some(format!(
                                    "bookmarks save {} failed on profile worker: {error}",
                                    save.get()
                                ));
                            }
                            self.begin_shutdown();
                            self.finish_shutdown(event_loop);
                            return;
                        }

                        let flush = self.shutdown_requested || self.replacement_flush_requested();
                        if let Err(error) = self.drive_profile_saves(flush) {
                            self.fail(event_loop, error);
                            return;
                        }
                        if self.shutdown_requested {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                                Ok(false) => {}
                                Err(error) => self.fail(event_loop, error),
                            }
                        } else if self.pending_profile_replacement.is_some() {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_profile_replacement(event_loop),
                                Ok(false) => {}
                                Err(error) => self.fail(event_loop, error),
                            }
                        }
                    }
                    Err(error) => self.fail(
                        event_loop,
                        format!("failed to reconcile bookmarks save {}: {error}", save.get()),
                    ),
                }
            }
            ProfileWorkerCompletion::SessionRestoreSaved(completion) => {
                let save = completion.id();
                let storage_error = completion.result().as_ref().err().map(ToString::to_string);
                match self
                    .profile_runtime
                    .complete_session_restore_save(completion)
                {
                    Ok(_) => {
                        if let Some(error) = storage_error {
                            if self.fatal_error.is_none() {
                                self.fatal_error = Some(format!(
                                    "session-restore save {} failed on profile worker: {error}",
                                    save.get()
                                ));
                            }
                            self.begin_shutdown();
                            self.finish_shutdown(event_loop);
                            return;
                        }

                        let flush = self.shutdown_requested || self.replacement_flush_requested();
                        if let Err(error) = self.drive_profile_saves(flush) {
                            self.fail(event_loop, error);
                            return;
                        }
                        if self.shutdown_requested {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                                Ok(false) => {}
                                Err(error) => self.fail(event_loop, error),
                            }
                        } else if self.pending_profile_replacement.is_some() {
                            match self.profile_flush_complete() {
                                Ok(true) => self.continue_profile_replacement(event_loop),
                                Ok(false) => {}
                                Err(error) => self.fail(event_loop, error),
                            }
                        }
                    }
                    Err(error) => self.fail(
                        event_loop,
                        format!(
                            "failed to reconcile session-restore save {}: {error}",
                            save.get()
                        ),
                    ),
                }
            }
            ProfileWorkerCompletion::ProfileRenamed { intent, result } => {
                let mutation = ProfileMutationIntent::Rename(intent.clone());
                if !self
                    .pending_profile_mutation
                    .as_ref()
                    .is_some_and(|pending| pending.submitted && pending.intent == mutation)
                {
                    self.finish_profile_mutation(
                        event_loop,
                        mutation,
                        Err((
                            "profile rename completion has no exact pending request".into(),
                            true,
                        )),
                    );
                    return;
                }
                let owned = intent.owned_lock().is_some();
                let result = result
                    .map_err(|error| {
                        let fatal = owned
                            || matches!(&error, ProfileCatalogRenameError::LockRelease { .. });
                        (format!("profile rename failed: {error}"), fatal)
                    })
                    .and_then(|metadata| {
                        if metadata.storage_id() != intent.storage_id()
                            || intent.expected_generation().checked_add(1)
                                != Some(metadata.generation())
                            || metadata.display_name() != intent.display_name()
                        {
                            return Err((
                                "profile rename returned inconsistent metadata".into(),
                                true,
                            ));
                        }
                        let storage_id = metadata.storage_id();
                        if owned {
                            if !self
                                .profile_runtime
                                .apply_active_profile_rename(&intent, metadata)
                            {
                                return Err((
                                    "active profile rename lost its exact owner".into(),
                                    true,
                                ));
                            }
                            self.update_window_title();
                        }
                        Ok(storage_id)
                    });
                self.finish_profile_mutation(event_loop, mutation, result);
            }
        }
    }

    fn initialize(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        if let Some(window) = &self.window {
            if self.worker_ready && !self.pending_surface.is_pending() {
                window.request_redraw();
            }
            return Ok(());
        }

        let application_icon = application_icon()?;
        let icon = Icon::from_rgba(
            application_icon.rgba,
            application_icon.width,
            application_icon.height,
        )
        .map_err(|error| format!("failed to build Zorya application icon: {error}"))?;
        let color_scheme_preference = self.active_color_scheme_preference()?;
        let theme = native_window_theme(color_scheme_preference);
        let attributes = Window::default_attributes()
            .with_title("Zorya")
            .with_window_icon(Some(icon))
            .with_inner_size(LogicalSize::new(1100.0, 760.0))
            .with_min_inner_size(LogicalSize::new(480.0, 240.0))
            .with_theme(theme);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|error| format!("failed to create native window: {error}"))?,
        );
        let target = self
            .requests
            .allocate(self.browser_window, self.tab)
            .map_err(|error| error.to_string())?;
        self.pending_init
            .begin(target)
            .map_err(|error| error.to_string())?;

        let worker =
            match WorkerHandle::spawn(target, self.presentation.generation(), self.proxy.clone()) {
                Ok(worker) => worker,
                Err(error) => {
                    self.pending_init.complete_if_current(target);
                    return Err(error);
                }
            };

        self.window = Some(window);
        self.applied_color_scheme_preference = Some(color_scheme_preference);
        self.worker = Some(worker);
        self.update_window_title();
        Ok(())
    }

    fn target_alive(&self, target: AsyncTarget) -> bool {
        self.browser.window(target.window()).is_some_and(|window| {
            window
                .tabs()
                .iter()
                .any(|candidate| candidate.id() == target.tab())
        })
    }

    fn navigation_target_is_current(&self, target: WorkerNavigationTarget) -> bool {
        self.pending_navigation_targets.get(&target.tab) == Some(&target)
            && self
                .browser
                .window(target.window)
                .and_then(|window| window.tab(target.tab))
                .and_then(|tab| tab.navigation().pending())
                .is_some_and(|pending| pending.id() == target.navigation)
    }

    fn clear_navigation_target_if_current(&mut self, target: WorkerNavigationTarget) {
        if self.pending_navigation_targets.get(&target.tab) == Some(&target) {
            self.pending_navigation_targets.remove(&target.tab);
        }
    }

    fn dispatch_navigation_start(
        &mut self,
        tab: TabId,
        start: NavigationStart,
    ) -> Result<NavigationId, String> {
        self.dispatch_navigation_start_with_link(tab, start, None)
    }

    fn dispatch_navigation_start_with_link(
        &mut self,
        tab: TabId,
        start: NavigationStart,
        link: Option<(LinkClick, PreparedLinkNavigation)>,
    ) -> Result<NavigationId, String> {
        let navigation = start.intent().id();
        self.link_press = None;
        self.pending_scroll = None;
        self.presented_document = None;
        if self.profile_transition_in_progress() || self.pending_navigation_dispatch.is_some() {
            let _ = self.browser.fail_navigation(
                self.browser_window,
                tab,
                navigation,
                "browser navigation was blocked by an in-progress profile transition",
            );
            return Err("browser navigation is blocked during a profile transition".into());
        }
        let profile = self.active_profile_id()?;
        let target = WorkerNavigationTarget::new(self.browser_window, tab, navigation, profile);
        let location = start.intent().requested_location().to_owned();
        let result = self
            .worker
            .as_ref()
            .ok_or_else(|| "render worker is unavailable".to_string())
            .and_then(|worker| match link {
                Some((click, prepared)) => {
                    if prepared.location() != location.as_str() {
                        return Err("prepared link differs from browser navigation intent".into());
                    }
                    worker.send(WorkerCommand::BeginPreparedLink {
                        target,
                        click,
                        prepared,
                    })
                }
                None => worker.begin_navigation(target, location),
            });
        if let Err(error) = result {
            let _ = self.browser.fail_navigation(
                self.browser_window,
                tab,
                navigation,
                format!("native navigation dispatch failed: {error}"),
            );
            return Err(error);
        }
        self.pending_navigation_targets.insert(tab, target);
        self.pending_navigation_dispatch = Some(target);
        self.needs_redraw = true;
        Ok(navigation)
    }

    fn dispatch_http_smoke_frame(&mut self) -> Result<(), String> {
        if !self.http_smoke_committed || self.http_smoke_frame.is_some() {
            return Ok(());
        }
        if self.pending_frame.is_pending() {
            self.needs_redraw = true;
            return Ok(());
        }

        self.needs_redraw = true;
        self.start_frame()?;
        let target = self
            .pending_frame
            .current()
            .ok_or_else(|| "HTTP smoke post-commit frame was not dispatched".to_string())?;
        if target.tab() != self.tab {
            return Err(format!(
                "HTTP smoke post-commit frame targeted tab {} instead of {}",
                target.tab().get(),
                self.tab.get()
            ));
        }
        self.http_smoke_frame = Some(target);
        Ok(())
    }

    fn start_startup_navigation(&mut self) -> Result<bool, String> {
        let Some(location) = self.startup_location.take() else {
            return self.start_restored_reload_if_ready();
        };
        if !self.worker_ready
            || self.profile_transition_in_progress()
            || !self.materialized_tabs.contains(&self.tab)
            || self
                .browser
                .window(self.browser_window)
                .and_then(|window| window.active_tab_id())
                != Some(self.tab)
        {
            return Err("startup navigation has no current active View".into());
        }

        // An explicit launch replaces the restored tab's reload, not its history or other tabs.
        self.restored_reload_pending = false;
        let start = self
            .browser
            .begin_navigation(self.browser_window, self.tab, location)
            .map_err(|error| format!("failed to begin startup navigation: {error}"))?;
        let navigation = self.dispatch_navigation_start(self.tab, start)?;
        self.startup_navigation = Some(navigation);
        Ok(true)
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn create_surface(&self) -> Result<WindowsGpuSurface, String> {
        let window = self
            .window
            .as_ref()
            .ok_or_else(|| "native window is unavailable".to_string())?;
        let gpu = self
            .gpu
            .as_ref()
            .ok_or_else(|| "Windows GPU device is unavailable".to_string())?;
        let size = window.inner_size();

        gpu.create_surface(Arc::clone(window), size.width, size.height)
            .map_err(|error| format!("failed to create Web content surface: {error}"))
    }

    fn attach_initial_surface(&mut self, target: AsyncTarget) -> Result<(), String> {
        let surface = self.create_surface()?;
        self.worker
            .as_ref()
            .ok_or_else(|| "render worker is unavailable".to_string())?
            .attach_initial_surface(target, surface)
    }

    fn start_frame(&mut self) -> Result<(), String> {
        if !self.worker_ready || self.startup_navigation.is_some() {
            return Ok(());
        }
        if self.pending_frame.is_pending()
            || self.pending_surface.is_pending()
            || self.pending_tab_create.is_some()
            || self.pending_chrome_action.is_some()
            || self.pending_link.is_some()
            || self.pending_navigation_dispatch.is_some()
            || self.pending_navigation_cancel.is_some()
        {
            self.needs_redraw = true;
            return Ok(());
        }
        if self.pending_target_permit.is_some() {
            return self.dispatch_pending_target_frame();
        }
        if self.profile_transition_in_progress() {
            self.needs_redraw = true;
            return Ok(());
        }

        let permit = match self.presentation.authorize_current_frame(self.tab) {
            Ok(permit) => PresentationFramePermit::from(permit),
            Err(
                PresentationHandoffError::PendingActivationBlocksCurrentFrame { .. }
                | PresentationHandoffError::CurrentFrameContentNeutral { .. },
            ) => {
                self.needs_redraw = true;
                return Ok(());
            }
            Err(error) => return Err(error.to_string()),
        };
        self.start_frame_with_permit(permit)
    }

    fn start_frame_with_permit(&mut self, permit: PresentationFramePermit) -> Result<(), String> {
        if !self.worker_ready {
            return Err("render worker is not ready".into());
        }
        if self.pending_frame.is_pending() || self.pending_surface.is_pending() {
            return Err("cannot dispatch a frame while presentation work is pending".into());
        }

        let Some(layout) = self.current_chrome_layout() else {
            if let PresentationFramePermit::Target(target) = permit {
                self.pending_target_permit = Some(target);
            }
            self.needs_redraw = true;
            return Ok(());
        };
        self.reconcile_close_window_prompt();
        let mut chrome = ChromeFrame::new(
            self.browser
                .window(self.browser_window)
                .ok_or_else(|| "browser window is unavailable".to_string())?,
            layout,
            self.active_profile_id()?,
            permit.generation(),
            self.address_cursor,
            &self.library_chrome()?,
            self.recently_closed_tabs.latest().is_some() && self.native_tab_capacity_available(),
        )
        .filter(|frame| frame.tab == permit.tab())
        .ok_or_else(|| "browser chrome does not match the authorized frame".to_string())?;
        if let Some((_, prompt)) = &self.close_window_prompt {
            chrome.show_window_close_prompt(prompt);
        }

        let target = self
            .requests
            .allocate(self.browser_window, permit.tab())
            .map_err(|error| error.to_string())?;
        self.pending_frame
            .begin(target)
            .map_err(|error| error.to_string())?;

        let scroll = self.pending_scroll.take().filter(|scroll| {
            matches!(permit, PresentationFramePermit::Current(_))
                && scroll.context.matches(&chrome)
                && self.presented_document == Some(scroll.context.document)
                && !self.pending_navigation_targets.contains_key(&chrome.tab)
        });
        let render_result = self
            .worker
            .as_ref()
            .ok_or_else(|| "render worker is unavailable".to_string())
            .and_then(|worker| worker.render(target, permit, chrome.clone(), scroll));
        if let Err(error) = render_result {
            self.pending_frame.complete_if_current(target);
            return Err(error);
        }

        self.link_press = None;
        self.pending_chrome_frame = Some(chrome);
        self.needs_redraw = false;
        Ok(())
    }

    fn dispatch_pending_target_frame(&mut self) -> Result<(), String> {
        if self.pending_frame.is_pending()
            || self.pending_surface.is_pending()
            || self.pending_link.is_some()
            || self.pending_navigation_dispatch.is_some()
        {
            return Ok(());
        }
        let Some(permit) = self.pending_target_permit.take() else {
            return Ok(());
        };
        self.start_frame_with_permit(PresentationFramePermit::from(permit))
    }

    fn enter_native_neutral(&mut self) -> Result<(), String> {
        self.cancel_address_edit()?;
        self.library_filter.reset();
        self.library = None;
        self.history_clear_prompt = None;
        self.library_name_editor = None;
        self.profile_catalog.clear();
        self.profile_unavailable = false;
        self.pending_chrome_action = None;
        self.presented_chrome = None;
        self.presented_document = None;
        self.pending_scroll = None;
        let window = self
            .window
            .as_ref()
            .ok_or_else(|| "native window is unavailable".to_string())?;

        if window.is_visible() != Some(false) {
            self.restore_focus_after_activation |= window.has_focus();
            window.set_visible(false);
        }
        if window.is_visible() != Some(false) {
            return Err("native window did not confirm the browser-owned neutral state".into());
        }
        Ok(())
    }

    fn leave_native_neutral(&mut self) -> Result<(), String> {
        let window = self
            .window
            .as_ref()
            .ok_or_else(|| "native window is unavailable".to_string())?;
        window.set_visible(true);
        if window.is_visible() != Some(true) {
            return Err("native window did not confirm the target presentation state".into());
        }

        if self.restore_focus_after_activation {
            window.focus_window();
        }
        self.restore_focus_after_activation = false;
        Ok(())
    }

    fn native_neutral_confirmed(&self) -> bool {
        self.presentation.content() == WebContentPresentation::Neutral
            && self.window.as_ref().and_then(|window| window.is_visible()) == Some(false)
    }

    fn start_restored_tab_create(&mut self, action: RestoredTabAction) -> Result<(), String> {
        let start = action.activation();
        let intent = start.intent();
        if start.superseded().is_some()
            || self.pending_tab_create.is_some()
            || self.presentation.pending_activation().is_some()
            || self.pending_frame.is_pending()
            || self.pending_surface.is_pending()
            || self.pending_navigation_dispatch.is_some()
            || self.profile_transition_in_progress()
            || self.materialized_tabs.contains(&intent.to())
            || intent.from() != self.tab
        {
            return Err("invalid restored-tab materialization state".into());
        }
        if !action.is_current(&self.browser, self.browser_window, self.tab) {
            return Err("restored-tab materialization has no exact saved location".into());
        }
        let profile = self.active_profile_id()?;
        let target = self
            .requests
            .allocate(self.browser_window, intent.to())
            .map_err(|error| error.to_string())?;
        let result = self
            .worker
            .as_ref()
            .ok_or_else(|| "render worker is unavailable".to_string())
            .and_then(|worker| worker.create_view(target));
        if let Err(error) = result {
            self.browser
                .cancel_tab_activation(self.browser_window, intent.id())
                .map_err(|cancel| format!("failed to cancel restored-tab activation: {cancel}"))?;
            return Err(error);
        }
        self.pending_tab_create = Some(PendingNativeTabCreate {
            target,
            kind: NativeTabCreateKind::Restored { profile, action },
        });
        Ok(())
    }

    fn begin_native_tab_activation(&mut self, start: TabActivationStart) -> Result<(), String> {
        if !self.materialized_tabs.contains(&start.intent().to()) {
            return self.start_restored_tab_create(RestoredTabAction::Activate(start));
        }
        self.finish_native_tab_activation(start, false)
    }

    fn finish_native_tab_activation(
        &mut self,
        start: TabActivationStart,
        reload_restored: bool,
    ) -> Result<(), String> {
        let intent = start.intent();
        if intent.from() == intent.to() {
            self.browser
                .cancel_tab_activation(self.browser_window, intent.id())
                .map_err(|error| format!("failed to cancel no-op tab activation: {error}"))?;
            return Ok(());
        }

        self.presentation
            .begin_activation(intent)
            .map_err(|error| format!("failed to begin presentation handoff: {error}"))?;
        self.enter_native_neutral()?;
        self.presentation
            .confirm_neutral(intent.id())
            .map_err(|error| format!("failed to confirm neutral presentation state: {error}"))?;

        let committed = self
            .browser
            .commit_tab_activation(self.browser_window, intent.id())
            .map_err(|error| format!("failed to commit product tab activation: {error}"))?;
        if committed != intent.to() {
            return Err(format!(
                "product activation committed tab {} instead of target {}",
                committed.get(),
                intent.to().get()
            ));
        }

        self.presentation
            .acknowledge_chrome_commit(intent.id(), committed)
            .map_err(|error| format!("failed to acknowledge target chrome commit: {error}"))?;
        let permit = self
            .presentation
            .authorize_target_frame(intent.id(), committed)
            .map_err(|error| format!("failed to authorize target frame: {error}"))?;

        self.tab = committed;
        self.synchronize_session_restore()?;
        self.pending_target_permit = Some(permit);
        if reload_restored {
            self.restored_reload_pending = true;
            self.start_restored_reload_if_ready()?;
        }
        self.dispatch_pending_target_frame()
    }

    fn native_tab_capacity_available(&self) -> bool {
        self.browser
            .window(self.browser_window)
            .is_some_and(|window| window.tabs().len() < crate::MAX_SESSION_TABS_PER_WINDOW)
            && self
                .browser
                .windows()
                .map(|window| window.tabs().len())
                .sum::<usize>()
                < crate::MAX_SESSION_TABS
    }

    fn start_reopen_closed_tab(&mut self) -> Result<(), String> {
        if self.chrome_context().is_none()
            || self.pending_frame.is_pending()
            || !self.native_tab_capacity_available()
        {
            return Ok(());
        }
        let Some(location) = self.recently_closed_tabs.latest().map(str::to_owned) else {
            return Ok(());
        };
        let tab = self
            .browser
            .create_tab(self.browser_window)
            .map_err(|error| error.to_string())?;
        let result = (|| {
            let navigation = self
                .browser
                .begin_navigation(self.browser_window, tab, &location)
                .map_err(|error| error.to_string())?
                .intent()
                .id();
            self.browser
                .commit_navigation(self.browser_window, tab, navigation, &location)
                .map_err(|error| error.to_string())?;
            let start = self
                .browser
                .begin_tab_activation(self.browser_window, tab)
                .map_err(|error| error.to_string())?;
            self.start_restored_tab_create(RestoredTabAction::Reopen(start))
        })();
        if result.is_err() {
            self.browser
                .close_tab(self.browser_window, tab)
                .map_err(|error| error.to_string())?;
        }
        result
    }

    fn start_new_tab(&mut self) -> Result<(), String> {
        self.start_new_tab_with_activation(true)
    }

    fn start_new_tab_with_activation(&mut self, activate_after_create: bool) -> Result<(), String> {
        self.start_new_tab_with_location(activate_after_create, None)
    }

    fn start_new_tab_with_location(
        &mut self,
        activate_after_create: bool,
        location: Option<String>,
    ) -> Result<(), String> {
        if self.profile_transition_in_progress() {
            return Ok(());
        }
        if !self.worker_ready
            || self.pending_tab_create.is_some()
            || self.pending_frame.is_pending()
            || self.pending_surface.is_pending()
            || self.presentation.pending_activation().is_some()
        {
            return Ok(());
        }

        if !self.native_tab_capacity_available() {
            return Ok(());
        }

        let profile = self.active_profile_id()?;
        let effect = self
            .browser
            .dispatch_browser_command(self.browser_window, BrowserCommand::NewTab)
            .map_err(|error| format!("failed to create browser tab: {error}"))?;
        let BrowserCommandEffect::TabCreated(tab) = effect else {
            return Err("new-tab command returned an unexpected effect".into());
        };
        let navigation =
            match self
                .browser
                .begin_navigation(self.browser_window, tab, START_LOCATION)
            {
                Ok(start) => start.intent().id(),
                Err(error) => {
                    let _ = self.browser.close_tab(self.browser_window, tab);
                    return Err(format!("failed to begin new-tab navigation: {error}"));
                }
            };
        let target = match self.requests.allocate(self.browser_window, tab) {
            Ok(target) => target,
            Err(error) => {
                let _ = self.browser.fail_navigation(
                    self.browser_window,
                    tab,
                    navigation,
                    "native tab creation request allocation failed",
                );
                let _ = self.browser.close_tab(self.browser_window, tab);
                return Err(error.to_string());
            }
        };

        let create_result = self
            .worker
            .as_ref()
            .ok_or_else(|| "render worker is unavailable".to_string())
            .and_then(|worker| worker.create_view(target));
        if let Err(error) = create_result {
            let _ = self.browser.fail_navigation(
                self.browser_window,
                tab,
                navigation,
                "native Rarog View creation could not be dispatched",
            );
            let _ = self.browser.close_tab(self.browser_window, tab);
            return Err(error);
        }

        self.pending_tab_create = Some(PendingNativeTabCreate {
            target,
            kind: NativeTabCreateKind::New {
                profile,
                navigation,
                activate_after_create,
                location,
            },
        });
        Ok(())
    }

    fn start_rapid_tab_activation_smoke(&mut self) -> Result<(), String> {
        if self.run_mode != RunMode::ExitAfterRapidTabActivation {
            return Err("rapid activation smoke started outside its run mode".into());
        }
        if self.rapid_smoke_tabs.len() != 2 {
            return Err(format!(
                "rapid activation smoke requires two background tabs; found {}",
                self.rapid_smoke_tabs.len()
            ));
        }

        let source = self.tab;
        let first = self.rapid_smoke_tabs[0];
        let second = self.rapid_smoke_tabs[1];
        if source == first || source == second || first == second {
            return Err("rapid activation smoke tab identities are not distinct".into());
        }

        let first_start = self
            .browser
            .begin_tab_activation(self.browser_window, first)
            .map_err(|error| format!("failed to begin first rapid activation: {error}"))?;
        self.begin_native_tab_activation(first_start)?;

        let first_frame = self
            .pending_frame
            .current()
            .ok_or_else(|| "first rapid target frame was not dispatched".to_string())?;
        if first_frame.tab() != first {
            return Err(format!(
                "first rapid target frame belongs to tab {} instead of {}",
                first_frame.tab().get(),
                first.get()
            ));
        }
        if self.pending_target_permit.is_some() {
            return Err("first rapid activation unexpectedly remained queued".into());
        }

        let second_start = self
            .browser
            .begin_tab_activation(self.browser_window, second)
            .map_err(|error| format!("failed to begin second rapid activation: {error}"))?;
        self.begin_native_tab_activation(second_start)?;

        if self.pending_frame.current() != Some(first_frame) {
            return Err("second rapid activation replaced the already in-flight B frame".into());
        }
        let queued = self
            .pending_target_permit
            .ok_or_else(|| "second rapid target permit was not queued".to_string())?;
        if queued.tab() != second {
            return Err(format!(
                "queued rapid target permit belongs to tab {} instead of {}",
                queued.tab().get(),
                second.get()
            ));
        }

        let active = self
            .browser
            .window(self.browser_window)
            .and_then(|window| window.active_tab_id());
        if active != Some(second)
            || self.tab != second
            || self.presentation.represented_tab() != second
            || self.presentation.content() != WebContentPresentation::Neutral
            || !self.native_neutral_confirmed()
        {
            return Err(
                "rapid supersession did not leave only C committed over neutral content".into(),
            );
        }

        Ok(())
    }

    fn start_close_tab(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        if !self.worker_ready
            || self.pending_tab_create.is_some()
            || self.pending_surface.is_pending()
            || self.pending_view_close.is_some()
            || self.pending_target_permit.is_some()
            || self.presentation.pending_activation().is_some()
        {
            return Ok(());
        }

        let effect = self
            .browser
            .dispatch_browser_command(self.browser_window, BrowserCommand::CloseTab)
            .map_err(|error| format!("failed to begin browser tab close: {error}"))?;
        let BrowserCommandEffect::TabCloseStarted(start) = effect else {
            return Err("close-tab command returned an unexpected effect".into());
        };

        match start {
            TabCloseStart::Closed(result) => {
                let closed = result.tab().id();
                if closed == self.tab {
                    return Err("active native tab closed without a presentation handoff".into());
                }
                self.recently_closed_tabs.remember(result.tab());
                self.synchronize_session_restore()?;
                self.worker
                    .as_ref()
                    .ok_or_else(|| "render worker is unavailable".to_string())?
                    .close_view(closed)
            }
            TabCloseStart::ActiveWithFallback(close) => {
                if !self.materialized_tabs.contains(&close.fallback_tab()) {
                    return self.start_restored_tab_create(RestoredTabAction::CloseFallback(close));
                }
                self.finish_native_close_fallback(close, false)
            }
            TabCloseStart::ActiveLast(close) => {
                self.enter_native_neutral()?;
                self.presentation
                    .confirm_current_tab_neutral(close.closing_tab())
                    .map_err(|error| {
                        format!("failed to confirm last-tab neutral state: {error}")
                    })?;
                self.browser
                    .commit_last_tab_close_after_neutral(
                        self.browser_window,
                        close,
                        &self.presentation,
                    )
                    .map_err(|error| format!("failed to commit last-tab close: {error}"))?;
                self.shutdown(event_loop);
                Ok(())
            }
        }
    }

    fn finish_native_close_fallback(
        &mut self,
        close: ActiveTabCloseHandoff,
        reload_restored: bool,
    ) -> Result<(), String> {
        let intent = close.activation().intent();
        self.presentation
            .begin_activation(intent)
            .map_err(|error| format!("failed to begin close presentation handoff: {error}"))?;
        self.enter_native_neutral()?;
        self.presentation
            .confirm_neutral(intent.id())
            .map_err(|error| format!("failed to confirm close neutral state: {error}"))?;

        let result = self
            .browser
            .commit_active_tab_close_after_neutral(self.browser_window, close, &self.presentation)
            .map_err(|error| format!("failed to commit active tab close: {error}"))?;
        let committed = result
            .active_tab()
            .ok_or_else(|| "active close lost its fallback tab".to_string())?;
        if committed != close.fallback_tab() {
            return Err(format!(
                "active close committed fallback tab {} instead of {}",
                committed.get(),
                close.fallback_tab().get()
            ));
        }
        self.recently_closed_tabs.remember(result.tab());
        self.synchronize_session_restore()?;

        self.presentation
            .acknowledge_chrome_commit(intent.id(), committed)
            .map_err(|error| format!("failed to acknowledge fallback chrome: {error}"))?;
        let permit = self
            .presentation
            .authorize_target_frame(intent.id(), committed)
            .map_err(|error| format!("failed to authorize fallback frame: {error}"))?;

        self.tab = committed;
        self.pending_view_close = Some(close.closing_tab());
        self.pending_target_permit = Some(permit);
        if reload_restored {
            self.restored_reload_pending = true;
            self.start_restored_reload_if_ready()?;
        }
        self.dispatch_pending_target_frame()
    }

    fn handle_browser_command(&mut self, command: BrowserCommand) -> Result<(), String> {
        match command {
            BrowserCommand::NewTab => self.start_new_tab(),
            BrowserCommand::Back | BrowserCommand::Forward => {
                if self.pending_navigation_cancel.is_some() {
                    return Ok(());
                }
                let tab = self
                    .browser
                    .window(self.browser_window)
                    .and_then(|window| window.active_tab_id())
                    .ok_or_else(|| "browser window has no active tab".to_string())?;
                let effect = self
                    .browser
                    .dispatch_browser_command(self.browser_window, command)
                    .map_err(|error| format!("failed to dispatch navigation command: {error}"))?;
                match effect {
                    BrowserCommandEffect::NavigationStarted(start) => {
                        self.dispatch_navigation_start(tab, start).map(|_| ())
                    }
                    BrowserCommandEffect::Unavailable => Ok(()),
                    _ => Err("navigation command returned an unexpected effect".into()),
                }
            }
            BrowserCommand::ReloadOrStop => self.handle_reload_or_stop(),
            BrowserCommand::CycleTab(direction) => {
                if self.pending_tab_create.is_some() {
                    return Ok(());
                }
                let effect = self
                    .browser
                    .dispatch_browser_command(
                        self.browser_window,
                        BrowserCommand::CycleTab(direction),
                    )
                    .map_err(|error| format!("failed to cycle browser tab: {error}"))?;
                match effect {
                    BrowserCommandEffect::TabActivationStarted(start) => {
                        self.begin_native_tab_activation(start)
                    }
                    BrowserCommandEffect::Unavailable => Ok(()),
                    _ => Err("tab-cycle command returned an unexpected effect".into()),
                }
            }
            BrowserCommand::CloseTab | BrowserCommand::FocusAddressBar => Ok(()),
        }
    }

    fn handle_reload_or_stop(&mut self) -> Result<(), String> {
        if self.pending_navigation_cancel.is_some() {
            return Ok(());
        }
        let tab = self
            .browser
            .window(self.browser_window)
            .and_then(|window| window.active_tab_id())
            .ok_or_else(|| "browser window has no active tab".to_string())?;
        let pending = self
            .browser
            .window(self.browser_window)
            .and_then(|window| window.tab(tab))
            .and_then(|tab| tab.navigation().pending())
            .map(|intent| intent.id());

        if let Some(navigation) = pending {
            let target = self
                .pending_navigation_targets
                .get(&tab)
                .copied()
                .filter(|target| target.navigation == navigation)
                .ok_or_else(|| {
                    format!(
                        "browser navigation {} has no exact native profile owner",
                        navigation.get()
                    )
                })?;
            self.worker
                .as_ref()
                .ok_or_else(|| "render worker is unavailable".to_string())?
                .cancel_navigation(target)?;
            self.pending_navigation_cancel = Some(target);
            return Ok(());
        }

        let effect = self
            .browser
            .dispatch_browser_command(self.browser_window, BrowserCommand::ReloadOrStop)
            .map_err(|error| format!("failed to dispatch reload command: {error}"))?;
        match effect {
            BrowserCommandEffect::NavigationStarted(start) => {
                self.dispatch_navigation_start(tab, start).map(|_| ())
            }
            BrowserCommandEffect::Unavailable => Ok(()),
            _ => Err("reload command returned an unexpected effect".into()),
        }
    }

    fn current_chrome_layout(&self) -> Option<ChromeLayout> {
        let window = self.window.as_ref()?;
        let size = window.inner_size();
        ChromeLayout::new(size.width, size.height, window.scale_factor()).map(|layout| {
            layout.with_library(
                self.library.is_some(),
                self.library
                    .is_some_and(|selection| selection.kind == LibraryKind::Profiles),
            )
        })
    }

    fn library_chrome(&self) -> Result<LibraryChrome, String> {
        let profile = self.active_profile_id()?;
        let window = self
            .browser
            .window(self.browser_window)
            .ok_or_else(|| "browser window is unavailable".to_string())?;
        let runtime = &self.profile_runtime;
        let active = runtime
            .active_profile()
            .ok_or_else(|| "active profile is unavailable".to_string())?;
        let history = runtime
            .active_browsing_history(profile)
            .map_err(|error| error.to_string())?;
        let bookmarks = runtime
            .active_bookmarks(profile)
            .map_err(|error| error.to_string())?;
        let mut library = LibraryChrome::new(
            window,
            self.library,
            (
                history,
                runtime
                    .browsing_history_mutation_revision(profile)
                    .map_err(|error| error.to_string())?,
            ),
            (
                bookmarks,
                runtime
                    .bookmarks_mutation_revision(profile)
                    .map_err(|error| error.to_string())?,
            ),
            ProfileChrome {
                active: active.storage_id(),
                name: active.metadata().display_name().as_str(),
                preference: active.settings().color_scheme(),
                confirm_close_multiple: active.settings().confirm_close_multiple_tabs(),
                entries: &self.profile_catalog,
                revision: self.profile_catalog_revision,
                unavailable: self.profile_unavailable,
                editor: self.library_name_editor.as_ref(),
            },
            &self.library_filter,
        );
        if let Some(prompt) = self.history_clear_prompt.filter(|prompt| {
            let request = prompt.request;
            self.chrome_context() == Some((request.profile, request.tab, request.generation))
                && library.history_clear_request() == Some(request.action)
        }) {
            library.history_clear_confirmation = Some(prompt.id);
        }
        Ok(library)
    }

    fn cancel_history_clear_prompt(&mut self) {
        if self.pending_chrome_action.is_some_and(|pending| {
            matches!(
                pending.action,
                ChromeAction::RequestHistoryClear { .. }
                    | ChromeAction::ConfirmHistoryClear(_)
                    | ChromeAction::CancelHistoryClear(_)
            )
        }) {
            self.pending_chrome_action = None;
        }
        if self.history_clear_prompt.take().is_some() {
            self.redraw_chrome();
        }
    }

    fn history_clear_action_presented(&self, action: ChromeAction) -> bool {
        self.presented_chrome.as_ref().is_some_and(|frame| {
            self.chrome_context() == Some((frame.profile, frame.tab, frame.generation))
                && self.current_chrome_layout() == Some(frame.layout)
                && frame.layout.library_filter
                && frame
                    .buttons
                    .iter()
                    .any(|button| button.enabled && button.action == action)
        })
    }

    fn request_history_clear(&mut self, pending: PendingChromeAction) -> Result<(), String> {
        if self.library_chrome()?.history_clear_request() != Some(pending.action)
            || !self.history_clear_action_presented(pending.action)
        {
            return Ok(());
        }
        let id = self
            .history_clear_sequence
            .checked_add(1)
            .ok_or_else(|| "history clear confirmation identity exhausted".to_string())?;
        self.history_clear_sequence = id;
        self.history_clear_prompt = Some(HistoryClearPrompt {
            id,
            request: pending,
        });
        self.pending_scroll = None;
        self.redraw_chrome();
        Ok(())
    }

    fn finish_history_clear(&mut self, id: u64, confirmed: bool) -> Result<(), String> {
        let Some(prompt) = self.history_clear_prompt.filter(|prompt| prompt.id == id) else {
            return Ok(());
        };
        let action = if confirmed {
            ChromeAction::ConfirmHistoryClear(id)
        } else {
            ChromeAction::CancelHistoryClear(id)
        };
        let valid = self.library_chrome()?.history_clear_confirmation == Some(id)
            && self.history_clear_action_presented(action);
        self.cancel_history_clear_prompt();
        if !valid || !confirmed {
            return Ok(());
        }
        let ChromeAction::RequestHistoryClear { revision, .. } = prompt.request.action else {
            return Err("history clear confirmation lost its request".into());
        };
        if self
            .profile_runtime
            .clear_browsing_history_if_current(prompt.request.profile, revision)
            .map_err(|error| error.to_string())?
        {
            self.library_filter.reset();
            self.library = Some(LibrarySelection::new(LibraryKind::History));
            self.drive_history_save(ProfileHistorySaveUrgency::Normal)?;
        }
        self.redraw_chrome();
        Ok(())
    }

    fn toggle_library(&mut self, kind: LibraryKind) -> Result<(), String> {
        self.library_filter.reset();
        if kind == LibraryKind::Profiles
            && !self.library.is_some_and(|selection| selection.kind == kind)
        {
            self.library = None;
            self.history_clear_prompt = None;
            self.library_name_editor = None;
            self.pending_scroll = None;
            return self.begin_profile_catalog_discovery(true);
        }
        self.profile_catalog.clear();
        self.profile_unavailable = false;
        self.library = if self.library.is_some_and(|selection| selection.kind == kind) {
            None
        } else {
            Some(LibrarySelection::new(kind))
        };
        self.pending_scroll = None;
        self.redraw_chrome();
        Ok(())
    }

    fn focus_library_filter(&mut self, selection: LibrarySelection) -> Result<(), String> {
        if self.library == Some(selection)
            && selection.kind != LibraryKind::Profiles
            && self
                .current_chrome_layout()
                .is_some_and(|layout| layout.library_filter)
        {
            self.library_filter.focus();
            self.pending_scroll = None;
            self.redraw_chrome();
        }
        Ok(())
    }

    fn update_library_filter(&mut self) -> Result<(), String> {
        if let Some(selection) = self.library.as_mut() {
            self.library_filter.apply(selection)?;
            self.redraw_chrome();
        }
        Ok(())
    }

    fn blur_library_filter(&mut self) {
        if self.library_filter.focused {
            self.library_filter.blur();
            self.redraw_chrome();
        }
    }

    fn clear_library_filter(&mut self, selection: LibrarySelection) -> Result<(), String> {
        if self.library == Some(selection)
            && selection.kind != LibraryKind::Profiles
            && self
                .current_chrome_layout()
                .is_some_and(|layout| layout.library_filter)
        {
            self.library_filter.reset();
            self.update_library_filter()?;
        }
        Ok(())
    }

    fn edit_library_name(&mut self, target: LibraryNameTarget) -> Result<(), String> {
        if self.library_name_editor.is_none()
            && self
                .current_chrome_layout()
                .is_some_and(|layout| match target {
                    LibraryNameTarget::Bookmark { .. } => layout.library_filter,
                    _ => layout.profile_management,
                })
            && self.library_chrome()?.allows_library_name(target)
        {
            let editor = if let LibraryNameTarget::Bookmark { id, .. } = target {
                let profile = self.active_profile_id()?;
                let Some(bookmark) = self
                    .profile_runtime
                    .active_bookmarks(profile)
                    .map_err(|error| error.to_string())?
                    .bookmark(id)
                else {
                    return Ok(());
                };
                LibraryNameEditor::for_bookmark(target, bookmark.title().to_owned())
            } else {
                LibraryNameEditor::new(target)
            };
            self.pending_scroll = None;
            self.library_name_editor = Some(editor);
            self.redraw_chrome();
        }
        Ok(())
    }

    fn cancel_library_name(&mut self) {
        if self.library_name_editor.take().is_some() {
            self.redraw_chrome();
        }
    }

    fn submit_library_name(&mut self, target: LibraryNameTarget) -> Result<(), String> {
        let Some(editor) = self.library_name_editor.as_ref() else {
            return Ok(());
        };
        if editor.target != target
            || !editor.is_valid()
            || !self.library_chrome()?.allows_library_name(target)
        {
            return Ok(());
        }
        if let LibraryNameTarget::Bookmark {
            selection,
            id,
            revision,
        } = target
        {
            let profile = self.active_profile_id()?;
            if self.library != Some(selection)
                || self
                    .profile_runtime
                    .bookmarks_mutation_revision(profile)
                    .map_err(|error| error.to_string())?
                    != revision
            {
                return Ok(());
            }
            let Some(bookmark) = self
                .profile_runtime
                .active_bookmarks(profile)
                .map_err(|error| error.to_string())?
                .bookmark(id)
            else {
                return Ok(());
            };
            let title = editor.text().to_owned();
            let changed = title != bookmark.title();
            let location = bookmark.location().to_owned();
            self.library_name_editor = None;
            if changed {
                self.profile_runtime
                    .update_bookmark(profile, id, title, location)
                    .map_err(|error| error.to_string())?;
                self.library = Some(LibrarySelection {
                    page: 0,
                    ..selection
                });
                self.drive_bookmarks_save(ProfileBookmarksSaveUrgency::Normal)?;
            }
            self.redraw_chrome();
            return Ok(());
        }
        let intent = match editor.target {
            LibraryNameTarget::Create { .. } => ProfileMutationIntent::Create(
                ProfileCatalogCreateIntent::new(
                    self.profiles_root.clone(),
                    editor.text().to_owned(),
                )
                .map_err(|error| error.to_string())?,
            ),
            LibraryNameTarget::Rename {
                storage_id,
                generation,
                ..
            } => {
                let Some(entry) = self.profile_catalog.iter().find(|entry| {
                    entry.storage_id() == Some(storage_id)
                        && entry
                            .metadata()
                            .is_some_and(|metadata| metadata.generation() == generation)
                }) else {
                    return Ok(());
                };
                let active = self
                    .profile_runtime
                    .active_profile()
                    .ok_or_else(|| "active profile is unavailable".to_string())?;
                let rename = if active.storage_id() == storage_id {
                    if active.root() != entry.root() || active.metadata().generation() != generation
                    {
                        return Ok(());
                    }
                    ProfileCatalogRenameIntent::for_owned_profile(
                        active.profile_lock(),
                        storage_id,
                        generation,
                        editor.text().to_owned(),
                    )
                } else {
                    if active.root() == entry.root() {
                        return Ok(());
                    }
                    ProfileCatalogRenameIntent::new(
                        entry.root(),
                        storage_id,
                        generation,
                        editor.text().to_owned(),
                    )
                };
                ProfileMutationIntent::Rename(rename.map_err(|error| error.to_string())?)
            }
            LibraryNameTarget::Bookmark { .. } => unreachable!("bookmark edit handled above"),
        };
        if self.pending_profile_mutation.is_some() {
            return Err("profile mutation already pending".into());
        }
        self.library_name_editor = None;
        self.pending_scroll = None;
        self.pending_profile_mutation = Some(PendingProfileMutation {
            intent,
            submitted: false,
        });
        self.drive_profile_mutation()
    }

    fn select_catalog_profile(
        &mut self,
        action: ChromeAction,
        storage_id: ProfileStorageId,
    ) -> Result<(), String> {
        if !self.library_chrome()?.allows_profile_selection(action) {
            return Ok(());
        }
        let Some(root) = self
            .profile_catalog
            .iter()
            .find(|entry| entry.storage_id() == Some(storage_id))
            .map(|entry| entry.root().to_owned())
        else {
            return Ok(());
        };
        self.library_filter.reset();
        self.library = None;
        self.history_clear_prompt = None;
        self.library_name_editor = None;
        self.profile_catalog.clear();
        self.pending_scroll = None;
        self.begin_catalog_profile_selection(root, storage_id)
    }

    fn change_library_page(
        &mut self,
        selection: LibrarySelection,
        forward: bool,
    ) -> Result<(), String> {
        if self.library != Some(selection) {
            return Ok(());
        }
        let library = self.library_chrome()?;
        let page = if forward && library.can_next {
            selection.page.saturating_add(1)
        } else if !forward && library.can_previous {
            selection.page.saturating_sub(1)
        } else {
            return Ok(());
        };
        self.library = Some(LibrarySelection { page, ..selection });
        self.redraw_chrome();
        Ok(())
    }

    fn open_library_item(
        &mut self,
        profile: ProfileId,
        selection: LibrarySelection,
        id: LibraryEntryId,
        revision: u64,
        in_new_tab: bool,
    ) -> Result<(), String> {
        if self.library != Some(selection) || self.active_profile_id()? != profile {
            return Ok(());
        }
        let action = ChromeAction::OpenLibraryItem {
            selection,
            id,
            revision,
        };
        let Some(location) = self.library_chrome()?.resolve(action) else {
            return Ok(());
        };
        if in_new_tab && !self.native_tab_capacity_available() {
            return Ok(());
        }
        self.library_filter.reset();
        self.library = None;
        self.history_clear_prompt = None;
        self.library_name_editor = None;
        self.pending_scroll = None;
        if in_new_tab {
            return self.start_new_tab_with_location(true, Some(location));
        }
        let start = self
            .browser
            .begin_navigation(self.browser_window, self.tab, location)
            .map_err(|error| error.to_string())?;
        self.dispatch_navigation_start(self.tab, start).map(|_| ())
    }

    fn remove_library_item(
        &mut self,
        profile: ProfileId,
        selection: LibrarySelection,
        id: LibraryEntryId,
        revision: u64,
    ) -> Result<(), String> {
        if self.library != Some(selection) || self.active_profile_id()? != profile {
            return Ok(());
        }
        let action = ChromeAction::RemoveLibraryItem {
            selection,
            id,
            revision,
        };
        if !self.library_chrome()?.allows_removal(action) {
            return Ok(());
        }
        match (selection.kind, id) {
            (LibraryKind::History, LibraryEntryId::Visit(id)) => {
                self.profile_runtime
                    .active_browsing_history_mut(profile)
                    .map_err(|error| error.to_string())?
                    .remove_visit(id)
                    .ok_or_else(|| "validated history entry is missing".to_string())?;
                self.drive_history_save(ProfileHistorySaveUrgency::Normal)?;
            }
            (LibraryKind::Bookmarks, LibraryEntryId::Bookmark(id)) => {
                self.profile_runtime
                    .remove_bookmark(profile, id)
                    .map_err(|error| error.to_string())?
                    .ok_or_else(|| "validated bookmark is missing".to_string())?;
                self.drive_bookmarks_save(ProfileBookmarksSaveUrgency::Normal)?;
            }
            _ => return Ok(()),
        }
        if selection.page > 0 && !self.library_chrome()?.has_entries() {
            self.library = Some(LibrarySelection {
                page: selection.page - 1,
                ..selection
            });
        }
        self.redraw_chrome();
        Ok(())
    }

    fn chrome_context(&self) -> Option<(ProfileId, TabId, PresentationGeneration)> {
        if self.shutdown_requested
            || !self.worker_ready
            || self.startup_navigation.is_some()
            || self.profile_transition_in_progress()
            || self.pending_tab_create.is_some()
            || self.pending_surface.is_pending()
            || self.pending_view_close.is_some()
            || self.pending_target_permit.is_some()
            || self.pending_navigation_cancel.is_some()
            || self.pending_navigation_dispatch.is_some()
            || self.pending_link.is_some()
            || self.presentation.pending_activation().is_some()
            || self.presentation.content() != WebContentPresentation::Tab(self.tab)
            || self.window.as_ref().and_then(|window| window.is_visible()) != Some(true)
            || !self.materialized_tabs.contains(&self.tab)
            || self.browser.window(self.browser_window)?.active_tab_id() != Some(self.tab)
        {
            return None;
        }
        Some((
            self.active_profile_id().ok()?,
            self.tab,
            self.presentation.generation(),
        ))
    }

    fn redraw_chrome(&mut self) {
        self.needs_redraw = true;
        self.request_redraw();
    }

    fn focus_address_bar(&mut self) -> Result<(), String> {
        if self.chrome_context().is_none() {
            return Ok(());
        }
        self.library_filter.blur();
        self.pending_scroll = None;
        let tab = self
            .browser
            .begin_address_bar_edit(self.browser_window)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "address edit has no active tab".to_string())?;
        if tab != self.tab {
            return Err("address edit targets an inactive presentation".into());
        }
        let length = self
            .browser
            .window(self.browser_window)
            .ok_or_else(|| "browser window is unavailable".to_string())?
            .address_bar_text()
            .len();
        self.address_cursor = Some(AddressCursor::new(tab, length));
        self.redraw_chrome();
        Ok(())
    }

    fn cancel_address_edit(&mut self) -> Result<(), String> {
        if self
            .pending_chrome_action
            .is_some_and(|pending| pending.action == ChromeAction::SubmitAddress)
        {
            self.pending_chrome_action = None;
        }
        self.address_cursor = None;
        if self.browser.window(self.browser_window).is_some()
            && self
                .browser
                .cancel_address_bar_edit(self.browser_window)
                .map_err(|error| error.to_string())?
        {
            self.redraw_chrome();
        }
        Ok(())
    }

    fn current_address_edit(&self) -> Option<&str> {
        let cursor = self.address_cursor?;
        let window = self.browser.window(self.browser_window)?;
        let edit = window.address_bar().edit()?;
        (cursor.tab == self.tab
            && edit.tab() == self.tab
            && window.active_tab_id() == Some(self.tab))
        .then_some(edit.text())
    }

    fn insert_address_text(&mut self, input: &str) -> Result<bool, String> {
        let Some(mut text) = self.current_address_edit().map(str::to_owned) else {
            return Ok(false);
        };
        let cursor = self.address_cursor.as_mut().expect("current address edit");
        if !cursor.insert(&mut text, input) {
            return Ok(false);
        }
        self.browser
            .set_address_bar_text(self.browser_window, text)
            .map_err(|error| error.to_string())?;
        self.redraw_chrome();
        Ok(true)
    }

    fn edit_address_key(&mut self, key: AddressKey) -> Result<(), String> {
        let Some(mut text) = self.current_address_edit().map(str::to_owned) else {
            return Ok(());
        };
        self.address_cursor
            .as_mut()
            .expect("current address edit")
            .key(&mut text, key);
        self.browser
            .set_address_bar_text(self.browser_window, text)
            .map_err(|error| error.to_string())?;
        self.redraw_chrome();
        Ok(())
    }

    fn submit_address_navigation(&mut self) -> Result<Option<NavigationId>, String> {
        if self.chrome_context().is_none() || self.pending_frame.is_pending() {
            return Ok(None);
        }
        let Some(text) = self.current_address_edit() else {
            return Ok(None);
        };
        let location = match crate::validate_address_location(text) {
            Ok(location) => location,
            Err(_) => {
                self.address_cursor
                    .as_mut()
                    .expect("current address edit")
                    .invalid = true;
                self.redraw_chrome();
                return Ok(None);
            }
        };
        let submission = self
            .browser
            .submit_address_bar_edit(self.browser_window)
            .map_err(|error| error.to_string())?;
        self.address_cursor = None;
        if submission.tab() != self.tab {
            return Err("address submission targets an inactive presentation".into());
        }
        let start = self
            .browser
            .begin_navigation(self.browser_window, self.tab, location)
            .map_err(|error| error.to_string())?;
        self.dispatch_navigation_start(self.tab, start).map(Some)
    }

    fn current_reload_action(&self) -> Option<ChromeAction> {
        let controls = self
            .browser
            .window(self.browser_window)?
            .chrome_snapshot()?
            .navigation_controls();
        match controls.reload() {
            crate::ReloadControl::Reload => Some(ChromeAction::Reload),
            crate::ReloadControl::Stop => Some(ChromeAction::Stop),
            crate::ReloadControl::Unavailable => None,
        }
    }

    fn queue_chrome_action(
        &mut self,
        event_loop: &ActiveEventLoop,
        action: ChromeAction,
    ) -> Result<(), String> {
        if self.close_window_prompt.is_some()
            || matches!(
                action,
                ChromeAction::ConfirmWindowClose(_) | ChromeAction::CancelWindowClose(_)
            )
        {
            return self.handle_window_close_action(event_loop, action);
        }
        let Some((profile, tab, generation)) = self.chrome_context() else {
            return Ok(());
        };
        if self.pending_chrome_action.is_some()
            || self
                .library_name_editor
                .as_ref()
                .is_some_and(|editor| !editor.accepts(action))
        {
            return Ok(());
        }
        if !matches!(
            action,
            ChromeAction::ConfirmHistoryClear(_) | ChromeAction::CancelHistoryClear(_)
        ) {
            self.cancel_history_clear_prompt();
        }
        if action == ChromeAction::FocusAddress {
            return self.focus_address_bar();
        }
        let pending = PendingChromeAction {
            profile,
            tab,
            generation,
            action,
            document: self.presented_document,
            open_library_in_new_tab: matches!(action, ChromeAction::OpenLibraryItem { .. })
                && self.modifiers == ModifiersState::CONTROL,
        };
        if self.pending_frame.is_pending() {
            self.pending_chrome_action = Some(pending);
            return Ok(());
        }
        self.execute_chrome_action(event_loop, pending)
    }

    fn drive_pending_chrome_action(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        if self.pending_frame.is_pending() {
            return Ok(());
        }
        if let Some(pending) = self.pending_chrome_action.take() {
            self.execute_chrome_action(event_loop, pending)?;
            if self.needs_redraw {
                self.request_redraw();
            }
        }
        Ok(())
    }

    fn execute_chrome_action(
        &mut self,
        event_loop: &ActiveEventLoop,
        pending: PendingChromeAction,
    ) -> Result<(), String> {
        if self.close_window_prompt.is_some()
            || self.chrome_context() != Some((pending.profile, pending.tab, pending.generation))
        {
            return Ok(());
        }
        let action = pending.action;
        if !matches!(action, ChromeAction::FocusLibraryFilter(_)) {
            self.blur_library_filter();
        }
        if self
            .library_name_editor
            .as_ref()
            .is_some_and(|editor| !editor.accepts(action))
        {
            return Ok(());
        }
        if action == ChromeAction::SubmitAddress {
            return self.submit_address_navigation().map(|_| ());
        }
        if action == ChromeAction::FocusAddress {
            return self.focus_address_bar();
        }
        if !matches!(action, ChromeAction::MoveTab(_)) {
            self.cancel_address_edit()?;
        }
        match action {
            ChromeAction::SelectTab(tab) => {
                if tab == self.tab {
                    return Ok(());
                }
                let start = self
                    .browser
                    .begin_tab_activation(self.browser_window, tab)
                    .map_err(|error| error.to_string())?;
                self.begin_native_tab_activation(start)
            }
            ChromeAction::PreviousTab => {
                self.handle_browser_command(BrowserCommand::CycleTab(TabCycleDirection::Previous))
            }
            ChromeAction::NextTab => {
                self.handle_browser_command(BrowserCommand::CycleTab(TabCycleDirection::Next))
            }
            ChromeAction::MoveTab(direction) => {
                if self
                    .browser
                    .move_tab_adjacent(self.browser_window, pending.tab, direction)
                    .map_err(|error| error.to_string())?
                {
                    self.synchronize_session_restore()?;
                    self.redraw_chrome();
                }
                Ok(())
            }
            ChromeAction::NewTab => self.start_new_tab(),
            ChromeAction::CloseTab => self.start_close_tab(event_loop),
            ChromeAction::ReopenClosedTab => self.start_reopen_closed_tab(),
            ChromeAction::ConfirmWindowClose(_) | ChromeAction::CancelWindowClose(_) => Ok(()),
            ChromeAction::ToggleCloseConfirmation(expected) => {
                if self
                    .library
                    .is_some_and(|selection| selection.kind == LibraryKind::Profiles)
                    && self
                        .current_chrome_layout()
                        .is_some_and(|layout| layout.profile_management)
                    && self
                        .profile_runtime
                        .active_profile()
                        .is_some_and(|profile| {
                            profile.settings().confirm_close_multiple_tabs() == expected
                        })
                {
                    self.profile_runtime
                        .active_settings_mut(pending.profile)
                        .map_err(|error| error.to_string())?
                        .set_confirm_close_multiple_tabs(!expected)
                        .map_err(|error| error.to_string())?;
                    self.drive_settings_save(ProfileSettingsSaveUrgency::Normal)?;
                    self.redraw_chrome();
                }
                Ok(())
            }
            ChromeAction::Back => self.handle_browser_command(BrowserCommand::Back),
            ChromeAction::Forward => self.handle_browser_command(BrowserCommand::Forward),
            ChromeAction::Home => {
                if self
                    .browser
                    .window(self.browser_window)
                    .is_some_and(home_available)
                {
                    let start = self
                        .browser
                        .begin_navigation(self.browser_window, pending.tab, START_LOCATION)
                        .map_err(|error| error.to_string())?;
                    self.dispatch_navigation_start(pending.tab, start)?;
                }
                Ok(())
            }
            ChromeAction::Reload | ChromeAction::Stop => {
                if self.current_reload_action() == Some(action) {
                    self.handle_reload_or_stop()?;
                }
                Ok(())
            }
            ChromeAction::ToggleLibrary(kind) => self.toggle_library(kind),
            ChromeAction::FocusLibraryFilter(selection) => self.focus_library_filter(selection),
            ChromeAction::ClearLibraryFilter(selection) => self.clear_library_filter(selection),
            ChromeAction::RequestHistoryClear { .. } => self.request_history_clear(pending),
            ChromeAction::ConfirmHistoryClear(id) => self.finish_history_clear(id, true),
            ChromeAction::CancelHistoryClear(id) => self.finish_history_clear(id, false),
            ChromeAction::SelectProfile { storage_id, .. } => {
                self.select_catalog_profile(action, storage_id)
            }
            ChromeAction::EditLibraryName(target) => self.edit_library_name(target),
            ChromeAction::SubmitLibraryName(target) => self.submit_library_name(target),
            ChromeAction::CancelLibraryName(target) => {
                if self
                    .library_name_editor
                    .as_ref()
                    .is_some_and(|editor| editor.target == target)
                {
                    self.cancel_library_name();
                }
                Ok(())
            }
            ChromeAction::CycleColorScheme(expected) => {
                if self.active_color_scheme_preference()? == expected {
                    self.cycle_active_color_scheme_preference()?;
                    self.redraw_chrome();
                }
                Ok(())
            }
            ChromeAction::LibraryPage { selection, forward } => {
                self.change_library_page(selection, forward)
            }
            ChromeAction::OpenLibraryItem {
                selection,
                id,
                revision,
            } => self.open_library_item(
                pending.profile,
                selection,
                id,
                revision,
                pending.open_library_in_new_tab,
            ),
            ChromeAction::RemoveLibraryItem {
                selection,
                id,
                revision,
            } => self.remove_library_item(pending.profile, selection, id, revision),
            ChromeAction::ToggleBookmark(expected) => {
                if pending.document.is_some()
                    && pending.document == self.presented_document
                    && !self.pending_navigation_targets.contains_key(&self.tab)
                    && self.library_chrome()?.bookmarked == Some(expected)
                {
                    self.toggle_active_committed_bookmark()?;
                    self.redraw_chrome();
                }
                Ok(())
            }
            ChromeAction::FocusAddress | ChromeAction::SubmitAddress => Ok(()),
        }
    }

    fn handle_chrome_click(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let Some((x, y)) = self.cursor_position else {
            return Ok(());
        };
        let Some(frame) = &self.presented_chrome else {
            return Ok(());
        };
        if self.chrome_context() != Some((frame.profile, frame.tab, frame.generation))
            || self.current_chrome_layout() != Some(frame.layout)
        {
            return Ok(());
        }
        if let Some(action) = frame.hit(x, y) {
            let current_edit = self.current_address_edit();
            if let (ChromeAction::FocusAddress, Some(text)) = (action, current_edit) {
                if self.pending_chrome_action.is_some()
                    || self.library_name_editor.is_some()
                    || self.close_window_prompt.is_some()
                {
                    return Ok(());
                }
                let mut cursor = self.address_cursor.expect("current address edit");
                let extend = self.modifiers.shift_key();
                if frame.place_address_caret(&mut cursor, text, x, y, extend) {
                    self.address_cursor = Some(cursor);
                    self.redraw_chrome();
                }
                return Ok(());
            }
            self.queue_chrome_action(event_loop, action)?;
        } else if y >= f64::from(frame.layout.header_height()) {
            self.cancel_history_clear_prompt();
            self.blur_library_filter();
            self.cancel_address_edit()?;
        }
        Ok(())
    }

    fn link_context_is_current(&self, click: LinkClick) -> bool {
        let context = click.context;
        !self.pending_frame.is_pending()
            && self.pending_scroll.is_none()
            && self.pending_chrome_action.is_none()
            && self.address_cursor.is_none()
            && self.library_name_editor.is_none()
            && !self.library_filter.focused
            && self.history_clear_prompt.is_none()
            && self.close_window_prompt.is_none()
            && self.modifiers.is_empty()
            && !self.pending_navigation_targets.contains_key(&self.tab)
            && self.chrome_context()
                == Some((context.profile, context.document.tab(), context.generation))
            && self.current_chrome_layout() == Some(context.layout)
            && self.presented_document == Some(context.document)
            && self
                .presented_chrome
                .as_ref()
                .is_some_and(|frame| context.matches(frame))
            && click.x < context.layout.width
            && click.y < context.layout.content_height()
    }

    fn link_click_at_cursor(&self) -> Option<LinkClick> {
        let (x, y) = self.cursor_position?;
        let frame = self.presented_chrome.as_ref()?;
        let document = self.presented_document?;
        if !frame.layout.contains_content(x, y) {
            return None;
        }
        let click = LinkClick {
            context: ScrollContext {
                profile: frame.profile,
                generation: frame.generation,
                layout: frame.layout,
                document,
            },
            x: x as u32,
            y: (y - f64::from(frame.layout.header_height())) as u32,
        };
        self.link_context_is_current(click).then_some(click)
    }

    fn handle_primary_press(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        self.link_press = self.link_click_at_cursor();
        if self.link_press.is_none() {
            self.handle_chrome_click(event_loop)?;
        }
        Ok(())
    }

    fn handle_primary_release(&mut self) -> Result<bool, String> {
        let Some(click) = self.link_press.take() else {
            return Ok(false);
        };
        if self.link_click_at_cursor() != Some(click) {
            return Ok(false);
        }
        self.worker
            .as_ref()
            .ok_or_else(|| "render worker is unavailable".to_string())?
            .send(WorkerCommand::PrepareLink { click })?;
        self.pending_link = Some(click);
        self.link_cancelled = false;
        Ok(true)
    }

    fn cancel_link_input(&mut self) {
        self.link_press = None;
        self.link_cancelled = true;
    }

    fn finish_link_preparation(
        &mut self,
        click: LinkClick,
        result: Result<Option<PreparedLinkNavigation>, String>,
    ) -> Result<(), String> {
        if self.shutdown_requested {
            return Ok(());
        }
        if self.pending_link.take() != Some(click) {
            return Err("link preparation completed outside its pending presentation".into());
        }
        let Some(prepared) = result? else {
            if self.link_smoke_source.is_some()
                && self.run_mode == RunMode::ExitAfterRealHttpNavigation
            {
                return Err("native link smoke did not resolve the painted link".into());
            }
            if self.needs_redraw {
                self.request_redraw();
            }
            return Ok(());
        };
        if self.link_cancelled || !self.link_context_is_current(click) {
            self.worker
                .as_ref()
                .ok_or_else(|| "render worker is unavailable".to_string())?
                .send(WorkerCommand::DiscardLink { click, prepared })?;
            self.pending_link = Some(click);
            return Ok(());
        }
        let location = prepared.location().to_owned();
        if self.run_mode == RunMode::ExitAfterRealHttpNavigation {
            let expected = self
                .http_smoke_location
                .as_deref()
                .and_then(|location| location.strip_suffix("/zorya-http-smoke"))
                .map(|origin| format!("{origin}/zorya-link-target"));
            if expected.as_deref() != Some(location.as_str()) {
                return Err("native link smoke resolved an unexpected location".into());
            }
            self.http_smoke_location = location
                .strip_suffix("/zorya-link-target")
                .map(|origin| format!("{origin}/zorya-link-final"));
            self.http_smoke_committed = false;
            self.http_smoke_frame = None;
        }
        let start = self
            .browser
            .begin_navigation(self.browser_window, self.tab, location)
            .map_err(|error| error.to_string())?;
        let navigation =
            self.dispatch_navigation_start_with_link(self.tab, start, Some((click, prepared)))?;
        if self.run_mode == RunMode::ExitAfterRealHttpNavigation {
            self.startup_navigation = Some(navigation);
        }
        Ok(())
    }

    fn queue_web_scroll(&mut self, delta_y: f32) -> bool {
        if !delta_y.is_finite()
            || delta_y == 0.0
            || self.address_cursor.is_some()
            || self.library_name_editor.is_some()
            || self.library_filter.focused
            || self.close_window_prompt.is_some()
            || self.pending_chrome_action.is_some()
            || self.pending_navigation_targets.contains_key(&self.tab)
            || !self.modifiers.is_empty()
        {
            return false;
        }
        let Some((x, y)) = self.cursor_position else {
            return false;
        };
        let Some(frame) = &self.presented_chrome else {
            return false;
        };
        let Some(document) = self.presented_document else {
            return false;
        };
        let context = ScrollContext {
            profile: frame.profile,
            generation: frame.generation,
            layout: frame.layout,
            document,
        };
        if !context.matches(frame)
            || self.chrome_context() != Some((frame.profile, frame.tab, frame.generation))
            || self.current_chrome_layout() != Some(frame.layout)
            || !frame.layout.contains_content(x, y)
        {
            return false;
        }
        let previous = self
            .pending_scroll
            .filter(|pending| pending.context == context)
            .map_or(0.0, |pending| pending.delta_y);
        self.pending_scroll = Some(PendingScroll {
            context,
            delta_y: (previous + delta_y.clamp(-MAX_ROOT_SCROLL_DELTA, MAX_ROOT_SCROLL_DELTA))
                .clamp(-MAX_ROOT_SCROLL_DELTA, MAX_ROOT_SCROLL_DELTA),
        });
        self.redraw_chrome();
        true
    }

    fn handle_web_wheel(&mut self, delta: MouseScrollDelta) {
        let scale = self
            .window
            .as_ref()
            .map_or(1.0, |window| window.scale_factor());
        let pixels = match delta {
            MouseScrollDelta::LineDelta(_, y) => -f64::from(y) * 40.0 * scale,
            MouseScrollDelta::PixelDelta(position) => -position.y,
        };
        if pixels.is_finite() {
            self.queue_web_scroll(pixels.clamp(
                -f64::from(MAX_ROOT_SCROLL_DELTA),
                f64::from(MAX_ROOT_SCROLL_DELTA),
            ) as f32);
        }
    }

    fn click_library_smoke_button(
        &mut self,
        event_loop: &ActiveEventLoop,
        action: ChromeAction,
    ) -> Result<(), String> {
        let frame = self
            .presented_chrome
            .as_ref()
            .ok_or_else(|| "library smoke has no presented chrome".to_string())?;
        let button = frame
            .buttons
            .iter()
            .find(|button| button.enabled && button.action == action)
            .ok_or_else(|| "library smoke button is not available".to_string())?;
        self.cursor_position = Some((
            f64::from((button.rect.x + 5) * frame.layout.scale),
            f64::from((button.rect.y + 5) * frame.layout.scale),
        ));
        self.handle_chrome_click(event_loop)
    }

    fn start_library_smoke(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        self.scroll_smoke_pending = false;
        self.click_library_smoke_button(event_loop, ChromeAction::ToggleBookmark(false))?;
        if self.library_chrome()?.bookmarked != Some(true) {
            return Err("library smoke did not save the committed page".into());
        }
        let profile = self.active_profile_id()?;
        if !self
            .profile_runtime
            .active_bookmarks(profile)
            .map_err(|error| error.to_string())?
            .bookmarks()
            .iter()
            .any(|bookmark| {
                Some(bookmark.location()) == self.http_smoke_location.as_deref()
                    && bookmark.title() == "HTTP target"
            })
        {
            return Err("library smoke did not save the committed page title".into());
        }
        self.click_library_smoke_button(
            event_loop,
            ChromeAction::ToggleLibrary(LibraryKind::Bookmarks),
        )?;
        self.library_smoke_stage = Some(LibrarySmokeStage::Bookmarks);
        self.start_frame()
    }

    fn drive_library_smoke(
        &mut self,
        event_loop: &ActiveEventLoop,
        target: AsyncTarget,
        stage: LibrarySmokeStage,
    ) -> Result<(), String> {
        match stage {
            LibrarySmokeStage::Bookmarks
            | LibrarySmokeStage::BookmarkFilterMissing
            | LibrarySmokeStage::BookmarkFilterCleared => {
                let selection = self
                    .library
                    .filter(|selection| selection.kind == LibraryKind::Bookmarks)
                    .ok_or_else(|| "filter smoke has no bookmarks selection".to_string())?;
                let has_entries = self.library_chrome()?.has_entries();
                if matches!(stage, LibrarySmokeStage::BookmarkFilterMissing) {
                    if has_entries
                        || self.presented_chrome.as_ref().is_none_or(|frame| {
                            frame.buttons.iter().any(|button| {
                                matches!(button.action, ChromeAction::OpenLibraryItem { .. })
                            })
                        })
                    {
                        return Err("filter smoke presented unexpected bookmark matches".into());
                    }
                    self.click_library_smoke_button(
                        event_loop,
                        ChromeAction::ClearLibraryFilter(selection),
                    )?;
                    if !self.library_filter.text().is_empty() {
                        return Err("filter smoke did not clear the query".into());
                    }
                    self.library_smoke_stage = Some(LibrarySmokeStage::BookmarkFilterCleared);
                } else {
                    if !has_entries {
                        return Err("filter smoke lost the saved fixture".into());
                    }
                    self.click_library_smoke_button(
                        event_loop,
                        ChromeAction::FocusLibraryFilter(selection),
                    )?;
                    let missing = matches!(stage, LibrarySmokeStage::Bookmarks);
                    let query = if missing {
                        "zorya-smoke-no-match"
                    } else {
                        "http://"
                    };
                    if !self.library_filter.focused || !self.library_filter.insert(query) {
                        return Err("filter smoke could not enter a query".into());
                    }
                    self.update_library_filter()?;
                    self.library_smoke_stage = Some(if missing {
                        LibrarySmokeStage::BookmarkFilterMissing
                    } else {
                        LibrarySmokeStage::BookmarksFiltered
                    });
                }
                self.start_frame()
            }
            LibrarySmokeStage::BookmarksFiltered => {
                let profile = self.active_profile_id()?;
                let expected = self
                    .http_smoke_location
                    .as_deref()
                    .ok_or_else(|| "bookmark name smoke has no fixture URL".to_string())?;
                let runtime = &self.profile_runtime;
                let id = runtime
                    .active_bookmarks(profile)
                    .map_err(|error| error.to_string())?
                    .bookmarks()
                    .iter()
                    .find(|bookmark| bookmark.location() == expected)
                    .ok_or_else(|| "bookmark name smoke lost its fixture".to_string())?
                    .id();
                let selection = self
                    .library
                    .filter(|selection| selection.kind == LibraryKind::Bookmarks)
                    .ok_or_else(|| "bookmark name smoke lost its selection".to_string())?;
                let target = LibraryNameTarget::Bookmark {
                    selection,
                    id,
                    revision: runtime
                        .bookmarks_mutation_revision(profile)
                        .map_err(|error| error.to_string())?,
                };
                self.click_library_smoke_button(event_loop, ChromeAction::EditLibraryName(target))?;
                self.library_smoke_stage = Some(LibrarySmokeStage::BookmarkNameEdit(target));
                self.start_frame()
            }
            LibrarySmokeStage::BookmarkNameEdit(target) => {
                let editor = self
                    .library_name_editor
                    .as_mut()
                    .filter(|editor| editor.target == target)
                    .ok_or_else(|| "bookmark name smoke lost its editor".to_string())?;
                if editor.text() != "HTTP target" || !editor.insert("Fixture title") {
                    return Err("bookmark name smoke could not edit the fixture".into());
                }
                self.redraw_chrome();
                self.library_smoke_stage = Some(LibrarySmokeStage::BookmarkNameSave(target));
                self.start_frame()
            }
            LibrarySmokeStage::BookmarkNameSave(target) => {
                self.click_library_smoke_button(
                    event_loop,
                    ChromeAction::SubmitLibraryName(target),
                )?;
                self.library_smoke_stage = Some(LibrarySmokeStage::BookmarkNamed(target));
                self.start_frame()
            }
            LibrarySmokeStage::BookmarkNamed(target) => {
                let LibraryNameTarget::Bookmark { id, revision, .. } = target else {
                    return Err("bookmark name smoke has a wrong target".into());
                };
                let profile = self.active_profile_id()?;
                let runtime = &self.profile_runtime;
                if self.library_name_editor.is_some()
                    || runtime
                        .bookmarks_mutation_revision(profile)
                        .map_err(|error| error.to_string())?
                        != revision + 1
                    || !runtime
                        .active_bookmarks(profile)
                        .map_err(|error| error.to_string())?
                        .bookmark(id)
                        .is_some_and(|bookmark| {
                            bookmark.title() == "Fixture title"
                                && Some(bookmark.location()) == self.http_smoke_location.as_deref()
                        })
                {
                    return Err("bookmark name smoke changed the wrong record or URL".into());
                }
                let selection = self
                    .library
                    .ok_or_else(|| "bookmark name smoke lost its library".to_string())?;
                self.click_library_smoke_button(
                    event_loop,
                    ChromeAction::FocusLibraryFilter(selection),
                )?;
                if !self.library_filter.focused || !self.library_filter.insert("Fixture title") {
                    return Err("bookmark name smoke could not search by name".into());
                }
                self.update_library_filter()?;
                self.library_smoke_stage = Some(LibrarySmokeStage::BookmarkTitleFiltered);
                self.start_frame()
            }
            LibrarySmokeStage::BookmarkTitleFiltered
            | LibrarySmokeStage::History
            | LibrarySmokeStage::RemoveHistory
            | LibrarySmokeStage::RemoveBookmark => {
                let profile = self.active_profile_id()?;
                let expected = self
                    .http_smoke_location
                    .as_deref()
                    .ok_or_else(|| "library smoke has no fixture URL".to_string())?;
                let runtime = &self.profile_runtime;
                let (kind, id, revision) = match stage {
                    LibrarySmokeStage::BookmarkTitleFiltered
                    | LibrarySmokeStage::RemoveBookmark => {
                        let bookmark = runtime
                            .active_bookmarks(profile)
                            .map_err(|error| error.to_string())?
                            .bookmarks()
                            .iter()
                            .find(|bookmark| bookmark.location() == expected)
                            .ok_or_else(|| {
                                "library smoke could not find saved fixture".to_string()
                            })?;
                        (
                            LibraryKind::Bookmarks,
                            LibraryEntryId::Bookmark(bookmark.id()),
                            runtime
                                .bookmarks_mutation_revision(profile)
                                .map_err(|error| error.to_string())?,
                        )
                    }
                    LibrarySmokeStage::History | LibrarySmokeStage::RemoveHistory => {
                        let visit = runtime
                            .active_browsing_history(profile)
                            .map_err(|error| error.to_string())?
                            .visits()
                            .last()
                            .filter(|visit| visit.location() == expected)
                            .ok_or_else(|| {
                                "library smoke could not find recent fixture visit".to_string()
                            })?;
                        (
                            LibraryKind::History,
                            LibraryEntryId::Visit(visit.id()),
                            runtime
                                .browsing_history_mutation_revision(profile)
                                .map_err(|error| error.to_string())?,
                        )
                    }
                    _ => unreachable!("library selection stage"),
                };
                let document = self
                    .presented_document
                    .ok_or_else(|| "library smoke has no presented document".to_string())?;
                if matches!(
                    stage,
                    LibrarySmokeStage::RemoveHistory | LibrarySmokeStage::RemoveBookmark
                ) {
                    let selection = LibrarySelection::new(kind);
                    self.click_library_smoke_button(
                        event_loop,
                        ChromeAction::RemoveLibraryItem {
                            selection,
                            id,
                            revision,
                        },
                    )?;
                    self.remove_library_item(profile, selection, id, revision)?;
                    let runtime = &self.profile_runtime;
                    let (removed, actual_revision) = match id {
                        LibraryEntryId::Visit(id) => (
                            !runtime
                                .active_browsing_history(profile)
                                .map_err(|error| error.to_string())?
                                .visits()
                                .iter()
                                .any(|visit| visit.id() == id),
                            runtime
                                .browsing_history_mutation_revision(profile)
                                .map_err(|error| error.to_string())?,
                        ),
                        LibraryEntryId::Bookmark(id) => (
                            runtime
                                .active_bookmarks(profile)
                                .map_err(|error| error.to_string())?
                                .bookmark(id)
                                .is_none(),
                            runtime
                                .bookmarks_mutation_revision(profile)
                                .map_err(|error| error.to_string())?,
                        ),
                    };
                    if !removed
                        || revision.checked_add(1) != Some(actual_revision)
                        || self.presented_document != Some(document)
                    {
                        return Err("library removal smoke lost exact entry ownership".into());
                    }
                    if matches!(stage, LibrarySmokeStage::RemoveHistory) {
                        self.click_library_smoke_button(
                            event_loop,
                            ChromeAction::ToggleLibrary(LibraryKind::Bookmarks),
                        )?;
                        self.library_smoke_stage = Some(LibrarySmokeStage::RemoveBookmark);
                        return self.start_frame();
                    }
                    if self.library_chrome()?.bookmarked != Some(false) {
                        return Err("library smoke did not remove the bookmark".into());
                    }
                    self.click_library_smoke_button(event_loop, ChromeAction::Home)?;
                    if !self.pending_navigation_targets.contains_key(&self.tab) {
                        return Err("home smoke did not dispatch local navigation".into());
                    }
                    self.library_smoke_stage = Some(LibrarySmokeStage::Home);
                    return Ok(());
                }
                let selection = self
                    .library
                    .filter(|selection| selection.kind == kind && selection.page == 0)
                    .ok_or_else(|| "library smoke lost its selection".to_string())?;
                let source = self.tab;
                let open_in_new_tab = kind == LibraryKind::Bookmarks;
                if open_in_new_tab {
                    self.modifiers = ModifiersState::CONTROL;
                }
                let result = self.click_library_smoke_button(
                    event_loop,
                    ChromeAction::OpenLibraryItem {
                        selection,
                        id,
                        revision,
                    },
                );
                if open_in_new_tab {
                    self.modifiers = ModifiersState::empty();
                }
                result?;
                if !self.library_filter.text().is_empty() || self.library_filter.focused {
                    return Err("library navigation did not discard the filter".into());
                }
                if open_in_new_tab {
                    if self.pending_tab_create.is_none() || self.tab != source {
                        return Err("library smoke did not request a fresh tab".into());
                    }
                    self.library_smoke_stage = Some(LibrarySmokeStage::BookmarkNewTab {
                        source,
                        previous: document,
                    });
                    return Ok(());
                }
                let navigation = self
                    .pending_navigation_targets
                    .get(&self.tab)
                    .ok_or_else(|| "library smoke did not dispatch navigation".to_string())?
                    .navigation;
                self.startup_navigation = Some(navigation);
                self.http_smoke_committed = false;
                self.http_smoke_frame = None;
                self.library_smoke_stage = Some(LibrarySmokeStage::HistoryNavigation(document));
                Ok(())
            }
            LibrarySmokeStage::Home => {
                if self.needs_redraw {
                    self.request_redraw();
                    return Ok(());
                }
                if self.pending_navigation_targets.contains_key(&self.tab) {
                    return Ok(());
                }
                let window = self
                    .browser
                    .window(self.browser_window)
                    .ok_or_else(|| "home smoke lost the browser window".to_string())?;
                if window.active_committed_location() != Some(START_LOCATION)
                    || self.presented_document.is_some()
                    || home_available(window)
                    || !self.presented_chrome.as_ref().is_some_and(|frame| {
                        !frame.loading
                            && !frame.failed
                            && !frame.editing
                            && frame.address == START_LOCATION
                            && frame.buttons.iter().any(|button| {
                                button.action == ChromeAction::Home && !button.enabled
                            })
                            && frame
                                .buttons
                                .iter()
                                .any(|button| button.action == ChromeAction::Back && button.enabled)
                    })
                {
                    return Err("home smoke did not present the committed local start page".into());
                }
                self.click_library_smoke_button(
                    event_loop,
                    ChromeAction::ToggleLibrary(LibraryKind::History),
                )?;
                self.library_smoke_stage = Some(LibrarySmokeStage::HistoryClearRequest(false));
                self.start_frame()
            }
            LibrarySmokeStage::HistoryClearRequest(after_cancel) => {
                let request = self
                    .library_chrome()?
                    .history_clear_request()
                    .ok_or_else(|| "history smoke lost its clear request".to_string())?;
                let ChromeAction::RequestHistoryClear { revision, .. } = request else {
                    return Err("history smoke received an unexpected clear action".into());
                };
                self.click_library_smoke_button(event_loop, request)?;
                if self.history_clear_prompt.is_none() {
                    return Err("history smoke did not arm confirmation".into());
                }
                self.library_smoke_stage = Some(LibrarySmokeStage::HistoryClearConfirmation {
                    cancel: !after_cancel,
                    revision,
                });
                self.start_frame()
            }
            LibrarySmokeStage::HistoryClearConfirmation { cancel, revision } => {
                let profile = self.active_profile_id()?;
                let id = self
                    .library_chrome()?
                    .history_clear_confirmation
                    .ok_or_else(|| "history smoke lost its confirmation".to_string())?;
                let action = if cancel {
                    ChromeAction::CancelHistoryClear(id)
                } else {
                    ChromeAction::ConfirmHistoryClear(id)
                };
                self.click_library_smoke_button(event_loop, action)?;
                let runtime = &self.profile_runtime;
                let empty = runtime
                    .active_browsing_history(profile)
                    .map_err(|error| error.to_string())?
                    .is_empty();
                let actual = runtime
                    .browsing_history_mutation_revision(profile)
                    .map_err(|error| error.to_string())?;
                let expected_revision = if cancel { revision } else { revision + 1 };
                if self.history_clear_prompt.is_some()
                    || empty == cancel
                    || actual != expected_revision
                {
                    return Err("history smoke did not honor the exact confirmation".into());
                }
                self.library_smoke_stage = Some(if cancel {
                    LibrarySmokeStage::HistoryClearRequest(true)
                } else {
                    LibrarySmokeStage::HistoryCleared
                });
                self.start_frame()
            }
            LibrarySmokeStage::HistoryCleared => {
                let library = self.library_chrome()?;
                if library.has_entries()
                    || library.history_clear_request().is_some()
                    || library.history_clear_confirmation.is_some()
                {
                    return Err("history smoke did not present an empty history".into());
                }
                self.library_smoke_stage = None;
                self.shutdown(event_loop);
                Ok(())
            }
            LibrarySmokeStage::BookmarkNewTab { source, previous } => {
                if self.pending_tab_create.is_some()
                    || self.pending_navigation_targets.contains_key(&self.tab)
                {
                    return Ok(());
                }
                if self.needs_redraw {
                    self.request_redraw();
                    return Ok(());
                }
                let window = self
                    .browser
                    .window(self.browser_window)
                    .ok_or_else(|| "library smoke lost its browser window".to_string())?;
                let expected = self.http_smoke_location.as_deref();
                if self.tab == source
                    || window.active_tab_id() != Some(self.tab)
                    || window.active_committed_location() != expected
                    || window
                        .tab(source)
                        .and_then(|tab| tab.navigation().current_entry())
                        .map(|entry| entry.location())
                        != expected
                    || !self
                        .presented_document
                        .is_some_and(|document| document.tab() == self.tab && document != previous)
                    || !self.presented_chrome.as_ref().is_some_and(|frame| {
                        frame.tab == self.tab
                            && !frame.loading
                            && !frame.failed
                            && !frame.editing
                            && Some(frame.address.as_str()) == expected
                    })
                {
                    return Err(
                        "library smoke did not preserve the source and open a fresh tab".into(),
                    );
                }
                self.click_library_smoke_button(
                    event_loop,
                    ChromeAction::ToggleLibrary(LibraryKind::History),
                )?;
                self.library_smoke_stage = Some(LibrarySmokeStage::History);
                self.start_frame()
            }
            LibrarySmokeStage::HistoryNavigation(previous) => {
                if self.http_smoke_committed && self.http_smoke_frame == Some(target) {
                    if self
                        .presented_document
                        .is_none_or(|current| current == previous)
                        || !self.presented_chrome.as_ref().is_some_and(|frame| {
                            !frame.loading
                                && Some(frame.address.as_str())
                                    == self.http_smoke_location.as_deref()
                        })
                    {
                        return Err("library smoke did not present a fresh fixture document".into());
                    }
                    self.click_library_smoke_button(
                        event_loop,
                        ChromeAction::ToggleLibrary(LibraryKind::History),
                    )?;
                    self.library_smoke_stage = Some(LibrarySmokeStage::RemoveHistory);
                    self.start_frame()
                } else if self.http_smoke_committed {
                    self.dispatch_http_smoke_frame()
                } else {
                    if self.needs_redraw {
                        self.request_redraw();
                    }
                    Ok(())
                }
            }
        }
    }

    fn start_address_navigation_smoke(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), String> {
        let location = self
            .http_smoke_location
            .clone()
            .ok_or_else(|| "address smoke has no HTTP fixture".to_string())?;
        let frame = self
            .presented_chrome
            .as_ref()
            .ok_or_else(|| "address smoke has no presented chrome".to_string())?;
        let scale = frame.layout.scale;
        self.cursor_position = Some((
            f64::from((frame.address_rect.x + 8) * scale),
            f64::from((frame.address_rect.y + 8) * scale),
        ));
        self.handle_chrome_click(event_loop)?;
        if !self.insert_address_text("javascript:alert(1)")?
            || self.submit_address_navigation()?.is_some()
            || !self.address_cursor.is_some_and(|cursor| cursor.invalid)
        {
            return Err("address smoke failed closed URL rejection".into());
        }
        self.edit_address_key(AddressKey::SelectAll)?;
        if !self.insert_address_text(&format!("x{location}"))? {
            return Err("address smoke could not enter the fixture URL".into());
        }
        self.edit_address_key(AddressKey::Home)?;
        self.edit_address_key(AddressKey::SelectRight)?;
        self.edit_address_key(AddressKey::Delete)?;
        if self.current_address_edit() != Some(location.as_str()) {
            return Err("address smoke did not remove the selected prefix".into());
        }
        self.edit_address_key(AddressKey::Home)?;
        if !self.insert_address_text("x")? {
            return Err("address smoke could not prepare pointer editing".into());
        }
        self.edit_address_key(AddressKey::Home)?;
        self.handle_chrome_click(event_loop)?;
        Ok(())
    }

    fn finish_address_navigation_smoke(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), String> {
        let frame = self
            .presented_chrome
            .as_ref()
            .ok_or_else(|| "address smoke has no presented edit".to_string())?;
        if !frame.editing || frame.caret != Some(0) || !frame.address.starts_with('x') {
            return Err("address smoke did not present the prepared edit".into());
        }
        self.cursor_position = Some((
            f64::from((frame.address_rect.x + 16) * frame.layout.scale),
            f64::from((frame.address_rect.y + 8) * frame.layout.scale),
        ));
        self.handle_chrome_click(event_loop)?;
        self.edit_address_key(AddressKey::Backspace)?;
        if self.current_address_edit() != self.http_smoke_location.as_deref() {
            return Err("address smoke did not place the pointer caret".into());
        }
        self.startup_navigation = Some(
            self.submit_address_navigation()?
                .ok_or_else(|| "address smoke did not dispatch navigation".to_string())?,
        );
        Ok(())
    }

    fn select_numbered_tab(
        &mut self,
        event_loop: &ActiveEventLoop,
        key: &str,
    ) -> Result<(), String> {
        let target = self
            .browser
            .window(self.browser_window)
            .and_then(|window| window.tab_for_number_shortcut(key));
        match target {
            Some(tab) => self.queue_chrome_action(event_loop, ChromeAction::SelectTab(tab)),
            None => Ok(()),
        }
    }

    fn handle_keyboard_input(
        &mut self,
        event_loop: &ActiveEventLoop,
        event: winit::event::KeyEvent,
        is_synthetic: bool,
    ) -> Result<(), String> {
        if is_synthetic || event.state != ElementState::Pressed || self.chrome_context().is_none() {
            return Ok(());
        }
        if let Some((_, prompt)) = &self.close_window_prompt {
            if event.repeat || !self.modifiers.is_empty() {
                return Ok(());
            }
            let action = match event.logical_key {
                Key::Named(NamedKey::Enter) => ChromeAction::ConfirmWindowClose(prompt.id),
                Key::Named(NamedKey::Escape) => ChromeAction::CancelWindowClose(prompt.id),
                _ => return Ok(()),
            };
            return self.queue_chrome_action(event_loop, action);
        }
        if self.history_clear_prompt.is_some() {
            self.cancel_history_clear_prompt();
            if matches!(
                &event.logical_key,
                Key::Named(NamedKey::Escape | NamedKey::Enter)
            ) {
                return Ok(());
            }
        }
        if self.pending_chrome_action.is_some() {
            return Ok(());
        }
        let control = self.modifiers.control_key();
        let alt = self.modifiers.alt_key();
        let super_key = self.modifiers.super_key();
        let shift = self.modifiers.shift_key();
        if let Some(editor) = self.library_name_editor.as_mut() {
            if control
                && !alt
                && !super_key
                && !shift
                && matches!(&event.logical_key, Key::Character(character) if character.as_str().eq_ignore_ascii_case("a"))
            {
                editor.select_all();
            } else if !control && !alt && !super_key {
                match &event.logical_key {
                    Key::Named(NamedKey::Enter) if !event.repeat => {
                        let target = editor.target;
                        return self.queue_chrome_action(
                            event_loop,
                            ChromeAction::SubmitLibraryName(target),
                        );
                    }
                    Key::Named(NamedKey::Escape) => {
                        self.cancel_library_name();
                        return Ok(());
                    }
                    Key::Named(NamedKey::Backspace) => {
                        editor.backspace();
                    }
                    _ => {
                        if let Some(text) = event.text.as_deref() {
                            editor.insert(text);
                        }
                    }
                }
            }
            self.redraw_chrome();
            return Ok(());
        }
        if self.library_filter.focused {
            if control
                && !alt
                && !super_key
                && !shift
                && matches!(&event.logical_key, Key::Character(character) if character.as_str().eq_ignore_ascii_case("a"))
            {
                self.library_filter.select_all();
                self.redraw_chrome();
            } else if !control && !alt && !super_key {
                let changed = match &event.logical_key {
                    Key::Named(NamedKey::Enter | NamedKey::Escape) => {
                        self.library_filter.blur();
                        self.redraw_chrome();
                        false
                    }
                    Key::Named(NamedKey::Backspace) => self.library_filter.backspace(),
                    _ => event
                        .text
                        .as_deref()
                        .is_some_and(|text| self.library_filter.insert(text)),
                };
                if changed {
                    self.update_library_filter()?;
                }
            }
            return Ok(());
        }
        if !super_key && !shift && !event.repeat {
            let focus = match &event.logical_key {
                Key::Named(NamedKey::F6) => !control && !alt,
                Key::Character(character) => {
                    (control && !alt && character.as_str().eq_ignore_ascii_case("l"))
                        || (alt && !control && character.as_str().eq_ignore_ascii_case("d"))
                }
                _ => false,
            };
            if focus {
                return self.focus_address_bar();
            }
            if !control && !alt && event.logical_key == Key::Named(NamedKey::F5) {
                return match self.current_reload_action() {
                    Some(action) => self.queue_chrome_action(event_loop, action),
                    None => Ok(()),
                };
            }
        }
        if self.current_address_edit().is_some() {
            if control
                && !alt
                && !super_key
                && !shift
                && matches!(&event.logical_key, Key::Character(character) if character.as_str().eq_ignore_ascii_case("a"))
            {
                return self.edit_address_key(AddressKey::SelectAll);
            }
            if !control && !alt && !super_key {
                match &event.logical_key {
                    Key::Named(NamedKey::Enter) if !event.repeat => {
                        return self.queue_chrome_action(event_loop, ChromeAction::SubmitAddress);
                    }
                    Key::Named(NamedKey::Escape) => return self.cancel_address_edit(),
                    Key::Named(NamedKey::ArrowLeft) => {
                        return self.edit_address_key(if shift {
                            AddressKey::SelectLeft
                        } else {
                            AddressKey::Left
                        });
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        return self.edit_address_key(if shift {
                            AddressKey::SelectRight
                        } else {
                            AddressKey::Right
                        });
                    }
                    Key::Named(NamedKey::Home) => {
                        return self.edit_address_key(if shift {
                            AddressKey::SelectHome
                        } else {
                            AddressKey::Home
                        });
                    }
                    Key::Named(NamedKey::End) => {
                        return self.edit_address_key(if shift {
                            AddressKey::SelectEnd
                        } else {
                            AddressKey::End
                        });
                    }
                    Key::Named(NamedKey::Backspace) => {
                        return self.edit_address_key(AddressKey::Backspace);
                    }
                    Key::Named(NamedKey::Delete) => {
                        return self.edit_address_key(AddressKey::Delete);
                    }
                    _ => {}
                }
                if let Some(text) = event.text.as_deref() {
                    self.insert_address_text(text)?;
                }
                return Ok(());
            }
        }
        if event.repeat {
            return Ok(());
        }
        if self.modifiers.alt_key()
            && !self.modifiers.control_key()
            && !self.modifiers.super_key()
            && !self.modifiers.shift_key()
        {
            return match event.logical_key {
                Key::Named(NamedKey::ArrowLeft) => {
                    self.queue_chrome_action(event_loop, ChromeAction::Back)
                }
                Key::Named(NamedKey::ArrowRight) => {
                    self.queue_chrome_action(event_loop, ChromeAction::Forward)
                }
                Key::Named(NamedKey::Home) => {
                    self.queue_chrome_action(event_loop, ChromeAction::Home)
                }
                _ => Ok(()),
            };
        }

        if !self.modifiers.control_key() || self.modifiers.alt_key() || self.modifiers.super_key() {
            if !self.modifiers.control_key()
                && !self.modifiers.alt_key()
                && !self.modifiers.super_key()
                && !self.modifiers.shift_key()
                && event.logical_key == Key::Named(NamedKey::Escape)
            {
                if self.library.take().is_some() {
                    self.library_filter.reset();
                    self.profile_catalog.clear();
                    self.profile_unavailable = false;
                    self.pending_scroll = None;
                    self.redraw_chrome();
                    return Ok(());
                }
                let is_loading = self
                    .browser
                    .window(self.browser_window)
                    .and_then(|window| window.active_tab())
                    .is_some_and(|tab| tab.navigation().is_loading());
                if is_loading {
                    return self.queue_chrome_action(event_loop, ChromeAction::Stop);
                }
            }
            return Ok(());
        }

        match event.logical_key {
            Key::Named(NamedKey::PageUp) if !shift => {
                self.queue_chrome_action(event_loop, ChromeAction::PreviousTab)
            }
            Key::Named(NamedKey::PageDown) if !shift => {
                self.queue_chrome_action(event_loop, ChromeAction::NextTab)
            }
            Key::Character(character) if shift && character.as_str().eq_ignore_ascii_case("t") => {
                self.queue_chrome_action(event_loop, ChromeAction::ReopenClosedTab)
            }
            Key::Character(character)
                if !self.modifiers.shift_key() && character.as_str().eq_ignore_ascii_case("t") =>
            {
                self.queue_chrome_action(event_loop, ChromeAction::NewTab)
            }
            Key::Character(character)
                if !self.modifiers.shift_key() && character.as_str().eq_ignore_ascii_case("w") =>
            {
                self.queue_chrome_action(event_loop, ChromeAction::CloseTab)
            }
            Key::Character(character)
                if !self.modifiers.shift_key() && character.as_str().eq_ignore_ascii_case("r") =>
            {
                match self.current_reload_action() {
                    Some(action) => self.queue_chrome_action(event_loop, action),
                    None => Ok(()),
                }
            }
            Key::Character(character)
                if !self.modifiers.shift_key() && character.as_str().eq_ignore_ascii_case("d") =>
            {
                self.toggle_active_committed_bookmark()?;
                self.redraw_chrome();
                Ok(())
            }
            Key::Character(character)
                if !self.modifiers.shift_key() && character.as_str().eq_ignore_ascii_case("h") =>
            {
                self.queue_chrome_action(
                    event_loop,
                    ChromeAction::ToggleLibrary(LibraryKind::History),
                )
            }
            Key::Character(character)
                if self.modifiers.shift_key() && character.as_str().eq_ignore_ascii_case("b") =>
            {
                self.queue_chrome_action(
                    event_loop,
                    ChromeAction::ToggleLibrary(LibraryKind::Bookmarks),
                )
            }
            Key::Character(character)
                if self.modifiers.shift_key() && character.as_str().eq_ignore_ascii_case("m") =>
            {
                self.begin_profile_cycle()
            }
            Key::Character(character)
                if self.modifiers.shift_key() && character.as_str().eq_ignore_ascii_case("l") =>
            {
                self.queue_chrome_action(
                    event_loop,
                    ChromeAction::CycleColorScheme(self.active_color_scheme_preference()?),
                )
            }
            Key::Named(NamedKey::PageUp) if shift => self.queue_chrome_action(
                event_loop,
                ChromeAction::MoveTab(TabCycleDirection::Previous),
            ),
            Key::Named(NamedKey::PageDown) if shift => {
                self.queue_chrome_action(event_loop, ChromeAction::MoveTab(TabCycleDirection::Next))
            }
            Key::Named(NamedKey::Tab) => {
                let action = if self.modifiers.shift_key() {
                    ChromeAction::PreviousTab
                } else {
                    ChromeAction::NextTab
                };
                self.queue_chrome_action(event_loop, action)
            }
            Key::Character(character) if !shift => {
                self.select_numbered_tab(event_loop, character.as_str())
            }
            _ => Ok(()),
        }
    }

    fn start_surface_recovery(&mut self, permit: PresentationFramePermit) -> Result<(), String> {
        let target = self
            .requests
            .allocate(self.browser_window, permit.tab())
            .map_err(|error| error.to_string())?;
        self.pending_surface
            .begin(target)
            .map_err(|error| error.to_string())?;
        self.surface_recovery_permit = Some(permit);

        let surface = match self.create_surface() {
            Ok(surface) => surface,
            Err(error) => {
                self.pending_surface.complete_if_current(target);
                self.surface_recovery_permit = None;
                return Err(error);
            }
        };

        let replacement_result = self
            .worker
            .as_ref()
            .ok_or_else(|| "render worker is unavailable".to_string())
            .and_then(|worker| worker.replace_surface(target, surface));
        if let Err(error) = replacement_result {
            self.pending_surface.complete_if_current(target);
            self.surface_recovery_permit = None;
            return Err(error);
        }

        Ok(())
    }

    fn complete_native_tab_create(
        &mut self,
        target: AsyncTarget,
        result: Result<(), String>,
    ) -> Result<(), String> {
        if self
            .pending_tab_create
            .as_ref()
            .is_none_or(|pending| pending.target != target)
        {
            return Ok(());
        }
        let pending = self
            .pending_tab_create
            .take()
            .expect("exact pending tab creation");

        if !self.target_alive(target) {
            return Err("native View creation completed for a missing tab".into());
        }

        let (profile, navigation, activate_after_create, location) = match pending.kind {
            NativeTabCreateKind::New {
                profile,
                navigation,
                activate_after_create,
                location,
            } => (profile, navigation, activate_after_create, location),
            NativeTabCreateKind::Restored { profile, action } => {
                let intent = action.activation().intent();
                if self.active_profile_id()? != profile
                    || target.window() != self.browser_window
                    || target.tab() != intent.to()
                    || !action.is_current(&self.browser, target.window(), self.tab)
                    || self.materialized_tabs.contains(&target.tab())
                {
                    return Err("restored View completion does not match its live owner".into());
                }
                if let Err(error) = result {
                    self.browser
                        .cancel_tab_activation(self.browser_window, intent.id())
                        .map_err(|cancel| {
                            format!("failed to cancel restored-tab activation: {cancel}")
                        })?;
                    if matches!(action, RestoredTabAction::Reopen(_)) {
                        self.browser
                            .close_tab(self.browser_window, target.tab())
                            .map_err(|error| error.to_string())?;
                    }
                    return Err(error);
                }
                self.materialized_tabs.insert(target.tab());
                return match action {
                    RestoredTabAction::Activate(start) => {
                        self.finish_native_tab_activation(start, true)
                    }
                    RestoredTabAction::Reopen(start) => {
                        let location = self
                            .browser
                            .window(self.browser_window)
                            .and_then(|window| window.tab(target.tab()))
                            .and_then(|tab| tab.navigation().current_entry())
                            .ok_or_else(|| "reopened tab lost its saved location".to_string())?
                            .location();
                        if !self.recently_closed_tabs.consume_latest(location) {
                            return Err("reopened tab lost its exact closed location".into());
                        }
                        self.finish_native_tab_activation(start, true)
                    }
                    RestoredTabAction::CloseFallback(close) => {
                        self.finish_native_close_fallback(close, true)
                    }
                };
            }
        };
        if let Err(error) = result {
            let _ =
                self.browser
                    .fail_navigation(self.browser_window, target.tab(), navigation, &error);
            let _ = self.browser.close_tab(self.browser_window, target.tab());
            return Err(error);
        }

        if self.active_profile_id()? != profile || target.window() != self.browser_window {
            return Err("new View completion does not match its live owner".into());
        }
        let commit = self
            .browser
            .commit_navigation(
                self.browser_window,
                target.tab(),
                navigation,
                START_LOCATION,
            )
            .map_err(|error| format!("failed to commit new-tab navigation: {error}"))?;
        self.record_navigation_commit(profile, commit)?;
        self.materialized_tabs.insert(target.tab());
        self.synchronize_session_restore()?;

        if activate_after_create {
            if let Some(location) = location {
                let navigation = self
                    .browser
                    .begin_navigation(self.browser_window, target.tab(), location)
                    .map_err(|error| error.to_string())?;
                self.dispatch_navigation_start(target.tab(), navigation)?;
            }
            let start = self
                .browser
                .begin_tab_activation(self.browser_window, target.tab())
                .map_err(|error| format!("failed to activate newly created tab: {error}"))?;
            return self.begin_native_tab_activation(start);
        }

        self.rapid_smoke_tabs.push(target.tab());
        match self.rapid_smoke_tabs.len() {
            1 => self.start_new_tab_with_activation(false),
            2 => self.start_rapid_tab_activation_smoke(),
            count => Err(format!(
                "rapid tab activation smoke created unexpected tab count {count}"
            )),
        }
    }

    fn handle_worker_event(&mut self, event_loop: &ActiveEventLoop, event: WorkerEvent) {
        match event {
            WorkerEvent::Profile(completion) => {
                self.handle_profile_worker_completion(event_loop, *completion);
            }
            WorkerEvent::GpuReady { target, result } => {
                if !self.pending_init.is_current(target) || !self.target_alive(target) {
                    return;
                }

                match result {
                    Ok(gpu) => {
                        self.gpu = Some(gpu);
                        if let Err(error) = self.attach_initial_surface(target) {
                            self.fail(event_loop, error);
                        }
                    }
                    Err(error) => {
                        self.pending_init.complete_if_current(target);
                        self.fail(event_loop, error);
                    }
                }
            }
            WorkerEvent::Initialized { target, result } => {
                if !self.pending_init.complete_if_current(target) || !self.target_alive(target) {
                    return;
                }

                match result {
                    Ok(()) => {
                        if self.initial_navigation.is_some()
                            && let Err(error) = self.commit_initial_navigation()
                        {
                            self.fail(event_loop, error);
                            return;
                        }
                        self.worker_ready = true;
                        self.needs_redraw = true;
                        match self.start_startup_navigation() {
                            Ok(true) => {}
                            Ok(false) => self.request_redraw(),
                            Err(error) => self.fail(event_loop, error),
                        }
                    }
                    Err(error) => self.fail(event_loop, error),
                }
            }
            WorkerEvent::ViewCreated { target, result } => {
                if let Err(error) = self.complete_native_tab_create(target, result) {
                    self.fail(event_loop, error);
                }
            }
            WorkerEvent::ViewClosed { tab, result } => {
                if self.pending_view_close != Some(tab) {
                    return;
                }
                match result {
                    Ok(()) => {
                        self.pending_view_close = None;
                        self.pending_navigation_targets.remove(&tab);
                        self.materialized_tabs.remove(&tab);
                        if self.run_mode == RunMode::ExitAfterTabClose {
                            self.shutdown(event_loop);
                            return;
                        }
                        if self.presentation.pending_activation().is_none()
                            && self.presentation.content() == WebContentPresentation::Tab(self.tab)
                        {
                            if let Err(error) = self.leave_native_neutral() {
                                self.fail(event_loop, error);
                            } else if self.needs_redraw
                                || self.run_mode == RunMode::ExitAfterSessionRestorePersistence
                            {
                                self.redraw_chrome();
                            }
                        }
                    }
                    Err(error) => self.fail(event_loop, error),
                }
            }
            WorkerEvent::LinkPrepared { click, result } => {
                if let Err(error) = self.finish_link_preparation(click, result) {
                    self.fail(event_loop, error);
                }
            }
            WorkerEvent::LinkDiscarded { click, result } => {
                if self.shutdown_requested {
                    return;
                }
                if self.pending_link.take() != Some(click) {
                    self.fail(event_loop, "unexpected link discard completion");
                    return;
                }
                if let Err(error) = result {
                    self.fail(event_loop, error);
                } else if self.run_mode == RunMode::ExitAfterRealHttpNavigation {
                    self.fail(event_loop, "native link smoke lost its presented source");
                } else if self.needs_redraw {
                    self.request_redraw();
                }
            }
            WorkerEvent::DocumentResourceFinished { result } => {
                if self.shutdown_requested {
                    return;
                }
                match result {
                    Ok((document, destination)) if self.presented_document == Some(document) => {
                        self.cancel_link_input();
                        self.pending_scroll = None;
                        self.presented_document = None;
                        self.needs_redraw = true;
                        let smoke_resource = self.run_mode == RunMode::ExitAfterRealHttpNavigation
                            && match destination {
                                RequestDestination::Style if self.link_smoke_source.is_none() => {
                                    self.link_smoke_stylesheet_ready = true;
                                    true
                                }
                                RequestDestination::Image if self.link_smoke_source.is_some() => {
                                    self.link_smoke_image_ready = true;
                                    true
                                }
                                _ => false,
                            };
                        if smoke_resource {
                            self.http_smoke_frame = None;
                            if let Err(error) = self.dispatch_http_smoke_frame() {
                                self.fail(event_loop, error);
                            }
                        } else {
                            self.request_redraw();
                        }
                    }
                    Ok(_) => {}
                    Err(error) => self.fail(
                        event_loop,
                        format!("document resource lifecycle failed: {error}"),
                    ),
                }
            }
            WorkerEvent::NavigationFinished { target, outcome } => {
                if self.pending_navigation_dispatch == Some(target) {
                    self.pending_navigation_dispatch = None;
                }
                if let WorkerNavigationOutcome::InternalFailure { message } = &outcome {
                    self.fail(
                        event_loop,
                        format!("internal navigation lifecycle failure: {message}"),
                    );
                    return;
                }
                if !self.navigation_target_is_current(target) {
                    self.clear_navigation_target_if_current(target);
                    return;
                }

                match outcome {
                    WorkerNavigationOutcome::Committed {
                        location,
                        status,
                        source_bytes,
                    } => {
                        let startup = self.startup_navigation == Some(target.navigation);
                        let http_smoke = startup
                            && matches!(
                                self.run_mode,
                                RunMode::ExitAfterRealHttpNavigation
                                    | RunMode::ExitAfterPublicDocument
                                    | RunMode::ExitAfterAddressNavigation
                            );
                        if http_smoke {
                            if self.run_mode == RunMode::ExitAfterAddressNavigation
                                && !self.address_smoke_recovered
                            {
                                self.fail(event_loop, "address smoke unexpectedly committed the unsupported startup response");
                                return;
                            }
                            let expected = self.http_smoke_location.as_deref();
                            if status != 200
                                || source_bytes == 0
                                || expected != Some(location.as_str())
                            {
                                self.fail(
                                    event_loop,
                                    format!(
                                        "HTTP smoke committed unexpected response: status {status}, bytes {source_bytes}, expected location matched: {}",
                                        expected == Some(location.as_str())
                                    ),
                                );
                                return;
                            }
                            if self.run_mode == RunMode::ExitAfterPublicDocument {
                                println!(
                                    "Public document committed: status={status} bytes={source_bytes}"
                                );
                            }
                        }
                        if target.tab == self.tab {
                            self.presented_document = None;
                            self.pending_scroll = None;
                        }
                        let commit = match self.browser.commit_navigation(
                            target.window,
                            target.tab,
                            target.navigation,
                            &location,
                        ) {
                            Ok(commit) => commit,
                            Err(error) => {
                                self.fail(
                                    event_loop,
                                    format!("failed to commit browser navigation: {error}"),
                                );
                                return;
                            }
                        };
                        if let Err(error) = self.record_navigation_commit(target.profile, commit) {
                            self.fail(event_loop, error);
                            return;
                        }
                        if let Err(error) = self.synchronize_session_restore() {
                            self.fail(event_loop, error);
                            return;
                        }
                        self.clear_navigation_target_if_current(target);
                        if startup {
                            self.startup_navigation = None;
                        }
                        if http_smoke {
                            self.http_smoke_committed = true;
                            if let Err(error) = self.dispatch_http_smoke_frame() {
                                self.fail(event_loop, error);
                            }
                        } else {
                            self.needs_redraw = true;
                            self.request_redraw();
                        }
                    }
                    WorkerNavigationOutcome::Failed { message } => {
                        if let Err(error) = self.browser.fail_navigation(
                            target.window,
                            target.tab,
                            target.navigation,
                            &message,
                        ) {
                            self.fail(
                                event_loop,
                                format!("failed to record browser navigation failure: {error}"),
                            );
                            return;
                        }
                        self.clear_navigation_target_if_current(target);
                        if self.startup_navigation == Some(target.navigation) {
                            self.startup_navigation = None;
                            if self.run_mode == RunMode::ExitAfterPublicDocument {
                                self.fail(event_loop, message);
                                return;
                            }
                            if self.run_mode != RunMode::Interactive
                                && !(self.run_mode == RunMode::ExitAfterAddressNavigation
                                    && !self.address_smoke_recovered)
                            {
                                self.fail(event_loop, "startup navigation failed");
                                return;
                            }
                        }
                        self.needs_redraw = true;
                        self.request_redraw();
                    }
                    WorkerNavigationOutcome::InternalFailure { .. } => {
                        unreachable!(
                            "internal navigation failures are handled before stale filtering"
                        )
                    }
                    WorkerNavigationOutcome::Stale => {
                        self.fail(
                            event_loop,
                            "current Rarog navigation became stale before browser completion",
                        );
                    }
                }
            }
            WorkerEvent::ProfileSessionReset { target, result } => {
                self.profile_cycle_smoke_trace("session reset completion event");
                if !self
                    .pending_profile_session_reset
                    .complete_if_current(target)
                    || !self.target_alive(target)
                {
                    return;
                }
                match result {
                    Ok(()) => {
                        if self.initial_navigation.is_some()
                            && let Err(error) = self.commit_initial_navigation()
                        {
                            self.fail(event_loop, error);
                            return;
                        }
                        self.worker_ready = true;
                        self.needs_redraw = true;
                        if let Err(error) = self.apply_active_color_scheme_preference() {
                            self.fail(event_loop, error);
                            return;
                        }
                        self.update_window_title();
                        let replay_started = match self.start_restored_reload_if_ready() {
                            Ok(started) => started,
                            Err(error) => {
                                self.fail(event_loop, error);
                                return;
                            }
                        };
                        if !replay_started
                            && !self.profile_transition_in_progress()
                            && let Err(error) = self.start_frame()
                        {
                            self.fail(event_loop, error);
                        }
                    }
                    Err(error) => self.fail(
                        event_loop,
                        format!("failed to reset native profile session: {error}"),
                    ),
                }
            }
            WorkerEvent::NavigationDispatchAccepted { target } => {
                if self.pending_navigation_dispatch == Some(target) {
                    self.pending_navigation_dispatch = None;
                    if self.pending_target_permit.is_some() {
                        if let Err(error) = self.dispatch_pending_target_frame() {
                            self.fail(event_loop, error);
                        }
                    } else if self.needs_redraw {
                        self.request_redraw();
                    }
                }
            }
            WorkerEvent::NavigationCancelFinished { target, result } => {
                if self.pending_navigation_cancel != Some(target) {
                    return;
                }
                self.pending_navigation_cancel = None;
                if self.needs_redraw {
                    self.request_redraw();
                }
                match result {
                    Ok(true) => {
                        if !self.navigation_target_is_current(target) {
                            return;
                        }
                        let effect = self.browser.dispatch_browser_command(
                            self.browser_window,
                            BrowserCommand::ReloadOrStop,
                        );
                        match effect {
                            Ok(BrowserCommandEffect::NavigationStopped(intent))
                                if intent.id() == target.navigation =>
                            {
                                self.clear_navigation_target_if_current(target);
                                self.redraw_chrome();
                            }
                            Ok(_) => self.fail(
                                event_loop,
                                "navigation cancellation acknowledged for a different product state",
                            ),
                            Err(error) => self.fail(
                                event_loop,
                                format!("failed to stop cancelled browser navigation: {error}"),
                            ),
                        }
                    }
                    Ok(false) if self.navigation_target_is_current(target) => self.fail(
                        event_loop,
                        "render worker lost the exact current navigation during cancellation",
                    ),
                    Ok(false) => {}
                    Err(error) => self.fail(
                        event_loop,
                        format!("failed to cancel exact Rarog navigation: {error}"),
                    ),
                }
            }
            WorkerEvent::FrameFinished {
                target,
                permit,
                result,
            } => {
                if permit.tab() != target.tab() || !self.pending_frame.complete_if_current(target) {
                    return;
                }
                let Some(chrome) = self.pending_chrome_frame.take() else {
                    self.fail(
                        event_loop,
                        "native frame completed without its chrome snapshot",
                    );
                    return;
                };
                if chrome.tab != permit.tab() || chrome.generation != permit.generation() {
                    self.fail(
                        event_loop,
                        "native frame completed with a mismatched chrome snapshot",
                    );
                    return;
                }

                if !self.target_alive(target) {
                    let retired_source = self.pending_view_close == Some(target.tab())
                        && self.native_neutral_confirmed();
                    if !retired_source {
                        self.fail(
                            event_loop,
                            format!(
                                "frame for closed tab {} completed outside a confirmed neutral close handoff",
                                target.tab().get()
                            ),
                        );
                        return;
                    }
                    if self.pending_target_permit.is_some() {
                        if let Err(error) = self.dispatch_pending_target_frame() {
                            self.fail(event_loop, error);
                        }
                    }
                    return;
                }

                match result {
                    Ok(FrameOutcome::Presented(info)) => {
                        let mut completed_target = false;
                        if let PresentationFramePermit::Target(target_permit) = permit {
                            match self.presentation.present_target_frame(target_permit) {
                                Ok(_) => completed_target = true,
                                Err(
                                    PresentationHandoffError::StaleActivation { .. }
                                    | PresentationHandoffError::StaleTargetFramePermit { .. },
                                ) => {
                                    let hidden =
                                        self.window.as_ref().and_then(|window| window.is_visible())
                                            == Some(false);
                                    if self.presentation.content()
                                        != WebContentPresentation::Neutral
                                        || !hidden
                                    {
                                        self.fail(
                                            event_loop,
                                            "stale target frame completed outside a confirmed neutral native state",
                                        );
                                        return;
                                    }
                                }
                                Err(error) => {
                                    self.fail(event_loop, error);
                                    return;
                                }
                            }
                        }

                        if self.pending_target_permit.is_some() {
                            if let Err(error) = self.dispatch_pending_target_frame() {
                                self.fail(event_loop, error);
                            }
                            return;
                        }

                        let mut title_changed = false;
                        if permit.tab() == self.tab
                            && permit.generation() == self.presentation.generation()
                            && self.presentation.content() == WebContentPresentation::Tab(self.tab)
                            && self.active_profile_id().ok() == Some(chrome.profile)
                        {
                            self.presented_chrome = Some(chrome);
                            self.presented_document = info.document;
                            if let Some((navigation, title)) = info.title {
                                match self.browser.observe_committed_title(
                                    target.window(),
                                    target.tab(),
                                    navigation,
                                    title,
                                ) {
                                    Ok(changed) => title_changed = changed,
                                    Err(error) => {
                                        self.fail(event_loop, error.to_string());
                                        return;
                                    }
                                }
                            }
                            if title_changed {
                                self.needs_redraw = true;
                                if self.run_mode != RunMode::ExitAfterRealHttpNavigation {
                                    self.request_redraw();
                                }
                            }
                        }

                        if completed_target {
                            if self.run_mode == RunMode::ExitAfterTabActivation {
                                self.shutdown(event_loop);
                                return;
                            }
                            if self.run_mode == RunMode::ExitAfterRapidTabActivation {
                                let expected = self.rapid_smoke_tabs.last().copied();
                                let active = self
                                    .browser
                                    .window(self.browser_window)
                                    .and_then(|window| window.active_tab_id());
                                if expected != Some(self.tab)
                                    || active != Some(self.tab)
                                    || self.presentation.represented_tab() != self.tab
                                    || self.presentation.content()
                                        != WebContentPresentation::Tab(self.tab)
                                    || self.pending_target_permit.is_some()
                                {
                                    self.fail(
                                        event_loop,
                                        "rapid supersession did not finish with C as the sole presented target",
                                    );
                                    return;
                                }
                                self.shutdown(event_loop);
                                return;
                            }
                            if let Some(retired) = self.pending_view_close {
                                let close_result = self
                                    .worker
                                    .as_ref()
                                    .ok_or_else(|| "render worker is unavailable".to_string())
                                    .and_then(|worker| worker.close_view(retired));
                                if let Err(error) = close_result {
                                    self.fail(event_loop, error);
                                }
                                return;
                            }
                            if self.presentation.pending_activation().is_none()
                                && self.presentation.content()
                                    == WebContentPresentation::Tab(self.tab)
                            {
                                if let Err(error) = self.leave_native_neutral() {
                                    self.fail(event_loop, error);
                                    return;
                                }
                            }
                        }

                        if !completed_target
                            && !self.profile_transition_in_progress()
                            && self.presentation.pending_activation().is_none()
                            && self.presentation.content() == WebContentPresentation::Tab(self.tab)
                            && self.window.as_ref().and_then(|window| window.is_visible())
                                == Some(false)
                            && let Err(error) = self.leave_native_neutral()
                        {
                            self.fail(event_loop, error);
                            return;
                        }

                        if matches!(
                            self.run_mode,
                            RunMode::ExitAfterRealHttpNavigation
                                | RunMode::ExitAfterPublicDocument
                                | RunMode::ExitAfterAddressNavigation
                        ) {
                            if let Some(stage) = self.library_smoke_stage {
                                if let Err(error) =
                                    self.drive_library_smoke(event_loop, target, stage)
                                {
                                    self.fail(event_loop, error);
                                }
                            } else if self.scroll_smoke_pending {
                                if !info.scroll_changed {
                                    self.fail(
                                        event_loop,
                                        "native Web root scroll did not move the document",
                                    );
                                    return;
                                }
                                if let Err(error) = self.start_library_smoke(event_loop) {
                                    self.fail(event_loop, error);
                                }
                            } else if self.http_smoke_frame == Some(target) {
                                if self.run_mode == RunMode::ExitAfterPublicDocument {
                                    let current_chrome =
                                        self.presented_chrome.as_ref().is_some_and(|frame| {
                                            frame.tab == self.tab
                                                && frame.generation
                                                    == self.presentation.generation()
                                                && self.active_profile_id().ok()
                                                    == Some(frame.profile)
                                                && frame.layout.width > 0
                                                && frame.layout.content_height() > 0
                                                && !frame.editing
                                                && !frame.loading
                                                && Some(frame.address.as_str())
                                                    == self.http_smoke_location.as_deref()
                                        });
                                    if !current_chrome
                                        || info.document.is_none()
                                        || self.presented_document != info.document
                                        || !info.rendered
                                    {
                                        self.fail(
                                            event_loop,
                                            "public document smoke did not verify a fresh committed Web frame and current address",
                                        );
                                        return;
                                    }
                                    self.public_smoke_presented = true;
                                    self.shutdown(event_loop);
                                    return;
                                }
                                if self.run_mode == RunMode::ExitAfterAddressNavigation
                                    && !self.presented_chrome.as_ref().is_some_and(|frame| {
                                        !frame.editing
                                            && !frame.loading
                                            && !frame.failed
                                            && Some(frame.address.as_str())
                                                == self.http_smoke_location.as_deref()
                                    })
                                {
                                    self.fail(event_loop, "address smoke did not present the committed fixture address");
                                    return;
                                }
                                if self.run_mode == RunMode::ExitAfterAddressNavigation {
                                    let Some(frame) = &self.presented_chrome else {
                                        self.fail(
                                            event_loop,
                                            "scroll smoke has no presented frame",
                                        );
                                        return;
                                    };
                                    self.cursor_position =
                                        Some((20.0, f64::from(frame.layout.header_height() + 20)));
                                    self.handle_web_wheel(MouseScrollDelta::LineDelta(0.0, -3.0));
                                    if self.pending_scroll.is_none() {
                                        self.fail(
                                            event_loop,
                                            "scroll smoke could not route Web wheel",
                                        );
                                        return;
                                    }
                                    self.scroll_smoke_pending = true;
                                    if let Err(error) = self.start_frame() {
                                        self.fail(event_loop, error);
                                    }
                                } else if self.run_mode == RunMode::ExitAfterRealHttpNavigation {
                                    if let Some(previous) = self.link_smoke_source {
                                        if !self.link_smoke_image_ready {
                                            return;
                                        }
                                        if info.rendered
                                            && self
                                                .presented_document
                                                .is_some_and(|current| current != previous)
                                        {
                                            self.link_smoke_target_rendered =
                                                self.presented_document;
                                        }
                                        if title_changed {
                                            self.http_smoke_frame = None;
                                            if let Err(error) = self.dispatch_http_smoke_frame() {
                                                self.fail(event_loop, error);
                                            }
                                            return;
                                        }
                                        if self
                                            .presented_document
                                            .is_none_or(|current| current == previous)
                                            || self.link_smoke_target_rendered
                                                != self.presented_document
                                            || !self.presented_chrome.as_ref().is_some_and(
                                                |frame| {
                                                    !frame.loading
                                                        && Some(frame.address.as_str())
                                                            == self.http_smoke_location.as_deref()
                                                        && frame.buttons.iter().any(|button| {
                                                            button.action
                                                                == ChromeAction::SelectTab(self.tab)
                                                                && button.label == "HTTP target"
                                                        })
                                                },
                                            )
                                        {
                                            self.fail(event_loop, "native link smoke did not present a fresh target document");
                                            return;
                                        }
                                        self.shutdown(event_loop);
                                    } else {
                                        let Some(frame) = &self.presented_chrome else {
                                            self.fail(
                                                event_loop,
                                                "native link smoke has no presented frame",
                                            );
                                            return;
                                        };
                                        if !self.link_smoke_stylesheet_ready {
                                            return;
                                        }
                                        if !info.rendered || info.document.is_none() {
                                            self.fail(event_loop, "stylesheet smoke did not present a fresh document frame");
                                            return;
                                        }
                                        if !frame.buttons.iter().any(|button| {
                                            button.action == ChromeAction::SelectTab(self.tab)
                                                && button.label == "Link source"
                                        }) {
                                            self.fail(
                                                event_loop,
                                                "native link smoke lost the source title",
                                            );
                                            return;
                                        }
                                        self.link_smoke_source = self.presented_document;
                                        self.cursor_position = Some((
                                            74.0,
                                            f64::from(frame.layout.header_height() + 10),
                                        ));
                                        let result = self
                                            .handle_primary_press(event_loop)
                                            .and_then(|()| self.handle_primary_release());
                                        match result {
                                            Ok(true) if self.link_smoke_source.is_some() => {}
                                            Ok(_) => self.fail(
                                                event_loop,
                                                "native link smoke could not route primary click",
                                            ),
                                            Err(error) => self.fail(event_loop, error),
                                        }
                                    }
                                } else {
                                    self.shutdown(event_loop);
                                }
                            } else if self.run_mode == RunMode::ExitAfterAddressNavigation
                                && !self.http_smoke_committed
                                && self.startup_navigation.is_none()
                            {
                                if self.current_address_edit().is_some() {
                                    if let Err(error) =
                                        self.finish_address_navigation_smoke(event_loop)
                                    {
                                        self.fail(event_loop, error);
                                    } else {
                                        self.address_smoke_recovered = true;
                                    }
                                    return;
                                }
                                let failed_startup =
                                    self.browser
                                        .window(self.browser_window)
                                        .and_then(|window| window.active_tab())
                                        .is_some_and(|tab| {
                                            tab.navigation().current_entry().is_some_and(|entry| {
                                                entry.location() == START_LOCATION
                                            }) && tab.navigation().last_failure().is_some_and(
                                                |failure| {
                                                    Some(failure.requested_location())
                                                        == self.http_smoke_location.as_deref()
                                                },
                                            )
                                        });
                                if !failed_startup
                                    || self.presented_document.is_some()
                                    || !self.presented_chrome.as_ref().is_some_and(|frame| {
                                        frame.failed
                                            && !frame.loading
                                            && frame.address == START_LOCATION
                                    })
                                {
                                    if self.needs_redraw {
                                        self.request_redraw();
                                        return;
                                    }
                                    self.fail(event_loop, "address smoke did not preserve the start page and present the startup failure");
                                    return;
                                }
                                if let Err(error) = self.start_address_navigation_smoke(event_loop)
                                {
                                    self.fail(event_loop, error);
                                }
                            } else if self.http_smoke_committed {
                                if let Err(error) = self.dispatch_http_smoke_frame() {
                                    self.fail(event_loop, error);
                                }
                            } else if self.startup_navigation.is_none() {
                                self.fail(event_loop, "HTTP startup navigation was not dispatched");
                            } else if self.needs_redraw {
                                self.request_redraw();
                            }
                        } else if self.run_mode == RunMode::ExitAfterProfileCycle {
                            self.profile_cycle_smoke_trace("profile-cycle frame presented");
                            if let Some(start) = self.profile_cycle_smoke_start {
                                let Some(active) = self
                                    .profile_runtime
                                    .active_profile()
                                    .map(|profile| profile.storage_id())
                                else {
                                    self.fail(
                                        event_loop,
                                        "profile-cycle smoke lost its active profile",
                                    );
                                    return;
                                };
                                if active == start {
                                    if let Err(error) =
                                        self.drive_profile_management_smoke(event_loop)
                                    {
                                        self.fail(event_loop, error);
                                    }
                                    return;
                                }
                                if self.profile_cycle_smoke_target != Some(active)
                                    || !self.profile_cycle_smoke_active_renamed
                                    || !self.profile_cycle_smoke_renamed
                                    || !self.profile_runtime.active_profile().is_some_and(
                                        |profile| {
                                            profile.metadata().display_name().as_str()
                                                == "Renamed profile smoke"
                                        },
                                    )
                                {
                                    self.fail(
                                        event_loop,
                                        "profile picker switched to an unexpected identity",
                                    );
                                    return;
                                }
                                let clean = self.browser.window(self.browser_window).is_some_and(
                                    |window| {
                                        window.tabs().len() == 1
                                            && window.active_tab_id() == Some(self.tab)
                                            && window.tabs()[0].navigation().history().len() == 1
                                            && window.tabs()[0].navigation().display_location()
                                                == Some(START_LOCATION)
                                            && window.tabs()[0].navigation().pending().is_none()
                                    },
                                );
                                let visible =
                                    self.window.as_ref().and_then(|window| window.is_visible())
                                        == Some(true);
                                if !clean
                                    || self.initial_navigation.is_some()
                                    || self.presentation.content()
                                        != WebContentPresentation::Tab(self.tab)
                                    || !visible
                                {
                                    self.fail(
                                        event_loop,
                                        "profile-cycle smoke did not finish on a clean visible fresh session",
                                    );
                                    return;
                                }
                                self.profile_cycle_smoke_trace("fresh session validated");
                                self.shutdown(event_loop);
                            } else if let Err(error) =
                                self.start_profile_management_smoke(event_loop)
                            {
                                self.fail(event_loop, error);
                            }
                        } else if self.run_mode == RunMode::ExitAfterColorSchemeCycle {
                            self.color_scheme_smoke_trace("frame presented");
                            if let Some(start) = self.color_scheme_smoke_start {
                                let expected = start.cycle_next();
                                let active = match self.active_color_scheme_preference() {
                                    Ok(active) => active,
                                    Err(error) => {
                                        self.fail(event_loop, error);
                                        return;
                                    }
                                };
                                let window_matches = match self.active_color_scheme_matches_window()
                                {
                                    Ok(matches) => matches,
                                    Err(error) => {
                                        self.fail(event_loop, error);
                                        return;
                                    }
                                };
                                if active != expected || !window_matches {
                                    self.fail(
                                        event_loop,
                                        "native color-scheme smoke did not apply the cycled active profile preference",
                                    );
                                    return;
                                }
                                self.color_scheme_smoke_trace("cycled preference validated");
                                self.shutdown(event_loop);
                            } else {
                                let start = match self.active_color_scheme_preference() {
                                    Ok(start) => start,
                                    Err(error) => {
                                        self.fail(event_loop, error);
                                        return;
                                    }
                                };
                                match self.active_color_scheme_matches_window() {
                                    Ok(true) => {}
                                    Ok(false) => {
                                        self.fail(
                                            event_loop,
                                            "native color-scheme smoke did not consume the loaded active profile preference",
                                        );
                                        return;
                                    }
                                    Err(error) => {
                                        self.fail(event_loop, error);
                                        return;
                                    }
                                }
                                self.color_scheme_smoke_start = Some(start);
                                if let Err(error) = self.click_library_smoke_button(
                                    event_loop,
                                    ChromeAction::CycleColorScheme(start),
                                ) {
                                    self.fail(event_loop, error);
                                    return;
                                }
                                self.color_scheme_smoke_trace("preference cycled");
                                self.needs_redraw = true;
                                self.request_redraw();
                            }
                        } else if self.run_mode == RunMode::ExitAfterBookmarksPersistence {
                            if let Err(error) = self.run_bookmarks_persistence_smoke(event_loop) {
                                self.fail(event_loop, error);
                            }
                        } else if self.run_mode == RunMode::ExitAfterSessionRestorePersistence {
                            if let Err(error) =
                                self.run_session_restore_persistence_smoke(event_loop)
                            {
                                self.fail(event_loop, error);
                            }
                        } else if matches!(
                            self.run_mode,
                            RunMode::ExitAfterBookmarkToggleAdd
                                | RunMode::ExitAfterBookmarkToggleRemove
                        ) {
                            if let Err(error) = self.run_bookmark_toggle_smoke(event_loop) {
                                self.fail(event_loop, error);
                            }
                        } else if self.run_mode == RunMode::ExitAfterFirstPresentation {
                            self.shutdown(event_loop);
                        } else if self.run_mode == RunMode::ExitAfterTabActivation {
                            if let Err(error) = self.start_new_tab() {
                                self.fail(event_loop, error);
                            }
                        } else if self.run_mode == RunMode::ExitAfterTabClose {
                            let tab_count = self
                                .browser
                                .window(self.browser_window)
                                .map(|window| window.tabs().len())
                                .unwrap_or_default();
                            let result = if tab_count == 1 {
                                self.start_new_tab()
                            } else {
                                self.start_close_tab(event_loop)
                            };
                            if let Err(error) = result {
                                self.fail(event_loop, error);
                            }
                        } else if self.run_mode == RunMode::ExitAfterRapidTabActivation
                            && self.rapid_smoke_tabs.is_empty()
                        {
                            if let Err(error) = self.start_new_tab_with_activation(false) {
                                self.fail(event_loop, error);
                            }
                        } else if self.needs_redraw {
                            self.request_redraw();
                        }
                    }
                    Ok(FrameOutcome::SurfaceRecoveryNeeded(error)) => {
                        self.pending_scroll = None;
                        self.presented_document = None;
                        self.needs_redraw = true;
                        if let Err(recovery) = self.start_surface_recovery(permit) {
                            self.fail(
                                event_loop,
                                format!("{error}; surface recovery failed: {recovery}"),
                            );
                        }
                    }
                    Err(error) => self.fail(event_loop, error),
                }
            }
            WorkerEvent::SurfaceReplaced { target, result } => {
                if !self.pending_surface.complete_if_current(target) || !self.target_alive(target) {
                    return;
                }

                match result {
                    Ok(()) => {
                        self.needs_redraw = true;
                        let recovered = self.surface_recovery_permit.take();
                        if self.pending_target_permit.is_some() {
                            if let Err(error) = self.dispatch_pending_target_frame() {
                                self.fail(event_loop, error);
                            }
                        } else if let Some(permit) = recovered {
                            if let Err(error) = self.start_frame_with_permit(permit) {
                                self.fail(event_loop, error);
                            }
                        } else {
                            self.request_redraw();
                        }
                    }
                    Err(error) => {
                        self.surface_recovery_permit = None;
                        self.fail(event_loop, error);
                    }
                }
            }
        }
    }

    fn commit_initial_navigation(&mut self) -> Result<(), String> {
        let navigation = self
            .initial_navigation
            .ok_or_else(|| "initial browser navigation is already resolved".to_string())?;
        let commit = self
            .browser
            .commit_navigation(self.browser_window, self.tab, navigation, START_LOCATION)
            .map_err(|error| format!("failed to commit initial browser navigation: {error}"))?;
        let profile = self.active_profile_id()?;
        self.record_navigation_commit(profile, commit)?;
        self.initial_navigation = None;
        self.synchronize_session_restore()?;
        Ok(())
    }

    fn fail_initial_navigation(&mut self, message: &str) -> Result<(), String> {
        let Some(navigation) = self.initial_navigation else {
            return Ok(());
        };
        self.browser
            .fail_navigation(self.browser_window, self.tab, navigation, message)
            .map_err(|error| format!("failed to fail initial browser navigation: {error}"))?;
        self.initial_navigation = None;
        Ok(())
    }

    fn stop_initial_navigation(&mut self) -> Result<(), String> {
        let Some(navigation) = self.initial_navigation else {
            return Ok(());
        };
        let stopped = self
            .browser
            .stop_navigation(self.browser_window, self.tab)
            .map_err(|error| format!("failed to stop initial browser navigation: {error}"))?;
        match stopped {
            Some(intent) if intent.id() == navigation => {
                self.initial_navigation = None;
                Ok(())
            }
            Some(intent) => Err(format!(
                "stopped navigation {} instead of initial navigation {}",
                intent.id().get(),
                navigation.get()
            )),
            None => Err(format!(
                "initial navigation {} disappeared before shutdown",
                navigation.get()
            )),
        }
    }

    fn close_window_prompt_current(&self) -> bool {
        self.close_window_prompt
            .as_ref()
            .is_some_and(|(profile, prompt)| {
                self.active_profile_id().ok() == Some(*profile)
                    && self
                        .browser
                        .window(self.browser_window)
                        .is_some_and(|window| prompt.matches(window))
            })
    }

    fn reconcile_close_window_prompt(&mut self) {
        if self.close_window_prompt.is_some() && !self.close_window_prompt_current() {
            self.close_window_prompt = None;
            self.redraw_chrome();
        }
    }

    fn request_window_close(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        if self.shutdown_requested || self.close_window_prompt_current() {
            return Ok(());
        }
        self.cancel_history_clear_prompt();
        let window = self
            .browser
            .window(self.browser_window)
            .ok_or_else(|| "browser window is unavailable".to_string())?;
        let active = self.profile_runtime.active_profile();
        let enabled = active.is_none_or(|profile| profile.settings().confirm_close_multiple_tabs());
        if !enabled || window.tabs().len() <= 1 {
            self.shutdown(event_loop);
            return Ok(());
        }
        let Some(profile) = active.map(|profile| profile.id()) else {
            return Ok(());
        };
        let id = self
            .close_window_prompt_sequence
            .checked_add(1)
            .ok_or_else(|| "window close confirmation identity exhausted".to_string())?;
        let Some(prompt) = WindowClosePrompt::new(id, window, enabled) else {
            return Ok(());
        };
        self.close_window_prompt_sequence = id;
        self.close_window_prompt = Some((profile, prompt));
        self.pending_chrome_action = None;
        self.pending_scroll = None;
        self.cancel_library_name();
        self.cancel_address_edit()?;
        self.redraw_chrome();
        Ok(())
    }

    fn handle_window_close_action(
        &mut self,
        event_loop: &ActiveEventLoop,
        action: ChromeAction,
    ) -> Result<(), String> {
        let Some((_, prompt)) = &self.close_window_prompt else {
            return Ok(());
        };
        if !self.close_window_prompt_current()
            || !self.presented_chrome.as_ref().is_some_and(|frame| {
                self.chrome_context() == Some((frame.profile, frame.tab, frame.generation))
                    && self.current_chrome_layout() == Some(frame.layout)
                    && frame.close_window_prompt == Some(prompt.id)
                    && frame
                        .buttons
                        .iter()
                        .any(|button| button.enabled && button.action == action)
            })
        {
            return Ok(());
        }
        match action {
            ChromeAction::ConfirmWindowClose(id) if id == prompt.id => {
                self.shutdown(event_loop);
            }
            ChromeAction::CancelWindowClose(id) if id == prompt.id => {
                self.close_window_prompt = None;
                self.redraw_chrome();
            }
            _ => {}
        }
        Ok(())
    }

    fn begin_shutdown(&mut self) {
        if self.shutdown_requested {
            return;
        }
        self.close_window_prompt = None;
        self.history_clear_prompt = None;
        self.recently_closed_tabs.clear();
        self.library_name_editor = None;
        if self
            .pending_profile_catalog_discovery
            .as_ref()
            .is_some_and(|pending| !pending.submitted)
        {
            self.pending_profile_catalog_discovery = None;
        }
        if self
            .pending_profile_mutation
            .as_ref()
            .is_some_and(|pending| !pending.submitted)
        {
            self.pending_profile_mutation = None;
        }
        if let Some(intent) = self.pending_profile_selection_submission.take() {
            let selection = intent.id();
            if let Err(error) = self.profile_runtime.cancel_selection(selection)
                && self.fatal_error.is_none()
            {
                self.fatal_error = Some(format!(
                    "failed to cancel unsubmitted profile selection {} during shutdown: {error}",
                    selection.get()
                ));
            }
        }
        if let Some(prepared) = self.pending_profile_replacement.take() {
            let selection = prepared.selection();
            if let Err(error) = self.profile_runtime.cancel_selection(selection)
                && self.fatal_error.is_none()
            {
                self.fatal_error = Some(format!(
                    "failed to cancel pending profile replacement {} during shutdown: {error}",
                    selection.get()
                ));
            }
            debug_assert!(self.rejected_profile_lock.is_none());
            if self.rejected_profile_lock.is_none() {
                self.rejected_profile_lock = Some(prepared.into_profile_lock());
            }
        }
        self.shutdown_requested = true;
        if let Err(error) = self.stop_initial_navigation()
            && self.fatal_error.is_none()
        {
            self.fatal_error = Some(error);
        }
        self.pending_init.invalidate();
        self.pending_frame.invalidate();
        self.pending_surface.invalidate();
        self.pending_chrome_frame = None;
        self.presented_chrome = None;
        self.presented_document = None;
        self.pending_scroll = None;
        self.pending_chrome_action = None;
        self.address_cursor = None;
        self.pending_profile_session_reset.invalidate();
        self.pending_navigation_cancel = None;
        self.pending_navigation_dispatch = None;
        self.http_smoke_frame = None;
        self.pending_link = None;
        self.link_press = None;
        self.pending_target_permit = None;
        self.surface_recovery_permit = None;
        self.pending_tab_create = None;
        self.pending_view_close = None;
        self.rapid_smoke_tabs.clear();
        self.worker_ready = false;
        if let Some(worker) = self.worker.take() {
            worker.shutdown();
        }
        self.gpu = None;
        self.browser.close_window(self.browser_window);
        self.window = None;
        self.applied_color_scheme_preference = None;
    }

    fn finish_shutdown(&mut self, event_loop: &ActiveEventLoop) {
        self.profile_cycle_smoke_trace("event loop exit");
        drop(self.profile_worker.take());
        event_loop.exit();
    }

    fn shutdown(&mut self, event_loop: &ActiveEventLoop) {
        self.profile_cycle_smoke_trace("shutdown requested");
        self.begin_shutdown();
        if let Err(error) = self.drive_profile_saves(true) {
            if self.fatal_error.is_none() {
                self.fatal_error = Some(error);
            }
            self.finish_shutdown(event_loop);
            return;
        }
        match self.profile_flush_complete() {
            Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
            Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
            Err(error) => {
                if self.fatal_error.is_none() {
                    self.fatal_error = Some(error);
                }
                self.finish_shutdown(event_loop);
            }
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl std::fmt::Display) {
        let message = error.to_string();
        let failure = self.fail_initial_navigation(&message).err();
        if self.fatal_error.is_none() {
            self.fatal_error = Some(match failure {
                Some(failure) => format!("{message}; {failure}"),
                None => message,
            });
        }
        self.shutdown(event_loop);
    }
}

impl ApplicationHandler<WorkerEvent> for NativeShell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.profile_runtime.active_profile().is_none() {
            if let Err(error) = self.submit_initial_profile_selection() {
                self.fail(event_loop, error);
            }
            return;
        }

        if let Err(error) = self.initialize(event_loop) {
            self.fail(event_loop, error);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: WorkerEvent) {
        self.handle_worker_event(event_loop, event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if !self.shutdown_requested {
            self.reconcile_close_window_prompt();
            if let Err(error) = self.drive_profile_mutation() {
                self.fail(event_loop, error);
                return;
            }
            if let Err(error) = self.drive_profile_catalog_discovery() {
                self.fail(event_loop, error);
                return;
            }
            if let Err(error) = self.drive_pending_profile_selection_submission() {
                self.fail(event_loop, error);
                return;
            }
        }

        let flush = self.shutdown_requested || self.replacement_flush_requested();
        if let Err(error) = self.drive_profile_saves(flush) {
            self.fail(event_loop, error);
            return;
        }

        if self.shutdown_requested {
            match self.profile_flush_complete() {
                Ok(true) => self.continue_shutdown_after_profile_flush(event_loop),
                Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                Err(error) => self.fail(event_loop, error),
            }
            return;
        }

        if self.pending_profile_replacement.is_some() {
            match self.profile_flush_complete() {
                Ok(true) => self.continue_profile_replacement(event_loop),
                Ok(false) => event_loop.set_control_flow(ControlFlow::Wait),
                Err(error) => self.fail(event_loop, error),
            }
            return;
        }

        if self.replaced_profile_lock.is_some()
            || self.pending_profile_lock_release.is_some_and(|pending| {
                pending.purpose == ProfileLockReleasePurpose::ReplacedProfile
            })
        {
            self.continue_profile_replacement(event_loop);
            return;
        }

        if let Err(error) = self.drive_pending_chrome_action(event_loop) {
            self.fail(event_loop, error);
            return;
        }

        let save_pending = self.profile_runtime.pending_settings_save().is_some()
            || self
                .profile_runtime
                .pending_browsing_history_save()
                .is_some()
            || self.profile_runtime.pending_bookmarks_save().is_some()
            || self
                .profile_runtime
                .pending_session_restore_save()
                .is_some();
        let next_save_due = self.next_profile_save_due_millis();
        let control_flow = if save_pending {
            ControlFlow::Wait
        } else {
            next_save_due
                .and_then(|deadline| self.profile_clock.deadline(deadline))
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
        };
        event_loop.set_control_flow(control_flow);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.window.as_ref().map(|window| window.id()) != Some(window_id) {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                self.cancel_link_input();
                if let Err(error) = self.request_window_close(event_loop) {
                    self.fail(event_loop, error);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.cancel_link_input();
                self.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                self.cancel_link_input();
                if let Err(error) = self.handle_keyboard_input(event_loop, event, is_synthetic) {
                    self.fail(event_loop, error);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = Some((position.x, position.y));
                if self.link_press.is_some() && self.link_press != self.link_click_at_cursor() {
                    self.link_press = None;
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor_position = None;
                self.link_press = None;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Err(error) = self.handle_primary_press(event_loop) {
                    self.fail(event_loop, error);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                if let Err(error) = self.handle_primary_release() {
                    self.fail(event_loop, error);
                }
            }
            WindowEvent::MouseInput { .. } => self.cancel_link_input(),
            WindowEvent::MouseWheel { delta, .. } => {
                self.cancel_link_input();
                self.handle_web_wheel(delta);
            }
            WindowEvent::Focused(false) => {
                self.cancel_link_input();
                self.cancel_history_clear_prompt();
                self.pending_scroll = None;
                self.blur_library_filter();
                self.cancel_library_name();
                if let Err(error) = self.cancel_address_edit() {
                    self.fail(event_loop, error);
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.cancel_link_input();
                self.cancel_history_clear_prompt();
                self.library_name_editor = None;
                self.library_filter.blur();
                if !self.library_filter.text().is_empty()
                    && !self
                        .current_chrome_layout()
                        .is_some_and(|layout| layout.library_filter)
                {
                    self.library_filter.reset();
                    if let Err(error) = self.update_library_filter() {
                        self.fail(event_loop, error);
                        return;
                    }
                }
                self.presented_chrome = None;
                self.presented_document = None;
                self.pending_scroll = None;
                self.needs_redraw = true;
                if self.worker_ready
                    && !self.pending_frame.is_pending()
                    && !self.pending_surface.is_pending()
                {
                    self.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.start_frame() {
                    self.fail(event_loop, error);
                }
            }
            _ => {}
        }
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        drop(self.profile_worker.take());
        if let Some(worker) = self.worker.take() {
            worker.shutdown();
        }
        self.gpu = None;
    }
}

fn render_worker_main(
    init_target: AsyncTarget,
    initial_generation: PresentationGeneration,
    receiver: Receiver<WorkerCommand>,
    proxy: EventLoopProxy<WorkerEvent>,
    cancellation: CancellationToken,
) {
    let mut worker =
        match RenderWorker::initialize(init_target, initial_generation, cancellation.clone()) {
            Ok(worker) => worker,
            Err(error) => {
                let _ = proxy.send_event(WorkerEvent::GpuReady {
                    target: init_target,
                    result: Err(error),
                });
                return;
            }
        };

    if cancellation.is_cancelled() {
        return;
    }

    if proxy
        .send_event(WorkerEvent::GpuReady {
            target: init_target,
            result: Ok(Arc::clone(&worker.gpu)),
        })
        .is_err()
    {
        return;
    }

    loop {
        let command =
            if worker.has_pending_navigation() || worker.engine.has_pending_document_resources() {
                match receiver.recv_timeout(NAVIGATION_POLL_INTERVAL) {
                    Ok(command) => Some(command),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            } else {
                match receiver.recv() {
                    Ok(command) => Some(command),
                    Err(_) => return,
                }
            };

        if cancellation.is_cancelled() {
            return;
        }

        if let Some(command) = command {
            match command {
                WorkerCommand::AttachInitialSurface { target, surface } => {
                    let result = worker.attach_initial_surface(target, surface);
                    if proxy
                        .send_event(WorkerEvent::Initialized { target, result })
                        .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::CreateView { target } => {
                    let result = worker.create_view(target);
                    if proxy
                        .send_event(WorkerEvent::ViewCreated { target, result })
                        .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::CloseView { tab } => {
                    let result = worker.close_view(tab);
                    if proxy
                        .send_event(WorkerEvent::ViewClosed { tab, result })
                        .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::Render {
                    target,
                    permit,
                    chrome,
                    scroll,
                } => {
                    let result = worker.render(target, permit, &chrome, scroll);
                    if proxy
                        .send_event(WorkerEvent::FrameFinished {
                            target,
                            permit,
                            result,
                        })
                        .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::ReplaceSurface { target, surface } => {
                    let result = worker.replace_surface(target, surface);
                    if proxy
                        .send_event(WorkerEvent::SurfaceReplaced { target, result })
                        .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::PrepareLink { click } => {
                    let result = worker.prepare_link(click);
                    if proxy
                        .send_event(WorkerEvent::LinkPrepared { click, result })
                        .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::DiscardLink { click, prepared } => {
                    let result = worker
                        .engine
                        .discard_prepared_link_navigation(prepared)
                        .map_err(|error| error.to_string());
                    if proxy
                        .send_event(WorkerEvent::LinkDiscarded { click, result })
                        .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::BeginPreparedLink {
                    target,
                    click,
                    prepared,
                } => {
                    if proxy
                        .send_event(WorkerEvent::NavigationDispatchAccepted { target })
                        .is_err()
                    {
                        return;
                    }
                    if let Err(message) = worker.begin_prepared_link(target, click, prepared)
                        && proxy
                            .send_event(WorkerEvent::NavigationFinished {
                                target,
                                outcome: WorkerNavigationOutcome::InternalFailure { message },
                            })
                            .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::BeginNavigation { target, location } => {
                    // The single command slot is now free. Do not enqueue a redraw
                    // from the UI until the exact navigation dispatch is accepted.
                    if proxy
                        .send_event(WorkerEvent::NavigationDispatchAccepted { target })
                        .is_err()
                    {
                        return;
                    }
                    if location == START_LOCATION {
                        let outcome = match worker.load_local_navigation(target) {
                            Ok(()) => WorkerNavigationOutcome::Committed {
                                location,
                                status: 200,
                                source_bytes: EngineInternalPage::Start.source_bytes(),
                            },
                            Err(message) => WorkerNavigationOutcome::InternalFailure { message },
                        };
                        if proxy
                            .send_event(WorkerEvent::NavigationFinished { target, outcome })
                            .is_err()
                        {
                            return;
                        }
                    } else if let Err(message) = worker.begin_navigation(target, location)
                        && proxy
                            .send_event(WorkerEvent::NavigationFinished {
                                target,
                                outcome: WorkerNavigationOutcome::InternalFailure { message },
                            })
                            .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::CancelNavigation { target } => {
                    let result = worker.cancel_navigation(target);
                    if proxy
                        .send_event(WorkerEvent::NavigationCancelFinished { target, result })
                        .is_err()
                    {
                        return;
                    }
                }
                WorkerCommand::ResetProfileSession { target, generation } => {
                    let result = worker.reset_profile_session(target, generation);
                    if proxy
                        .send_event(WorkerEvent::ProfileSessionReset { target, result })
                        .is_err()
                    {
                        return;
                    }
                }
            }
        }

        if cancellation.is_cancelled() {
            return;
        }
        for (target, outcome) in worker.poll_navigations() {
            if proxy
                .send_event(WorkerEvent::NavigationFinished { target, outcome })
                .is_err()
            {
                return;
            }
        }
        let result = match worker.engine.poll_document_resources() {
            Ok(Some((document, destination))) => {
                if document.tab() == worker.tab {
                    worker.last_viewport = None;
                }
                Some(Ok((document, destination)))
            }
            Ok(None) => None,
            Err(error) => Some(Err(error.to_string())),
        };
        if let Some(result) = result
            && proxy
                .send_event(WorkerEvent::DocumentResourceFinished { result })
                .is_err()
        {
            return;
        }
    }
}

struct RenderWorker {
    window: BrowserWindowId,
    tab: TabId,
    presentation_generation: PresentationGeneration,
    engine: EngineHost,
    gpu: Arc<WindowsGpuDevice>,
    content: Option<WebContentSurface>,
    cancellation: CancellationToken,
    last_request_id: u64,
    last_viewport: Option<Viewport>,
    pending_navigations: BTreeMap<TabId, PendingWorkerNavigation>,
    committed_navigations: BTreeMap<TabId, NavigationId>,
}

impl RenderWorker {
    fn initialize(
        init_target: AsyncTarget,
        initial_generation: PresentationGeneration,
        cancellation: CancellationToken,
    ) -> Result<Self, String> {
        let window = init_target.window();
        let tab = init_target.tab();
        let mut engine =
            EngineHost::new().map_err(|error| format!("failed to initialize Rarog: {error}"))?;
        engine
            .create_view(tab)
            .map_err(|error| format!("failed to create Rarog View: {error}"))?;
        engine
            .load_internal_page(tab, EngineInternalPage::Start)
            .map_err(|error| format!("failed to load Z1 start fixture: {error}"))?;

        if cancellation.is_cancelled() {
            return Err("render worker initialization was cancelled".into());
        }

        let gpu = Arc::new(
            block_on(WindowsGpuDevice::request())
                .map_err(|error| format!("failed to initialize DX12 device: {error}"))?,
        );
        if cancellation.is_cancelled() {
            return Err("render worker initialization was cancelled".into());
        }

        Ok(Self {
            window,
            tab,
            presentation_generation: initial_generation,
            engine,
            gpu,
            content: None,
            cancellation,
            last_request_id: init_target.request().get(),
            last_viewport: None,
            pending_navigations: BTreeMap::new(),
            committed_navigations: BTreeMap::new(),
        })
    }

    fn attach_initial_surface(
        &mut self,
        target: AsyncTarget,
        surface: WindowsGpuSurface,
    ) -> Result<(), String> {
        self.ensure_active()?;

        if target.window() != self.window
            || target.tab() != self.tab
            || target.request().get() != self.last_request_id
            || self.content.is_some()
        {
            return Err(format!(
                "invalid initial surface attachment for request {} window {} tab {}",
                target.request().get(),
                target.window().get(),
                target.tab().get()
            ));
        }

        self.content = Some(WebContentSurface::new(self.gpu.as_ref(), surface)?);
        Ok(())
    }

    fn create_view(&mut self, target: AsyncTarget) -> Result<(), String> {
        self.ensure_active()?;
        self.validate_new_request(target)?;
        if self.engine.has_view(target.tab()) {
            return Err(format!(
                "tab {} already has a live Rarog View",
                target.tab().get()
            ));
        }

        self.engine.create_view(target.tab()).map_err(|error| {
            format!(
                "failed to create Rarog View for tab {}: {error}",
                target.tab().get()
            )
        })?;
        if let Err(error) = self
            .engine
            .load_internal_page(target.tab(), EngineInternalPage::Start)
        {
            let _ = self.engine.close_view(target.tab());
            return Err(format!(
                "failed to load start document for tab {}: {error}",
                target.tab().get()
            ));
        }
        Ok(())
    }

    fn close_view(&mut self, tab: TabId) -> Result<(), String> {
        self.ensure_active()?;
        if tab == self.tab {
            return Err(format!(
                "cannot retire currently presented Rarog View for tab {}",
                tab.get()
            ));
        }
        self.pending_navigations.remove(&tab);
        self.committed_navigations.remove(&tab);
        if !self.engine.close_view(tab).map_err(|error| {
            format!("failed to retire Rarog View for tab {}: {error}", tab.get())
        })? {
            return Err(format!(
                "cannot retire missing Rarog View for tab {}",
                tab.get()
            ));
        }
        Ok(())
    }

    fn reset_profile_session(
        &mut self,
        target: AsyncTarget,
        generation: PresentationGeneration,
    ) -> Result<(), String> {
        self.ensure_active()?;
        if self.has_pending_navigation() {
            return Err("cannot reset profile session while navigation is pending".into());
        }
        if target.request().get() <= self.last_request_id {
            return Err(format!(
                "stale profile reset request {} targeted window {} tab {}",
                target.request().get(),
                target.window().get(),
                target.tab().get()
            ));
        }
        self.last_request_id = target.request().get();

        let mut engine =
            EngineHost::new().map_err(|error| format!("failed to reset Rarog: {error}"))?;
        engine
            .create_view(target.tab())
            .map_err(|error| format!("failed to create fresh profile View: {error}"))?;
        engine
            .load_internal_page(target.tab(), EngineInternalPage::Start)
            .map_err(|error| format!("failed to load fresh profile start document: {error}"))?;

        self.engine = engine;
        self.pending_navigations.clear();
        self.committed_navigations.clear();
        self.window = target.window();
        self.tab = target.tab();
        self.presentation_generation = generation;
        self.last_viewport = None;
        self.content
            .as_mut()
            .ok_or_else(|| "Web content surface is not initialized".to_string())?
            .reset_for_view_switch(self.gpu.as_ref());
        Ok(())
    }

    fn load_local_navigation(&mut self, target: WorkerNavigationTarget) -> Result<(), String> {
        self.ensure_active()?;
        if target.window != self.window || !self.engine.has_view(target.tab) {
            return Err(format!(
                "local navigation {} targeted unavailable window {} tab {}",
                target.navigation.get(),
                target.window.get(),
                target.tab.get()
            ));
        }
        Self::load_start_document(&mut self.engine, &mut self.pending_navigations, target.tab)?;
        self.committed_navigations.remove(&target.tab);
        Ok(())
    }

    fn load_start_document(
        engine: &mut EngineHost,
        pending_navigations: &mut BTreeMap<TabId, PendingWorkerNavigation>,
        tab: TabId,
    ) -> Result<(), String> {
        let result = engine.load_internal_page(tab, EngineInternalPage::Start);
        pending_navigations.remove(&tab);
        result
            .map(|_| ())
            .map_err(|error| format!("failed to reload local start document: {error}"))
    }

    fn begin_navigation(
        &mut self,
        target: WorkerNavigationTarget,
        location: String,
    ) -> Result<(), String> {
        self.ensure_active()?;
        if target.window != self.window || !self.engine.has_view(target.tab) {
            return Err(format!(
                "navigation {} targeted unavailable window {} tab {}",
                target.navigation.get(),
                target.window.get(),
                target.tab.get()
            ));
        }

        let previous = self.pending_navigations.get(&target.tab).copied();
        let request = match self.engine.begin_navigation(target.tab, location) {
            Ok(Some(request)) => request,
            Ok(None) => {
                self.pending_navigations.remove(&target.tab);
                if let Some(previous) = previous {
                    let _ = self.engine.cancel_navigation(previous.engine);
                }
                return Err("Rarog declined the browser navigation".into());
            }
            Err(error) => {
                self.pending_navigations.remove(&target.tab);
                if let Some(previous) = previous {
                    let _ = self.engine.cancel_navigation(previous.engine);
                }
                return Err(format!("failed to begin Rarog navigation: {error}"));
            }
        };
        self.pending_navigations.insert(
            target.tab,
            PendingWorkerNavigation {
                target,
                engine: request,
            },
        );
        Ok(())
    }

    fn link_presentation_matches(&self, click: LinkClick) -> bool {
        let context = click.context;
        self.tab == context.document.tab()
            && self.presentation_generation == context.generation
            && self.last_viewport
                == Some(Viewport::new(
                    context.layout.width,
                    context.layout.content_height(),
                ))
            && !self.pending_navigations.contains_key(&self.tab)
            && click.x < context.layout.width
            && click.y < context.layout.content_height()
    }

    fn prepare_link(&mut self, click: LinkClick) -> Result<Option<PreparedLinkNavigation>, String> {
        self.ensure_active()?;
        if !self.link_presentation_matches(click) {
            return Ok(None);
        }
        self.engine
            .prepare_painted_link_navigation(
                click.context.document,
                rarog_types::Point {
                    x: click.x as f32,
                    y: click.y as f32,
                },
            )
            .map_err(|error| error.to_string())
    }

    fn begin_prepared_link(
        &mut self,
        target: WorkerNavigationTarget,
        click: LinkClick,
        prepared: PreparedLinkNavigation,
    ) -> Result<(), String> {
        self.ensure_active()?;
        if target.window != self.window
            || target.tab != self.tab
            || target.profile != click.context.profile
            || prepared.authority() != click.context.document
            || !self.link_presentation_matches(click)
        {
            self.engine
                .discard_prepared_link_navigation(prepared)
                .map_err(|error| error.to_string())?;
            return Err("prepared link targeted a stale browser presentation".into());
        }
        let request = self
            .engine
            .accept_prepared_link_navigation(prepared)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "prepared Rarog link is no longer current".to_string())?;
        self.pending_navigations.insert(
            target.tab,
            PendingWorkerNavigation {
                target,
                engine: request,
            },
        );
        Ok(())
    }

    fn cancel_navigation(&mut self, target: WorkerNavigationTarget) -> Result<bool, String> {
        self.ensure_active()?;
        let Some(pending) = self.pending_navigations.get(&target.tab).copied() else {
            return Ok(false);
        };
        if pending.target != target {
            return Ok(false);
        }

        self.pending_navigations.remove(&target.tab);
        self.engine
            .cancel_navigation(pending.engine)
            .map_err(|error| format!("failed to cancel Rarog navigation: {error}"))
    }

    fn has_pending_navigation(&self) -> bool {
        !self.pending_navigations.is_empty()
    }

    fn poll_navigations(&mut self) -> Vec<(WorkerNavigationTarget, WorkerNavigationOutcome)> {
        let tabs: Vec<_> = self.pending_navigations.keys().copied().collect();
        let mut completed = Vec::new();

        for tab in tabs {
            let Some(pending) = self.pending_navigations.get(&tab).copied() else {
                continue;
            };
            let outcome = match self.engine.poll_navigation(pending.engine) {
                Ok(EngineNavigationPoll::Pending) => continue,
                Ok(EngineNavigationPoll::Committed {
                    location,
                    status,
                    source_bytes,
                }) => {
                    self.committed_navigations
                        .insert(tab, pending.target.navigation);
                    WorkerNavigationOutcome::Committed {
                        location,
                        status,
                        source_bytes,
                    }
                }
                Ok(EngineNavigationPoll::Failed { message }) => {
                    WorkerNavigationOutcome::Failed { message }
                }
                Ok(EngineNavigationPoll::Stale) => WorkerNavigationOutcome::Stale,
                Err(error) => WorkerNavigationOutcome::InternalFailure {
                    message: format!("Rarog navigation polling failed: {error}"),
                },
            };
            if self
                .pending_navigations
                .get(&tab)
                .is_some_and(|current| current.target == pending.target)
            {
                self.pending_navigations.remove(&tab);
                completed.push((pending.target, outcome));
            }
        }

        completed
    }

    fn replace_surface(
        &mut self,
        target: AsyncTarget,
        surface: WindowsGpuSurface,
    ) -> Result<(), String> {
        self.ensure_active()?;
        self.validate_new_request(target)?;
        if target.tab() != self.tab {
            return Err(format!(
                "surface recovery targeted tab {} while presentation belongs to tab {}",
                target.tab().get(),
                self.tab.get()
            ));
        }
        let content = self
            .content
            .as_mut()
            .ok_or_else(|| "Web content surface is not initialized".to_string())?;
        content.replace_surface(self.gpu.as_ref(), surface);
        self.last_viewport = None;
        self.engine
            .request_frame(self.tab, EngineFrameCause::Explicit)
            .map_err(|error| format!("failed to schedule recovery frame: {error}"))
    }

    fn render(
        &mut self,
        target: AsyncTarget,
        permit: PresentationFramePermit,
        chrome: &ChromeFrame,
        scroll: Option<PendingScroll>,
    ) -> Result<FrameOutcome, String> {
        self.ensure_active()?;
        self.validate_new_request(target)?;
        self.prepare_presentation(target, permit)?;
        if chrome.tab != permit.tab() || chrome.generation != permit.generation() {
            return Err("render worker received chrome for a different presentation".into());
        }
        let viewport = Viewport::new(chrome.layout.width, chrome.layout.content_height());
        let source = self
            .engine
            .committed_document_source(self.tab)
            .map_err(|error| error.to_string())?;
        let document = source.as_ref().map(|source| source.authority());
        let scroll = scroll.filter(|scroll| {
            matches!(permit, PresentationFramePermit::Current(_))
                && scroll.context.matches(chrome)
                && document == Some(scroll.context.document)
                && self.last_viewport == Some(viewport)
        });
        let scroll_changed = if let Some(scroll) = scroll {
            self.engine
                .scroll_root_for_document(self.tab, scroll.context.document, scroll.delta_y)
                .map_err(|error| format!("Rarog root scroll failed: {error}"))?
        } else {
            false
        };
        let info = PresentedFrame {
            document,
            title: None,
            scroll_changed,
            rendered: false,
        };
        let origin = if let Some(source) = source {
            source.origin().ascii_serialization()
        } else if self
            .engine
            .committed_internal_page_authority(self.tab)
            .map_err(|error| error.to_string())?
            .is_some()
        {
            "Zorya start page".to_owned()
        } else {
            "No committed document".to_owned()
        };

        let content = self
            .content
            .as_mut()
            .ok_or_else(|| "Web content surface is not initialized".to_string())?;
        content.ensure_size(
            self.gpu.as_ref(),
            Viewport::new(chrome.layout.width, chrome.layout.height),
        )?;

        if self
            .last_viewport
            .is_some_and(|previous| previous != viewport)
        {
            self.engine
                .request_frame(self.tab, EngineFrameCause::Resize)
                .map_err(|error| format!("failed to schedule resize frame: {error}"))?;
        }

        let request = self
            .engine
            .begin_frame(self.tab)
            .map_err(|error| format!("failed to begin Rarog frame: {error}"))?;

        let outcome = match request {
            Some(request) => self.render_engine_frame(request, viewport, chrome, &origin, info)?,
            None if self.cancellation.is_cancelled() => {
                return Err("render worker was cancelled before presentation".into());
            }
            None => match self
                .content
                .as_mut()
                .expect("content checked before frame scheduling")
                .present_retained(self.gpu.as_ref(), chrome, &origin)
            {
                Ok(()) => FrameOutcome::Presented(info),
                Err(PresentationError::Surface(error)) => {
                    FrameOutcome::SurfaceRecoveryNeeded(error)
                }
                Err(PresentationError::Fatal(error)) => return Err(error),
            },
        };

        if matches!(&outcome, FrameOutcome::Presented(_)) {
            self.last_viewport = Some(viewport);
        }
        Ok(outcome)
    }

    fn render_engine_frame(
        &mut self,
        request: EngineFrameRequest,
        viewport: Viewport,
        chrome: &ChromeFrame,
        origin: &str,
        mut info: PresentedFrame,
    ) -> Result<FrameOutcome, String> {
        let cancellation = self.cancellation.clone();
        let presentation = {
            let engine = &mut self.engine;
            let content = self
                .content
                .as_mut()
                .ok_or_else(|| "Web content surface is not initialized".to_string())?;

            match engine.render_frame(request, viewport) {
                Ok(_) if cancellation.is_cancelled() => Err(PresentationError::Fatal(
                    "render worker was cancelled before presentation".into(),
                )),
                Ok(frame) => content.present_frame(
                    frame.rarog_frame(),
                    viewport,
                    self.gpu.as_ref(),
                    chrome,
                    origin,
                ),
                Err(error) => Err(PresentationError::Fatal(format!(
                    "Rarog frame render failed: {error}"
                ))),
            }
        };

        match presentation {
            Ok(()) => {
                self.engine
                    .complete_frame(request)
                    .map_err(|error| format!("failed to complete Rarog frame request: {error}"))?;
                info.rendered = true;
                if info.document.is_some()
                    && let Some(navigation) = self.committed_navigations.get(&self.tab).copied()
                {
                    let title = self
                        .engine
                        .committed_document_title(self.tab)
                        .map_err(|error| error.to_string())?;
                    info.title = Some((navigation, title));
                }
                Ok(FrameOutcome::Presented(info))
            }
            Err(error) => {
                if let Err(discard) = self.engine.discard_frame(request) {
                    return Err(format!(
                        "{}; failed to discard Rarog frame request: {discard}",
                        error.message()
                    ));
                }

                match error {
                    PresentationError::Surface(error) => {
                        Ok(FrameOutcome::SurfaceRecoveryNeeded(error))
                    }
                    PresentationError::Fatal(error) => Err(error),
                }
            }
        }
    }

    fn ensure_active(&self) -> Result<(), String> {
        if self.cancellation.is_cancelled() {
            Err("render worker is cancelled".into())
        } else {
            Ok(())
        }
    }

    fn validate_new_request(&mut self, target: AsyncTarget) -> Result<(), String> {
        if target.window() != self.window || target.request().get() <= self.last_request_id {
            return Err(format!(
                "stale worker request {} targeted window {} tab {}",
                target.request().get(),
                target.window().get(),
                target.tab().get()
            ));
        }

        self.last_request_id = target.request().get();
        Ok(())
    }

    fn prepare_presentation(
        &mut self,
        target: AsyncTarget,
        permit: PresentationFramePermit,
    ) -> Result<(), String> {
        if permit.tab() != target.tab() {
            return Err(format!(
                "presentation permit for tab {} was used with worker target tab {}",
                permit.tab().get(),
                target.tab().get()
            ));
        }

        match permit {
            PresentationFramePermit::Current(current) => {
                if current.tab() != self.tab || current.generation() != self.presentation_generation
                {
                    return Err(format!(
                        "stale current-frame permit for tab {} generation {} while worker presents tab {} generation {}",
                        current.tab().get(),
                        current.generation().get(),
                        self.tab.get(),
                        self.presentation_generation.get()
                    ));
                }
            }
            PresentationFramePermit::Target(target_permit) => {
                if target_permit.generation() < self.presentation_generation {
                    return Err(format!(
                        "stale target-frame permit for tab {} generation {}; worker generation is {}",
                        target_permit.tab().get(),
                        target_permit.generation().get(),
                        self.presentation_generation.get()
                    ));
                }

                if target_permit.generation() == self.presentation_generation {
                    if target_permit.tab() != self.tab {
                        return Err(format!(
                            "target-frame permit generation {} names tab {} while worker presents tab {}",
                            target_permit.generation().get(),
                            target_permit.tab().get(),
                            self.tab.get()
                        ));
                    }
                    return Ok(());
                }

                if !self.engine.has_view(target_permit.tab()) {
                    return Err(format!(
                        "target-frame permit names tab {} without a live Rarog View",
                        target_permit.tab().get()
                    ));
                }

                self.engine
                    .request_frame(target_permit.tab(), EngineFrameCause::Explicit)
                    .map_err(|error| {
                        format!(
                            "failed to schedule first presentation frame for tab {}: {error}",
                            target_permit.tab().get()
                        )
                    })?;
                self.content
                    .as_mut()
                    .ok_or_else(|| "Web content surface is not initialized".to_string())?
                    .reset_for_view_switch(self.gpu.as_ref());
                self.tab = target_permit.tab();
                self.presentation_generation = target_permit.generation();
                self.last_viewport = None;
            }
        }

        Ok(())
    }
}

enum PresentationError {
    Surface(String),
    Fatal(String),
}

impl From<WindowsGpuError> for PresentationError {
    fn from(error: WindowsGpuError) -> Self {
        match error.surface_recovery() {
            Some(
                WindowsSurfaceRecovery::Retry
                | WindowsSurfaceRecovery::Reconfigure
                | WindowsSurfaceRecovery::Recreate,
            ) => Self::Surface(format!("Web content surface acquisition failed: {error}")),
            Some(WindowsSurfaceRecovery::Fatal) | None => {
                Self::Fatal(format!("Web content presentation failed: {error}"))
            }
        }
    }
}

impl PresentationError {
    fn message(&self) -> &str {
        match self {
            Self::Surface(message) | Self::Fatal(message) => message,
        }
    }
}

struct WebContentSurface {
    surface: WindowsGpuSurface,
    backend: WgpuCompositorBackend,
    planner: FramePlanner,
    chrome: ChromeRenderer,
}

impl WebContentSurface {
    fn new(gpu: &WindowsGpuDevice, surface: WindowsGpuSurface) -> Result<Self, String> {
        Ok(Self {
            surface,
            backend: gpu.compositor_backend(),
            planner: Self::new_planner(),
            chrome: ChromeRenderer::new(gpu)?,
        })
    }

    fn replace_surface(&mut self, gpu: &WindowsGpuDevice, surface: WindowsGpuSurface) {
        self.surface = surface;
        self.reset_for_view_switch(gpu);
    }

    fn reset_for_view_switch(&mut self, gpu: &WindowsGpuDevice) {
        self.backend = gpu.compositor_backend();
        self.planner = Self::new_planner();
        self.chrome.reset();
    }

    fn new_planner() -> FramePlanner {
        let surface_id = SurfaceId::new(1).expect("Z1 Web content surface id is non-zero");
        FramePlanner::new(surface_id)
    }

    fn ensure_size(&mut self, gpu: &WindowsGpuDevice, viewport: Viewport) -> Result<(), String> {
        if self.surface.width() == viewport.width() && self.surface.height() == viewport.height() {
            return Ok(());
        }

        self.surface
            .resize(gpu, viewport.width(), viewport.height())
            .map_err(|error| format!("Web content surface resize failed: {error}"))
    }

    fn plan_document_frame(
        planner: &mut FramePlanner,
        frame: &rarog_engine::ViewFrame<'_>,
        size: SurfaceSize,
    ) -> Result<FrameDecision, rarog_compositor::FramePlannerError> {
        // Initial damage has no relationship to the previous document's pixels.
        if matches!(frame.status, rarog_engine::FrameStatus::Initial)
            && planner.pending_frame().is_none()
        {
            *planner = Self::new_planner();
        }
        frame.plan_compositor_frame(planner, size)
    }

    fn present_frame(
        &mut self,
        frame: &rarog_engine::ViewFrame<'_>,
        viewport: Viewport,
        gpu: &WindowsGpuDevice,
        chrome: &ChromeFrame,
        origin: &str,
    ) -> Result<(), PresentationError> {
        let decision = Self::plan_document_frame(
            &mut self.planner,
            frame,
            SurfaceSize::new(viewport.width(), viewport.height()),
        )
        .map_err(|error| {
            PresentationError::Fatal(format!("failed to plan compositor frame: {error}"))
        })?;

        match decision {
            FrameDecision::Noop => self.present_retained(gpu, chrome, origin),
            FrameDecision::Suspended { .. } => Ok(()),
            FrameDecision::Submit(plan) => {
                let id = plan.id();
                if let Err(error) = self.backend.submit(FrameSubmission {
                    plan: &plan,
                    display_list: frame.display_list,
                    image_resources: Some(frame.image_resources),
                    viewport_translation: frame.viewport_translation,
                    clear_color: frame.clear_color,
                }) {
                    return Err(self.discard_plan_or_fatal(
                        id,
                        PresentationError::Fatal(format!(
                            "failed to submit compositor frame: {error}"
                        )),
                    ));
                }

                if let Err(error) = self.present_surface(gpu, chrome, origin) {
                    return Err(self.discard_plan_or_fatal(id, error));
                }

                if let Err(error) = self.planner.complete(id) {
                    let completion = PresentationError::Fatal(format!(
                        "failed to complete compositor frame: {error}"
                    ));
                    return Err(self.discard_plan_or_fatal(id, completion));
                }
                Ok(())
            }
        }
    }

    fn present_retained(
        &mut self,
        gpu: &WindowsGpuDevice,
        chrome: &ChromeFrame,
        origin: &str,
    ) -> Result<(), PresentationError> {
        self.present_surface(gpu, chrome, origin)
    }

    fn present_surface(
        &mut self,
        gpu: &WindowsGpuDevice,
        chrome: &ChromeFrame,
        origin: &str,
    ) -> Result<(), PresentationError> {
        let texture = self.backend.texture().ok_or_else(|| {
            PresentationError::Fatal("Rarog has no current Web staging texture".into())
        })?;
        let size = texture.size();
        if size.width != chrome.layout.width || size.height != chrome.layout.content_height() {
            return Err(PresentationError::Fatal(
                "Web texture does not match the isolated content viewport".into(),
            ));
        }
        self.chrome
            .present(gpu, &self.surface, texture, chrome, origin)
            .map_err(PresentationError::from)
    }

    fn discard_plan_or_fatal(
        &mut self,
        id: rarog_compositor::FrameId,
        error: PresentationError,
    ) -> PresentationError {
        match self.planner.discard(id) {
            Ok(()) => error,
            Err(discard) => PresentationError::Fatal(format!(
                "{}; failed to discard compositor frame: {discard}",
                error.message()
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PreparedProfile, ProfileCatalog, ProfileCatalogCreateIntent};
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn only_recoverable_rarog_surface_errors_request_recovery() {
        for action in [
            WindowsSurfaceRecovery::Retry,
            WindowsSurfaceRecovery::Reconfigure,
            WindowsSurfaceRecovery::Recreate,
        ] {
            assert!(matches!(
                PresentationError::from(WindowsGpuError::Surface(action)),
                PresentationError::Surface(_)
            ));
        }
        for error in [
            WindowsGpuError::Surface(WindowsSurfaceRecovery::Fatal),
            WindowsGpuError::UnsupportedSurface,
        ] {
            assert!(matches!(
                PresentationError::from(error),
                PresentationError::Fatal(_)
            ));
        }
    }

    static NEXT_PROFILE_ROOT: AtomicU64 = AtomicU64::new(1);

    struct TestProfileRoot(PathBuf);

    impl TestProfileRoot {
        fn new() -> Self {
            let id = NEXT_PROFILE_ROOT.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "zorya-windows-profile-history-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            Self(root)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TestProfileRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn active_profile_runtime() -> (TestProfileRoot, ProfileRuntime) {
        let root = TestProfileRoot::new();
        let mut runtime = ProfileRuntime::new();
        let intent = runtime.begin_selection(root.path()).unwrap().into_intent();
        let prepared = PreparedProfile::load(&intent).unwrap();
        runtime.commit_selection(prepared).unwrap();
        (root, runtime)
    }

    fn committed_navigation(location: &str) -> BrowserNavigationCommit {
        let mut browser = BrowserApp::bootstrap().unwrap();
        let window = browser.windows().next().unwrap().id();
        let tab = browser.window(window).unwrap().active_tab_id().unwrap();
        let navigation = browser
            .begin_navigation(window, tab, location)
            .unwrap()
            .intent()
            .id();
        browser
            .commit_navigation(window, tab, navigation, location)
            .unwrap()
    }

    #[test]
    fn restored_materialization_rejects_stale_or_wrong_targets_without_losing_location() {
        let mut browser = BrowserApp::bootstrap().unwrap();
        let window = browser.windows().next().unwrap().id();
        let source = browser.window(window).unwrap().active_tab_id().unwrap();
        let restored = browser.create_tab(window).unwrap();
        let location = "https://example.test/restored";
        let navigation = browser
            .begin_navigation(window, restored, location)
            .unwrap()
            .intent()
            .id();
        browser
            .commit_navigation(window, restored, navigation, location)
            .unwrap();
        let other_window = browser.create_window().unwrap();

        let start = browser.begin_tab_activation(window, restored).unwrap();
        let action = RestoredTabAction::Activate(start);
        assert!(action.is_current(&browser, window, source));
        assert!(!action.is_current(&browser, window, restored));
        assert!(!action.is_current(&browser, other_window, source));
        browser
            .cancel_tab_activation(window, start.intent().id())
            .unwrap();
        assert!(!action.is_current(&browser, window, source));

        let TabCloseStart::ActiveWithFallback(close) =
            browser.begin_tab_close(window, source).unwrap()
        else {
            panic!("expected active close with a restored fallback");
        };
        let fallback = RestoredTabAction::CloseFallback(close);
        assert!(fallback.is_current(&browser, window, source));
        assert!(!action.is_current(&browser, window, source));
        browser
            .cancel_tab_activation(window, close.activation().intent().id())
            .unwrap();
        assert!(!fallback.is_current(&browser, window, source));

        let window = browser.window(window).unwrap();
        assert_eq!(window.active_tab_id(), Some(source));
        assert_eq!(window.tabs().len(), 2);
        assert_eq!(
            window
                .tab(restored)
                .unwrap()
                .navigation()
                .display_location(),
            Some(location)
        );
    }

    #[test]
    fn local_start_document_supersedes_pending_worker_navigation() {
        let (_root, runtime) = active_profile_runtime();
        let profile = runtime.active_profile().unwrap().id();
        let mut browser = BrowserApp::bootstrap().unwrap();
        let window = browser.windows().next().unwrap().id();
        let tab = browser.window(window).unwrap().active_tab_id().unwrap();
        let mut engine = EngineHost::new().unwrap();
        engine.create_view(tab).unwrap();
        engine
            .load_internal_page(tab, EngineInternalPage::Start)
            .unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let location = format!("http://{}/pending", listener.local_addr().unwrap());
        let navigation = browser
            .begin_navigation(window, tab, &location)
            .unwrap()
            .intent()
            .id();
        let request = engine.begin_navigation(tab, location).unwrap().unwrap();
        let target = WorkerNavigationTarget::new(window, tab, navigation, profile);
        let mut pending = BTreeMap::from([(
            tab,
            PendingWorkerNavigation {
                target,
                engine: request,
            },
        )]);

        RenderWorker::load_start_document(&mut engine, &mut pending, tab).unwrap();

        assert!(pending.is_empty());
        assert!(matches!(
            engine.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Stale
        ));
        assert!(
            engine
                .committed_internal_page_authority(tab)
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn replacing_document_in_same_view_requires_full_presentation() {
        let browser = BrowserApp::bootstrap().unwrap();
        let window = browser.windows().next().unwrap().id();
        let tab = browser.window(window).unwrap().active_tab_id().unwrap();
        let mut engine = EngineHost::new().unwrap();
        engine.create_view(tab).unwrap();
        let mut planner = WebContentSurface::new_planner();
        let viewport = Viewport::new(320, 240);
        let size = SurfaceSize::new(viewport.width(), viewport.height());

        for html in ["<p>Domains</p>", "<p>Other document</p>", ""] {
            engine.load_local_html(tab, html).unwrap();
            let request = engine.begin_frame(tab).unwrap().unwrap();
            let rendered = engine.render_frame(request, viewport).unwrap();
            let frame = rendered.rarog_frame();
            assert!(matches!(frame.status, rarog_engine::FrameStatus::Initial));
            let FrameDecision::Submit(plan) =
                WebContentSurface::plan_document_frame(&mut planner, frame, size).unwrap()
            else {
                panic!("document replacement must submit a frame");
            };
            assert_eq!(plan.update_kind(), rarog_compositor::FrameUpdateKind::Full);
            assert_eq!(plan.damage(), &[size.rect()]);
            planner.complete(plan.id()).unwrap();
            engine.complete_frame(request).unwrap();
        }

        engine
            .request_frame(tab, EngineFrameCause::Explicit)
            .unwrap();
        let request = engine.begin_frame(tab).unwrap().unwrap();
        let rendered = engine.render_frame(request, viewport).unwrap();
        let frame = rendered.rarog_frame();
        assert!(matches!(
            frame.status,
            rarog_engine::FrameStatus::Incremental(_)
        ));
        assert!(matches!(
            WebContentSurface::plan_document_frame(&mut planner, frame, size).unwrap(),
            FrameDecision::Noop
        ));
        engine.complete_frame(request).unwrap();
    }

    #[test]
    fn native_window_theme_maps_typed_profile_preference() {
        assert_eq!(native_window_theme(ColorSchemePreference::System), None);
        assert_eq!(
            native_window_theme(ColorSchemePreference::Light),
            Some(Theme::Light)
        );
        assert_eq!(
            native_window_theme(ColorSchemePreference::Dark),
            Some(Theme::Dark)
        );
    }

    #[test]
    fn profiles_root_is_stable_under_local_app_data() {
        let local_app_data = OsString::from(r"C:\Users\Zorya\AppData\Local");
        let root = profiles_root_from_local_app_data(Some(local_app_data)).unwrap();

        assert_eq!(
            root,
            PathBuf::from(r"C:\Users\Zorya\AppData\Local")
                .join(PRODUCT_DATA_DIRECTORY)
                .join(PROFILES_DIRECTORY)
        );
    }

    #[test]
    fn profile_cycle_uses_catalog_order_and_wraps_by_persisted_identity() {
        let catalog_root = TestProfileRoot::new();
        ProfileCatalogCreateIntent::new(catalog_root.path(), "First")
            .unwrap()
            .execute()
            .unwrap();
        ProfileCatalogCreateIntent::new(catalog_root.path(), "Second")
            .unwrap()
            .execute()
            .unwrap();
        ProfileCatalogCreateIntent::new(catalog_root.path(), "Third")
            .unwrap()
            .execute()
            .unwrap();

        let entries = ProfileCatalog::open(catalog_root.path())
            .unwrap()
            .discover()
            .unwrap();
        assert_eq!(entries.len(), 3);

        for index in 0..entries.len() {
            let active = entries[index].storage_id().unwrap();
            let expected = entries[(index + 1) % entries.len()].root();
            assert_eq!(
                next_profile_cycle_root(&entries, active)
                    .unwrap()
                    .as_deref(),
                Some(expected)
            );
        }
    }

    #[test]
    fn profile_cycle_is_noop_with_one_profile_and_rejects_missing_active_identity() {
        let catalog_root = TestProfileRoot::new();
        let only = ProfileCatalogCreateIntent::new(catalog_root.path(), "Only")
            .unwrap()
            .execute()
            .unwrap();
        let entries = ProfileCatalog::open(catalog_root.path())
            .unwrap()
            .discover()
            .unwrap();

        assert_eq!(
            next_profile_cycle_root(&entries, only.storage_id().unwrap()).unwrap(),
            None
        );
        let missing =
            ProfileStorageId::from_raw(only.storage_id().unwrap().get().wrapping_add(1)).unwrap();
        assert!(
            next_profile_cycle_root(&entries, missing)
                .unwrap_err()
                .contains("missing")
        );
    }

    #[test]
    fn default_profile_root_is_stable_under_local_app_data() {
        let local_app_data = OsString::from(r"C:\Users\Zorya\AppData\Local");
        let root = profile_root_from_local_app_data(Some(local_app_data)).unwrap();

        assert_eq!(
            root,
            PathBuf::from(r"C:\Users\Zorya\AppData\Local")
                .join(PRODUCT_DATA_DIRECTORY)
                .join(PROFILES_DIRECTORY)
                .join(DEFAULT_PROFILE_DIRECTORY)
        );
    }

    #[test]
    fn missing_local_app_data_fails_closed() {
        let missing = profile_root_from_local_app_data(None).unwrap_err();
        assert_eq!(missing.kind(), io::ErrorKind::NotFound);

        let empty = profile_root_from_local_app_data(Some(OsString::new())).unwrap_err();
        assert_eq!(empty.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn public_document_smoke_requires_a_new_absolute_data_root() {
        for input in [
            None,
            Some(OsString::new()),
            Some(OsString::from("relative")),
        ] {
            assert_eq!(
                public_smoke_data_root(input).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "zorya-public-root-test-{}-{timestamp}",
            std::process::id()
        ));
        let input = Some(root.as_os_str().to_owned());
        assert_eq!(
            PathBuf::from(public_smoke_data_root(input.clone()).unwrap()),
            root
        );
        assert_eq!(
            public_smoke_data_root(input).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn native_history_save_policy_matches_product_bounds() {
        let policy = native_history_save_policy();

        assert_eq!(policy.debounce_millis(), 5_000);
        assert_eq!(policy.max_dirty_millis(), 30_000);
        assert_eq!(policy.mutation_threshold(), 32);
    }

    #[test]
    fn browser_navigation_quiescence_tracks_exact_pending_work() {
        let mut browser = BrowserApp::bootstrap().unwrap();
        let window = browser.windows().next().unwrap().id();
        let tab = browser.window(window).unwrap().active_tab_id().unwrap();

        assert!(browser_navigation_quiescent(&browser, window));

        let navigation = browser
            .begin_navigation(window, tab, "https://example.test/pending")
            .unwrap()
            .intent()
            .id();
        assert!(!browser_navigation_quiescent(&browser, window));

        browser
            .fail_navigation(
                window,
                tab,
                navigation,
                "fixture resolves pending navigation",
            )
            .unwrap();
        assert!(browser_navigation_quiescent(&browser, window));
    }

    #[test]
    fn committed_native_navigation_records_exact_active_profile_visit() {
        let (_root, mut runtime) = active_profile_runtime();
        let profile = runtime.active_profile().unwrap().id();
        let commit = committed_navigation("https://example.test/final");

        record_profile_navigation_at(&mut runtime, profile, 1_234, commit).unwrap();

        let history = runtime.active_browsing_history(profile).unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history.visits()[0].visited_unix_millis(), 1_234);
        assert_eq!(history.visits()[0].location(), "https://example.test/final");
        assert!(runtime.browsing_history_is_dirty(profile).unwrap());
    }

    #[test]
    fn stale_navigation_owner_cannot_record_into_replacement_profile() {
        let (first_root, mut runtime) = active_profile_runtime();
        let first = runtime.active_profile().unwrap().id();
        let commit = committed_navigation("https://example.test/owned-by-first");

        let second_root = TestProfileRoot::new();
        let selection = runtime
            .begin_selection(second_root.path())
            .unwrap()
            .into_intent();
        let prepared = PreparedProfile::load(&selection).unwrap();
        let replacement = runtime.commit_selection(prepared).unwrap();
        let second = replacement.active_profile();
        replacement
            .into_replaced_profile()
            .unwrap()
            .into_profile_lock()
            .release()
            .unwrap();

        let error = record_profile_navigation_at(&mut runtime, first, 1_234, commit).unwrap_err();
        assert!(error.contains("stale"));
        assert!(runtime.active_browsing_history(second).unwrap().is_empty());

        let reacquired = ProfileLock::acquire(first_root.path()).unwrap();
        reacquired.release().unwrap();
    }

    #[test]
    fn service_about_blank_commit_is_not_persisted() {
        let (_root, mut runtime) = active_profile_runtime();
        let profile = runtime.active_profile().unwrap().id();
        let commit = committed_navigation(START_LOCATION);

        record_profile_navigation_at(&mut runtime, profile, 1_234, commit).unwrap();

        assert!(runtime.active_browsing_history(profile).unwrap().is_empty());
        assert!(!runtime.browsing_history_is_dirty(profile).unwrap());
    }
}
