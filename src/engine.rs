use crate::TabId;
use crate::http_transport::{HttpTransport, navigation_network_category};
use crate::privileged_request::{
    MAX_PRIVILEGED_NETWORK_BODY_BYTES, MAX_PRIVILEGED_NETWORK_HEADER_BYTES,
    MAX_PRIVILEGED_NETWORK_HEADERS,
};
use rarog_compositor::FrameCause;
use rarog_engine::{
    BaseUrl, Engine, EngineError, FrameStatus, HostPolicy, NavigationCompletion,
    NavigationExchangeId, NavigationId as RarogNavigationId, NavigationProgress, NavigationRequest,
    NavigationStart as RarogNavigationStart, NavigationStartOutcome, NavigationTransportRequest,
    ResourceRequest, View, ViewId, ViewOptions,
};
use rarog_fetch::{
    CredentialsMode, FetchError, FetchErrorKind, FetchLimits, FetchMethod, FetchRequest,
    HeaderList, NetworkCapability, NetworkPoll, RedirectMode, RequestDestination, RequestMode,
};
use rarog_host::{
    HostControlErrorKind, HostControlPlane, NavigationContextCapability, NavigationContextId,
    NetworkOperationId,
};
use rarog_types::Size;
use rarog_url::WebUrl;
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(any(target_os = "windows", test))]
pub(crate) const MAX_ROOT_SCROLL_DELTA: f32 = 4096.0;

mod document_resources;
mod image_decode;
use document_resources::PendingDocumentResource;
#[cfg(any(test, target_os = "windows"))]
pub(crate) use image_decode::PNG_SMOKE_FIXTURE;

static NEXT_ENGINE_HOST_INSTANCE: AtomicU64 = AtomicU64::new(1);
const START_INTERNAL_PAGE_SOURCE: &str = include_str!("../assets/z1-start.html");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineInternalPage {
    Start,
}

impl EngineInternalPage {
    pub const fn display_location(self) -> &'static str {
        match self {
            Self::Start => "about:blank",
        }
    }

    pub const fn source_bytes(self) -> usize {
        self.source().len()
    }

    const fn source(self) -> &'static str {
        match self {
            Self::Start => START_INTERNAL_PAGE_SOURCE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineInternalDocumentToken(u64);

impl EngineInternalDocumentToken {
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineCommittedInternalPageAuthority {
    host_instance: EngineHostInstanceToken,
    tab: TabId,
    view_generation: u64,
    document: EngineInternalDocumentToken,
    page: EngineInternalPage,
}

impl EngineCommittedInternalPageAuthority {
    pub const fn host_instance(self) -> EngineHostInstanceToken {
        self.host_instance
    }

    pub const fn tab(self) -> TabId {
        self.tab
    }

    pub const fn view_generation(self) -> u64 {
        self.view_generation
    }

    pub const fn document(self) -> EngineInternalDocumentToken {
        self.document
    }

    pub const fn page(self) -> EngineInternalPage {
        self.page
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewport {
    width: u32,
    height: u32,
}

impl Viewport {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }

    pub const fn is_suspended(self) -> bool {
        self.width == 0 || self.height == 0
    }

    fn rarog_size(self) -> Size {
        Size {
            width: self.width as f32,
            height: self.height as f32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineFrameRequest {
    host_instance: EngineHostInstanceToken,
    tab: TabId,
    view_generation: u64,
    request_id: u64,
}

impl EngineFrameRequest {
    pub const fn tab(self) -> TabId {
        self.tab
    }

    pub const fn view_generation(self) -> u64 {
        self.view_generation
    }

    pub const fn request_id(self) -> u64 {
        self.request_id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineNavigationRequest {
    host_instance: EngineHostInstanceToken,
    tab: TabId,
    view_generation: u64,
    navigation_id: u64,
}

impl EngineNavigationRequest {
    pub const fn tab(self) -> TabId {
        self.tab
    }

    pub const fn view_generation(self) -> u64 {
        self.view_generation
    }

    pub const fn navigation_id(self) -> u64 {
        self.navigation_id
    }
}

#[cfg(any(target_os = "windows", test))]
#[derive(Debug)]
pub(crate) struct PreparedLinkNavigation {
    authority: EngineCommittedDocumentAuthority,
    navigation: RarogNavigationId,
    location: String,
}

#[cfg(any(target_os = "windows", test))]
impl PreparedLinkNavigation {
    pub(crate) fn location(&self) -> &str {
        &self.location
    }

    pub(crate) fn authority(&self) -> EngineCommittedDocumentAuthority {
        self.authority
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineHostInstanceToken(u64);

impl EngineHostInstanceToken {
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineNavigationContextToken(u64);

impl EngineNavigationContextToken {
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineSiteProcessToken(u64);

impl EngineSiteProcessToken {
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Ephemeral Rarog Host authority for the currently committed remote document.
///
/// The committed Rarog `NavigationContextId` is retained exactly in private state so later
/// context-scoped Host integration never needs to reconstruct authority from the public numeric
/// observation token. Exposed tokens remain Host-lifetime observations, not browser product
/// identities; none of this authority state may be persisted or substituted for `TabId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineCommittedDocumentAuthority {
    host_instance: EngineHostInstanceToken,
    tab: TabId,
    view_generation: u64,
    navigation_context: NavigationContextId,
    site_process: EngineSiteProcessToken,
}

impl EngineCommittedDocumentAuthority {
    pub const fn host_instance(self) -> EngineHostInstanceToken {
        self.host_instance
    }

    pub const fn tab(self) -> TabId {
        self.tab
    }

    pub const fn view_generation(self) -> u64 {
        self.view_generation
    }

    pub fn navigation_context(self) -> EngineNavigationContextToken {
        EngineNavigationContextToken(self.navigation_context.get())
    }

    pub(crate) const fn rarog_navigation_context(self) -> NavigationContextId {
        self.navigation_context
    }

    pub const fn site_process(self) -> EngineSiteProcessToken {
        self.site_process
    }
}

/// Ephemeral committed remote-document privileged source identity.
///
/// The authority remains Host-lifetime state while `origin` is the exact canonical Rarog
/// Origin of the currently committed remote document. Reviewed Network and Clipboard correlation
/// paths reuse this same Host-minted source instead of reconstructing origin identity. The Origin is
/// shared across clones and deliberately omitted from `Debug` so host/port data cannot leak
/// through diagnostics.
#[derive(Clone, PartialEq, Eq)]
pub struct EngineCommittedDocumentSource {
    authority: EngineCommittedDocumentAuthority,
    origin: std::sync::Arc<rarog_url::Origin>,
}

impl EngineCommittedDocumentSource {
    pub const fn authority(&self) -> EngineCommittedDocumentAuthority {
        self.authority
    }

    pub fn origin(&self) -> &rarog_url::Origin {
        self.origin.as_ref()
    }

    pub const fn host_instance(&self) -> EngineHostInstanceToken {
        self.authority.host_instance()
    }

    pub const fn tab(&self) -> TabId {
        self.authority.tab()
    }

    pub const fn view_generation(&self) -> u64 {
        self.authority.view_generation()
    }

    pub fn navigation_context(&self) -> EngineNavigationContextToken {
        self.authority.navigation_context()
    }

    pub const fn site_process(&self) -> EngineSiteProcessToken {
        self.authority.site_process()
    }
}

impl fmt::Debug for EngineCommittedDocumentSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EngineCommittedDocumentSource")
            .field("authority", &self.authority)
            .finish()
    }
}

/// Exact consumed Network envelope retained behind one authorization.
///
/// This type stays private so product callers cannot separate request identity from its capability.
struct EngineNetworkAuthorizationEnvelope {
    source: EngineCommittedDocumentSource,
    target: WebUrl,
    method: FetchMethod,
    headers: HeaderList,
    body: Option<std::sync::Arc<[u8]>>,
    mode: RequestMode,
    credentials: CredentialsMode,
    redirect: RedirectMode,
    destination: RequestDestination,
    max_response_body_bytes: usize,
}

/// Opaque, non-cloneable Host Network authorization bound to one exact consumed request envelope.
///
/// The Rarog context-scoped capability remains private. Canonical request identity is retained so a
/// later reviewed execution path cannot combine this capability with caller-selected replacement
/// method/header/body/policy metadata. Debug output exposes only safe aggregate metadata and never
/// serializes the source Origin, target, headers, body, custom destination contents or capability.
pub struct EngineNetworkAuthorization {
    envelope: Box<EngineNetworkAuthorizationEnvelope>,
    capability: NavigationContextCapability,
}

impl EngineNetworkAuthorization {
    pub fn source(&self) -> &EngineCommittedDocumentSource {
        &self.envelope.source
    }

    pub const fn authority(&self) -> EngineCommittedDocumentAuthority {
        self.envelope.source.authority()
    }

    pub fn target(&self) -> &WebUrl {
        &self.envelope.target
    }

    pub fn method(&self) -> &FetchMethod {
        &self.envelope.method
    }

    pub fn headers(&self) -> &HeaderList {
        &self.envelope.headers
    }

    pub fn body(&self) -> Option<&[u8]> {
        self.envelope.body.as_deref()
    }

    pub const fn mode(&self) -> RequestMode {
        self.envelope.mode
    }

    pub const fn credentials(&self) -> CredentialsMode {
        self.envelope.credentials
    }

    pub const fn redirect(&self) -> RedirectMode {
        self.envelope.redirect
    }

    pub fn destination(&self) -> &RequestDestination {
        &self.envelope.destination
    }

    pub const fn max_response_body_bytes(&self) -> usize {
        self.envelope.max_response_body_bytes
    }
}

impl fmt::Debug for EngineNetworkAuthorization {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (destination_kind, destination_other_bytes) = match &self.envelope.destination {
            RequestDestination::Empty => ("empty", 0),
            RequestDestination::Document => ("document", 0),
            RequestDestination::Script => ("script", 0),
            RequestDestination::Style => ("style", 0),
            RequestDestination::Image => ("image", 0),
            RequestDestination::Font => ("font", 0),
            RequestDestination::Other(value) => ("other", value.len()),
        };
        formatter
            .debug_struct("EngineNetworkAuthorization")
            .field("authority", &self.envelope.source.authority())
            .field("method", &self.envelope.method)
            .field("target_bytes", &self.envelope.target.as_str().len())
            .field("header_count", &self.envelope.headers.len())
            .field("header_bytes", &self.envelope.headers.byte_len())
            .field("body_present", &self.envelope.body.is_some())
            .field(
                "body_bytes",
                &self.envelope.body.as_ref().map_or(0, |body| body.len()),
            )
            .field("mode", &self.envelope.mode)
            .field("credentials", &self.envelope.credentials)
            .field("redirect", &self.envelope.redirect)
            .field("destination_kind", &destination_kind)
            .field("destination_other_bytes", &destination_other_bytes)
            .field(
                "max_response_body_bytes",
                &self.envelope.max_response_body_bytes,
            )
            .finish()
    }
}

/// Opaque, non-cloneable canonical Rarog Fetch request paired with its exact Host capability.
///
/// The high-level Fetch request retains Origin, mode, credentials, redirect and destination policy
/// state. It is deliberately not exposed as a transport `NetworkRequest`; later execution must
/// continue through a separately reviewed Host-owned path.
pub struct EnginePreparedNetworkRequest {
    source: EngineCommittedDocumentSource,
    request: FetchRequest,
    capability: NavigationContextCapability,
}

impl EnginePreparedNetworkRequest {
    pub fn source(&self) -> &EngineCommittedDocumentSource {
        &self.source
    }

    pub const fn authority(&self) -> EngineCommittedDocumentAuthority {
        self.source.authority()
    }

    pub fn target(&self) -> &WebUrl {
        self.request.url()
    }

    pub fn origin(&self) -> &rarog_url::Origin {
        self.request.origin()
    }

    pub fn method(&self) -> &FetchMethod {
        self.request.method()
    }

    pub fn headers(&self) -> &HeaderList {
        self.request.headers()
    }

    pub fn body(&self) -> Option<&[u8]> {
        self.request.body()
    }

    pub fn mode(&self) -> RequestMode {
        self.request.mode()
    }

    pub fn credentials(&self) -> CredentialsMode {
        self.request.credentials()
    }

    pub fn redirect(&self) -> RedirectMode {
        self.request.redirect()
    }

    pub fn destination(&self) -> &RequestDestination {
        self.request.destination()
    }

    pub fn limits(&self) -> FetchLimits {
        self.request.limits()
    }
}

impl fmt::Debug for EnginePreparedNetworkRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (destination_kind, destination_other_bytes) = match self.request.destination() {
            RequestDestination::Empty => ("empty", 0),
            RequestDestination::Document => ("document", 0),
            RequestDestination::Script => ("script", 0),
            RequestDestination::Style => ("style", 0),
            RequestDestination::Image => ("image", 0),
            RequestDestination::Font => ("font", 0),
            RequestDestination::Other(value) => ("other", value.len()),
        };
        formatter
            .debug_struct("EnginePreparedNetworkRequest")
            .field("authority", &self.source.authority())
            .field("method", self.request.method())
            .field("target_bytes", &self.request.url().as_str().len())
            .field("header_count", &self.request.headers().len())
            .field("header_bytes", &self.request.headers().byte_len())
            .field("body_present", &self.request.body().is_some())
            .field(
                "body_bytes",
                &self.request.body().map_or(0, |body| body.len()),
            )
            .field("mode", &self.request.mode())
            .field("credentials", &self.request.credentials())
            .field("redirect", &self.request.redirect())
            .field("destination_kind", &destination_kind)
            .field("destination_other_bytes", &destination_other_bytes)
            .field(
                "max_response_body_bytes",
                &self.request.limits().max_response_body_bytes,
            )
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineNavigationPoll {
    Pending,
    Committed {
        location: String,
        status: u16,
        source_bytes: usize,
    },
    Failed {
        message: String,
    },
    Stale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineFrameStatus {
    Initial,
    ViewportRebuild,
    Incremental,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineFrameCause {
    Initial,
    Resize,
    SceneChange,
    Scroll,
    ResourceReady,
    Explicit,
}

impl EngineFrameCause {
    const fn rarog(self) -> FrameCause {
        match self {
            Self::Initial => FrameCause::Initial,
            Self::Resize => FrameCause::Resize,
            Self::SceneChange => FrameCause::SceneChange,
            Self::Scroll => FrameCause::Scroll,
            Self::ResourceReady => FrameCause::ResourceReady,
            Self::Explicit => FrameCause::Explicit,
        }
    }
}

pub struct EngineRenderedFrame<'a> {
    inner: rarog_engine::ViewFrame<'a>,
}

impl EngineRenderedFrame<'_> {
    pub const fn status(&self) -> EngineFrameStatus {
        match self.inner.status {
            FrameStatus::Initial => EngineFrameStatus::Initial,
            FrameStatus::ViewportRebuild => EngineFrameStatus::ViewportRebuild,
            FrameStatus::Incremental(_) => EngineFrameStatus::Incremental,
        }
    }

    #[cfg(target_os = "windows")]
    pub(crate) const fn rarog_frame(&self) -> &rarog_engine::ViewFrame<'_> {
        &self.inner
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineHostError {
    Engine(EngineError),
    DuplicateView(TabId),
    UnknownTab(TabId),
    HostInstanceIdentitySpaceExhausted,
    ViewGenerationExhausted,
    InternalDocumentIdentitySpaceExhausted,
    Host(String),
    Navigation(String),
    InconsistentNavigationState {
        tab: TabId,
    },
    ForeignNetworkAuthorization {
        authorization_host: EngineHostInstanceToken,
        current_host: EngineHostInstanceToken,
    },
    NetworkAuthorizationProjection(String),
    StaleFrameRequest {
        tab: TabId,
        view_generation: u64,
        request_id: u64,
    },
}

impl fmt::Display for EngineHostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Engine(error) => write!(formatter, "{error}"),
            Self::DuplicateView(tab) => {
                write!(formatter, "tab {} already has an engine view", tab.get())
            }
            Self::UnknownTab(tab) => {
                write!(formatter, "tab {} has no engine view", tab.get())
            }
            Self::HostInstanceIdentitySpaceExhausted => {
                formatter.write_str("engine Host instance identity space is exhausted")
            }
            Self::ViewGenerationExhausted => {
                formatter.write_str("engine view generation space is exhausted")
            }
            Self::InternalDocumentIdentitySpaceExhausted => {
                formatter.write_str("engine internal-document identity space is exhausted")
            }
            Self::Host(message) => write!(formatter, "Rarog Host authority failure: {message}"),
            Self::Navigation(message) => write!(formatter, "Rarog navigation failure: {message}"),
            Self::InconsistentNavigationState { tab } => write!(
                formatter,
                "engine/Host navigation state diverged for tab {}",
                tab.get()
            ),
            Self::ForeignNetworkAuthorization {
                authorization_host,
                current_host,
            } => write!(
                formatter,
                "Network authorization belongs to EngineHost {} but current EngineHost is {}",
                authorization_host.get(),
                current_host.get()
            ),
            Self::NetworkAuthorizationProjection(message) => {
                write!(
                    formatter,
                    "Network authorization projection failed: {message}"
                )
            }
            Self::StaleFrameRequest {
                tab,
                view_generation,
                request_id,
            } => write!(
                formatter,
                "stale frame request {request_id} for tab {} view generation {view_generation}",
                tab.get()
            ),
        }
    }
}

impl std::error::Error for EngineHostError {}

impl From<EngineError> for EngineHostError {
    fn from(error: EngineError) -> Self {
        Self::Engine(error)
    }
}

fn project_network_authorization_envelope(
    envelope: &EngineNetworkAuthorizationEnvelope,
) -> Result<FetchRequest, FetchError> {
    let limits = FetchLimits {
        max_headers: MAX_PRIVILEGED_NETWORK_HEADERS,
        max_header_bytes: MAX_PRIVILEGED_NETWORK_HEADER_BYTES,
        max_request_body_bytes: MAX_PRIVILEGED_NETWORK_BODY_BYTES,
        max_response_body_bytes: envelope.max_response_body_bytes,
    };
    let mut request = FetchRequest::try_new(
        envelope.target.clone(),
        envelope.source.origin().clone(),
        limits,
    )?;
    request.set_method(envelope.method.clone())?;
    for header in envelope.headers.iter() {
        request
            .headers_mut()
            .append(header.name(), header.value())?;
    }
    request.set_body(envelope.body.as_ref().map(|body| body.to_vec()))?;
    request.set_mode(envelope.mode);
    request.set_credentials(envelope.credentials);
    request.set_redirect(envelope.redirect);
    request.set_destination(envelope.destination.clone());
    Ok(request)
}

fn allocate_engine_host_instance() -> Result<EngineHostInstanceToken, EngineHostError> {
    let raw = NEXT_ENGINE_HOST_INSTANCE
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .map_err(|_| EngineHostError::HostInstanceIdentitySpaceExhausted)?;
    if raw == 0 {
        return Err(EngineHostError::HostInstanceIdentitySpaceExhausted);
    }
    Ok(EngineHostInstanceToken(raw))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CommittedInternalPage {
    document: EngineInternalDocumentToken,
    page: EngineInternalPage,
}

#[derive(Clone, Copy)]
struct PendingHostedNavigation {
    navigation: RarogNavigationId,
    exchange: NavigationExchangeId,
    context: NavigationContextId,
    capability: NavigationContextCapability,
    operation: NetworkOperationId,
}

struct HostedView {
    generation: u64,
    view: View,
    committed_context: Option<NavigationContextId>,
    committed_internal_page: Option<CommittedInternalPage>,
    pending_navigation: Option<PendingHostedNavigation>,
    prepared_link: Option<RarogNavigationStart>,
    document_resources: VecDeque<rarog_engine::DocumentSubresource>,
    image_pixels: u64,
}

struct ZoryaHostPolicy;

impl HostPolicy for ZoryaHostPolicy {
    fn allow_navigation(&self, _view: ViewId, request: &NavigationRequest) -> bool {
        WebUrl::parse(request.url.as_str())
            .is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
    }

    fn allow_resource_request(&self, _view: ViewId, request: &ResourceRequest) -> bool {
        matches!(
            request.destination,
            rarog_engine::RequestDestination::Style | rarog_engine::RequestDestination::Image
        ) && WebUrl::parse(request.url.as_str())
            .is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
    }
}

pub struct EngineHost {
    instance: EngineHostInstanceToken,
    engine: Engine,
    host: HostControlPlane,
    network: Option<Box<dyn NetworkCapability>>,
    views: BTreeMap<TabId, HostedView>,
    pending_document_resource: Option<PendingDocumentResource>,
    next_view_generation: u64,
    next_internal_document_token: u64,
}

impl EngineHost {
    pub fn new() -> Result<Self, EngineHostError> {
        Self::with_network(None)
    }

    fn with_network(network: Option<Box<dyn NetworkCapability>>) -> Result<Self, EngineHostError> {
        let instance = allocate_engine_host_instance()?;
        Ok(Self {
            instance,
            engine: Engine::builder().host_policy(ZoryaHostPolicy).build()?,
            host: HostControlPlane::with_default_limits()
                .map_err(|error| EngineHostError::Host(error.to_string()))?,
            network,
            views: BTreeMap::new(),
            pending_document_resource: None,
            next_view_generation: 1,
            next_internal_document_token: 1,
        })
    }

    pub fn create_view(&mut self, tab: TabId) -> Result<(), EngineHostError> {
        if self.views.contains_key(&tab) {
            return Err(EngineHostError::DuplicateView(tab));
        }

        let generation = self.allocate_view_generation()?;
        let view = self.engine.create_view(ViewOptions::default())?;
        self.views.insert(
            tab,
            HostedView {
                generation,
                view,
                committed_context: None,
                committed_internal_page: None,
                pending_navigation: None,
                prepared_link: None,
                document_resources: VecDeque::new(),
                image_pixels: 0,
            },
        );
        Ok(())
    }

    pub fn close_view(&mut self, tab: TabId) -> Result<bool, EngineHostError> {
        if !self.views.contains_key(&tab) {
            return Ok(false);
        }
        let resources = self.cancel_document_resources(tab);
        let hosted = self.views.remove(&tab).expect("validated view");
        let cleanup =
            self.cleanup_navigation_authority(hosted.pending_navigation, hosted.committed_context);
        resources?;
        cleanup?;
        Ok(true)
    }

    pub fn has_view(&self, tab: TabId) -> bool {
        self.views.contains_key(&tab)
    }

    pub fn committed_document_authority(
        &self,
        tab: TabId,
    ) -> Result<Option<EngineCommittedDocumentAuthority>, EngineHostError> {
        let hosted = self
            .views
            .get(&tab)
            .ok_or(EngineHostError::UnknownTab(tab))?;
        if hosted.committed_context.is_some() && hosted.committed_internal_page.is_some() {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }
        let Some(context) = hosted.committed_context else {
            return Ok(None);
        };

        let snapshot = self
            .host
            .navigation_context(context)
            .map_err(|_| EngineHostError::InconsistentNavigationState { tab })?;
        if snapshot.context() != context {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }
        let process = self
            .host
            .process_for_site(snapshot.site())
            .ok_or(EngineHostError::InconsistentNavigationState { tab })?;

        Ok(Some(EngineCommittedDocumentAuthority {
            host_instance: self.instance,
            tab,
            view_generation: hosted.generation,
            navigation_context: context,
            site_process: EngineSiteProcessToken(process.get()),
        }))
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn committed_document_title(
        &self,
        tab: TabId,
    ) -> Result<Option<String>, EngineHostError> {
        if self.committed_document_authority(tab)?.is_none() {
            return Ok(None);
        }
        Ok(self
            .views
            .get(&tab)
            .and_then(|hosted| hosted.view.document_title()))
    }

    pub fn committed_internal_page_authority(
        &self,
        tab: TabId,
    ) -> Result<Option<EngineCommittedInternalPageAuthority>, EngineHostError> {
        let hosted = self
            .views
            .get(&tab)
            .ok_or(EngineHostError::UnknownTab(tab))?;
        let Some(committed) = hosted.committed_internal_page else {
            return Ok(None);
        };
        if hosted.committed_context.is_some()
            || hosted.view.document_url().is_some()
            || hosted.view.base_url().map(BaseUrl::as_str)
                != Some(committed.page.display_location())
        {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }

        Ok(Some(EngineCommittedInternalPageAuthority {
            host_instance: self.instance,
            tab,
            view_generation: hosted.generation,
            document: committed.document,
            page: committed.page,
        }))
    }

    pub(crate) fn committed_document_site_identity(
        &self,
        tab: TabId,
    ) -> Result<Option<rarog_url::SiteIdentity>, EngineHostError> {
        let hosted = self
            .views
            .get(&tab)
            .ok_or(EngineHostError::UnknownTab(tab))?;
        let Some(context) = hosted.committed_context else {
            return Ok(None);
        };

        let snapshot = self
            .host
            .navigation_context(context)
            .map_err(|_| EngineHostError::InconsistentNavigationState { tab })?;
        if snapshot.context() != context {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }
        let process = self
            .host
            .process_for_site(snapshot.site())
            .ok_or(EngineHostError::InconsistentNavigationState { tab })?;
        if self.host.site_for_process(process) != Some(snapshot.site()) {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }

        Ok(Some(snapshot.site().clone()))
    }

    /// Mints the exact committed remote-document source for future Network correlation.
    ///
    /// Origin identity comes only from Rarog's canonical live View URL. Its Site must agree
    /// with the still-live Host navigation context and Site-process assignment; browser
    /// display/history strings are never consulted. Local/non-HTTP(S) or divergent state
    /// fails closed instead of fabricating source identity.
    pub fn committed_document_source(
        &self,
        tab: TabId,
    ) -> Result<Option<EngineCommittedDocumentSource>, EngineHostError> {
        let Some(authority) = self.committed_document_authority(tab)? else {
            return Ok(None);
        };
        let hosted = self
            .views
            .get(&tab)
            .ok_or(EngineHostError::UnknownTab(tab))?;
        let url = hosted
            .view
            .document_url()
            .ok_or(EngineHostError::InconsistentNavigationState { tab })?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }
        let origin = url
            .origin()
            .map_err(|_| EngineHostError::InconsistentNavigationState { tab })?;
        if origin.is_opaque() {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }
        let Some(site) = self.committed_document_site_identity(tab)? else {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        };
        if !origin.site().same_site(&site) {
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }

        Ok(Some(EngineCommittedDocumentSource {
            authority,
            origin: std::sync::Arc::new(origin),
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn grant_network_authorization(
        &mut self,
        source: &EngineCommittedDocumentSource,
        target: WebUrl,
        method: FetchMethod,
        headers: HeaderList,
        body: Option<std::sync::Arc<[u8]>>,
        mode: RequestMode,
        credentials: CredentialsMode,
        redirect: RedirectMode,
        destination: RequestDestination,
        max_response_body_bytes: usize,
    ) -> Result<Option<EngineNetworkAuthorization>, EngineHostError> {
        if !self.validate_committed_document_source(source)? {
            return Ok(None);
        }

        let capability = self
            .host
            .grant_navigation_context_network_capability(
                source.authority().rarog_navigation_context(),
            )
            .map_err(|error| EngineHostError::Host(error.to_string()))?;
        Ok(Some(EngineNetworkAuthorization {
            envelope: Box::new(EngineNetworkAuthorizationEnvelope {
                source: source.clone(),
                target,
                method,
                headers,
                body,
                mode,
                credentials,
                redirect,
                destination,
                max_response_body_bytes,
            }),
            capability,
        }))
    }

    pub fn revoke_network_authorization(
        &mut self,
        authorization: EngineNetworkAuthorization,
    ) -> Result<(), EngineHostError> {
        if authorization.envelope.source.host_instance() != self.instance {
            return Err(EngineHostError::ForeignNetworkAuthorization {
                authorization_host: authorization.envelope.source.host_instance(),
                current_host: self.instance,
            });
        }

        self.host
            .revoke_navigation_context_capability(authorization.capability)
            .map_err(|error| EngineHostError::Host(error.to_string()))
    }

    pub fn prepare_network_authorization(
        &mut self,
        authorization: EngineNetworkAuthorization,
    ) -> Result<Option<EnginePreparedNetworkRequest>, EngineHostError> {
        let authorization_host = authorization.envelope.source.host_instance();
        if authorization_host != self.instance {
            return Err(EngineHostError::ForeignNetworkAuthorization {
                authorization_host,
                current_host: self.instance,
            });
        }

        let EngineNetworkAuthorization {
            envelope,
            capability,
        } = authorization;
        let source = envelope.source.clone();
        let source_is_current = match self.validate_committed_document_source(&source) {
            Ok(is_current) => is_current,
            Err(error) => {
                self.revoke_network_capability_if_live(capability)?;
                return Err(error);
            }
        };
        if !source_is_current {
            self.revoke_network_capability_if_live(capability)?;
            return Ok(None);
        }

        let request = match project_network_authorization_envelope(&envelope) {
            Ok(request) => request,
            Err(error) => {
                self.revoke_network_capability_if_live(capability)?;
                return Err(EngineHostError::NetworkAuthorizationProjection(
                    error.to_string(),
                ));
            }
        };

        Ok(Some(EnginePreparedNetworkRequest {
            source,
            request,
            capability,
        }))
    }

    pub fn revoke_prepared_network_request(
        &mut self,
        prepared: EnginePreparedNetworkRequest,
    ) -> Result<(), EngineHostError> {
        if prepared.source.host_instance() != self.instance {
            return Err(EngineHostError::ForeignNetworkAuthorization {
                authorization_host: prepared.source.host_instance(),
                current_host: self.instance,
            });
        }

        self.host
            .revoke_navigation_context_capability(prepared.capability)
            .map_err(|error| EngineHostError::Host(error.to_string()))
    }

    fn revoke_network_capability_if_live(
        &mut self,
        capability: NavigationContextCapability,
    ) -> Result<(), EngineHostError> {
        match self.host.revoke_navigation_context_capability(capability) {
            Ok(()) => Ok(()),
            Err(error)
                if error.kind
                    == HostControlErrorKind::InvalidNavigationContextCapabilityAuthority =>
            {
                Ok(())
            }
            Err(error) => Err(EngineHostError::Host(error.to_string())),
        }
    }

    #[cfg(test)]
    pub(crate) fn active_privileged_capabilities(&self) -> usize {
        self.host.active_capabilities()
    }

    pub fn load_local_html(
        &mut self,
        tab: TabId,
        source: impl Into<String>,
    ) -> Result<(), EngineHostError> {
        self.cancel_document_resources(tab)?;
        let (pending, committed) = {
            let hosted = self.view_mut(tab)?;
            hosted.view.load_html(source, BaseUrl::about_blank())?;
            hosted.image_pixels = 0;
            hosted.prepared_link = None;
            hosted.committed_internal_page = None;
            (
                hosted.pending_navigation.take(),
                hosted.committed_context.take(),
            )
        };

        self.cleanup_navigation_authority(pending, committed)?;
        Ok(())
    }

    pub fn load_internal_page(
        &mut self,
        tab: TabId,
        page: EngineInternalPage,
    ) -> Result<EngineCommittedInternalPageAuthority, EngineHostError> {
        let document = self.allocate_internal_document_token()?;
        self.cancel_document_resources(tab)?;
        let (generation, pending, committed) = {
            let hosted = self.view_mut(tab)?;
            hosted
                .view
                .load_html(page.source(), BaseUrl::about_blank())?;
            hosted.image_pixels = 0;
            hosted.prepared_link = None;
            hosted.committed_internal_page = None;
            (
                hosted.generation,
                hosted.pending_navigation.take(),
                hosted.committed_context.take(),
            )
        };

        self.cleanup_navigation_authority(pending, committed)?;

        let authority = EngineCommittedInternalPageAuthority {
            host_instance: self.instance,
            tab,
            view_generation: generation,
            document,
            page,
        };
        self.view_mut(tab)?.committed_internal_page =
            Some(CommittedInternalPage { document, page });
        Ok(authority)
    }

    pub fn begin_navigation(
        &mut self,
        tab: TabId,
        location: impl Into<String>,
    ) -> Result<Option<EngineNavigationRequest>, EngineHostError> {
        let location = location.into();
        let (generation, outcome) = {
            let hosted = self.view_mut(tab)?;
            if let Some(prepared) = hosted.prepared_link.take() {
                let _ = hosted
                    .view
                    .cancel_navigation(prepared.transport().navigation());
            }
            (
                hosted.generation,
                hosted
                    .view
                    .begin_navigation(NavigationRequest::new(BaseUrl::new(location)))
                    .map_err(|error| EngineHostError::Navigation(error.to_string()))?,
            )
        };

        let NavigationStartOutcome::Started(start) = outcome else {
            return Ok(None);
        };
        self.start_hosted_navigation(tab, generation, *start)
            .map(Some)
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn prepare_painted_link_navigation(
        &mut self,
        expected: EngineCommittedDocumentAuthority,
        point: rarog_types::Point,
    ) -> Result<Option<PreparedLinkNavigation>, EngineHostError> {
        let tab = expected.tab();
        if !point.x.is_finite()
            || !point.y.is_finite()
            || point.x < 0.0
            || point.y < 0.0
            || !self.has_view(tab)
            || self.committed_document_authority(tab)? != Some(expected)
        {
            return Ok(None);
        }
        let hosted = self.view_mut(tab)?;
        if hosted.pending_navigation.is_some()
            || hosted.prepared_link.is_some()
            || hosted.view.pending_navigation().is_some()
        {
            return Ok(None);
        }
        let outcome = hosted
            .view
            .begin_painted_link_navigation(point)
            .map_err(|error| EngineHostError::Navigation(error.to_string()))?;
        let Some(NavigationStartOutcome::Started(start)) = outcome else {
            return Ok(None);
        };
        let navigation = start.transport().navigation();
        if start.superseded().is_some() {
            let _ = hosted.view.cancel_navigation(navigation);
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }
        let location = start.transport().request().url().as_str().to_owned();
        hosted.prepared_link = Some(*start);
        Ok(Some(PreparedLinkNavigation {
            authority: expected,
            navigation,
            location,
        }))
    }

    #[cfg(any(target_os = "windows", test))]
    fn take_prepared_link(
        &mut self,
        prepared: &PreparedLinkNavigation,
    ) -> Result<Option<RarogNavigationStart>, EngineHostError> {
        let tab = prepared.authority.tab();
        if !self.has_view(tab)
            || self.committed_document_authority(tab)? != Some(prepared.authority)
        {
            return Ok(None);
        }
        let hosted = self.view_mut(tab)?;
        if hosted.pending_navigation.is_some()
            || !hosted.prepared_link.as_ref().is_some_and(|start| {
                start.transport().navigation() == prepared.navigation
                    && start.transport().request().url().as_str() == prepared.location.as_str()
            })
        {
            return Ok(None);
        }
        if hosted.view.pending_navigation() != Some(prepared.navigation) {
            hosted.prepared_link = None;
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }
        Ok(hosted.prepared_link.take())
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn accept_prepared_link_navigation(
        &mut self,
        prepared: PreparedLinkNavigation,
    ) -> Result<Option<EngineNavigationRequest>, EngineHostError> {
        let Some(start) = self.take_prepared_link(&prepared)? else {
            return Ok(None);
        };
        self.start_hosted_navigation(
            prepared.authority.tab(),
            prepared.authority.view_generation(),
            start,
        )
        .map(Some)
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn discard_prepared_link_navigation(
        &mut self,
        prepared: PreparedLinkNavigation,
    ) -> Result<bool, EngineHostError> {
        if self.take_prepared_link(&prepared)?.is_none() {
            return Ok(false);
        }
        let _ = self
            .view_mut(prepared.authority.tab())?
            .view
            .cancel_navigation(prepared.navigation);
        Ok(true)
    }

    fn start_hosted_navigation(
        &mut self,
        tab: TabId,
        generation: u64,
        start: RarogNavigationStart,
    ) -> Result<EngineNavigationRequest, EngineHostError> {
        let (transport, superseded) = start.into_parts();
        let exchange = transport.exchange();
        let (navigation, network_request) = transport.into_parts();

        if let Some(superseded) = superseded {
            let previous = self.view_mut(tab)?.pending_navigation.take();
            if previous.map(|pending| pending.navigation) != Some(superseded) {
                let _ = self.view_mut(tab)?.view.cancel_navigation(navigation);
                return Err(EngineHostError::InconsistentNavigationState { tab });
            }
            if let Some(previous) = previous {
                if let Err(error) = self.cancel_pending_authority(previous) {
                    let _ = self.view_mut(tab)?.view.cancel_navigation(navigation);
                    return Err(error);
                }
            }
        } else if self.view_mut(tab)?.pending_navigation.is_some() {
            let _ = self.view_mut(tab)?.view.cancel_navigation(navigation);
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }

        let context = match self.host.open_navigation_context(network_request.url()) {
            Ok(context) => context.context(),
            Err(error) => {
                let _ = self.view_mut(tab)?.view.cancel_navigation(navigation);
                return Err(EngineHostError::Host(error.to_string()));
            }
        };
        let capability = match self
            .host
            .grant_navigation_context_network_capability(context)
        {
            Ok(capability) => capability,
            Err(error) => {
                let _ = self.host.close_navigation_context(context);
                let _ = self.view_mut(tab)?.view.cancel_navigation(navigation);
                return Err(EngineHostError::Host(error.to_string()));
            }
        };

        if self.network.is_none() {
            match HttpTransport::new() {
                Ok(network) => self.network = Some(Box::new(network)),
                Err(error) => {
                    let _ = self.host.close_navigation_context(context);
                    let _ = self.view_mut(tab)?.view.cancel_navigation(navigation);
                    return Err(EngineHostError::Navigation(error.to_string()));
                }
            }
        }

        let operation = {
            let network = self
                .network
                .as_deref_mut()
                .expect("HTTP transport initialized before Host operation");
            match self.host.start_navigation_context_network_operation(
                capability,
                network_request,
                network,
            ) {
                Ok(operation) => operation,
                Err(error) => {
                    let _ = self.host.close_navigation_context(context);
                    let _ = self.view_mut(tab)?.view.cancel_navigation(navigation);
                    return Err(EngineHostError::Host(error.to_string()));
                }
            }
        };

        self.view_mut(tab)?.pending_navigation = Some(PendingHostedNavigation {
            navigation,
            exchange,
            context,
            capability,
            operation,
        });

        Ok(EngineNavigationRequest {
            host_instance: self.instance,
            tab,
            view_generation: generation,
            navigation_id: navigation.get(),
        })
    }

    pub fn poll_navigation(
        &mut self,
        request: EngineNavigationRequest,
    ) -> Result<EngineNavigationPoll, EngineHostError> {
        let Some(pending) = self.pending_navigation_for(request)? else {
            return Ok(EngineNavigationPoll::Stale);
        };
        let Some(network) = self.network.as_deref_mut() else {
            return Err(EngineHostError::InconsistentNavigationState { tab: request.tab });
        };

        let poll = self.host.poll_navigation_context_network_operation(
            pending.capability,
            pending.operation,
            network,
        );
        match poll {
            Ok(NetworkPoll::Pending) => Ok(EngineNavigationPoll::Pending),
            Ok(NetworkPoll::Complete(response)) => {
                if let Err(error) = self
                    .host
                    .revoke_navigation_context_capability(pending.capability)
                {
                    self.abort_pending_navigation(request, pending);
                    return Err(EngineHostError::Host(error.to_string()));
                }

                let progress = self
                    .view_mut(request.tab)?
                    .view
                    .complete_navigation_exchange(pending.exchange, response);
                let completion = match progress {
                    NavigationProgress::Complete(completion) => completion,
                    NavigationProgress::Follow(transport) => {
                        return self.follow_hosted_navigation(request, pending, transport);
                    }
                };
                let removed = self.take_pending_navigation(request)?;
                if removed.map(|state| state.exchange) != Some(pending.exchange) {
                    return Err(EngineHostError::InconsistentNavigationState { tab: request.tab });
                }

                match completion {
                    NavigationCompletion::Committed(commit) => {
                        let resources = self.cancel_document_resources(request.tab);
                        let previous = {
                            let hosted = self.view_mut(request.tab)?;
                            hosted.committed_internal_page = None;
                            hosted.image_pixels = 0;
                            hosted.committed_context.replace(pending.context)
                        };
                        if let Some(previous) = previous {
                            self.host
                                .close_navigation_context(previous)
                                .map_err(|error| EngineHostError::Host(error.to_string()))?;
                        }
                        resources?;
                        Ok(EngineNavigationPoll::Committed {
                            location: commit.url().as_str().to_owned(),
                            status: commit.status(),
                            source_bytes: commit.source_bytes(),
                        })
                    }
                    NavigationCompletion::Failed(error) => {
                        self.host
                            .close_navigation_context(pending.context)
                            .map_err(|close| EngineHostError::Host(close.to_string()))?;
                        Ok(EngineNavigationPoll::Failed {
                            message: format!("Document navigation failed: {:?}", error.kind()),
                        })
                    }
                    NavigationCompletion::Stale => {
                        self.host
                            .close_navigation_context(pending.context)
                            .map_err(|error| EngineHostError::Host(error.to_string()))?;
                        Ok(EngineNavigationPoll::Stale)
                    }
                }
            }
            Err(error) => {
                let _ = self
                    .view_mut(request.tab)?
                    .view
                    .cancel_navigation_exchange(pending.exchange);
                let removed = self.take_pending_navigation(request)?;
                if removed.map(|state| state.exchange) != Some(pending.exchange) {
                    return Err(EngineHostError::InconsistentNavigationState { tab: request.tab });
                }
                self.host
                    .close_navigation_context(pending.context)
                    .map_err(|close| EngineHostError::Host(close.to_string()))?;
                if let HostControlErrorKind::Fetch(kind) = error.kind {
                    let category = if kind == FetchErrorKind::Network {
                        navigation_network_category(&error.message)
                    } else {
                        None
                    };
                    let message = match category {
                        Some(category) => format!("Network navigation failed: {category}"),
                        None => format!("Network navigation failed: {kind:?}"),
                    };
                    Ok(EngineNavigationPoll::Failed { message })
                } else {
                    Err(EngineHostError::Host(error.to_string()))
                }
            }
        }
    }

    fn follow_hosted_navigation(
        &mut self,
        request: EngineNavigationRequest,
        pending: PendingHostedNavigation,
        transport: NavigationTransportRequest,
    ) -> Result<EngineNavigationPoll, EngineHostError> {
        let exchange = transport.exchange();
        let (navigation, network_request) = transport.into_parts();
        let result = (|| {
            if navigation != pending.navigation
                || exchange == pending.exchange
                || exchange.is_initial()
            {
                return Err(EngineHostError::InconsistentNavigationState { tab: request.tab });
            }
            // Only Rarog may authorize a follow-up; update the pending Host URL, not
            // the previously committed context, and grant fresh exchange authority.
            let snapshot = self
                .host
                .navigation_context(pending.context)
                .map_err(|error| EngineHostError::Host(error.to_string()))?;
            let origin = network_request
                .url()
                .origin()
                .map_err(|error| EngineHostError::Navigation(error.to_string()))?;
            if snapshot.origin() != Some(&origin) {
                return Err(EngineHostError::InconsistentNavigationState { tab: request.tab });
            }
            self.host
                .navigate_navigation_context(pending.context, network_request.url())
                .map_err(|error| EngineHostError::Host(error.to_string()))?;
            let capability = self
                .host
                .grant_navigation_context_network_capability(pending.context)
                .map_err(|error| EngineHostError::Host(error.to_string()))?;
            let network = self
                .network
                .as_deref_mut()
                .ok_or(EngineHostError::InconsistentNavigationState { tab: request.tab })?;
            let operation = self
                .host
                .start_navigation_context_network_operation(capability, network_request, network)
                .map_err(|error| EngineHostError::Host(error.to_string()))?;
            Ok(PendingHostedNavigation {
                navigation,
                exchange,
                context: pending.context,
                capability,
                operation,
            })
        })();
        match result {
            Ok(next) => {
                self.view_mut(request.tab)?.pending_navigation = Some(next);
                Ok(EngineNavigationPoll::Pending)
            }
            Err(error) => {
                self.abort_pending_navigation(request, pending);
                Err(error)
            }
        }
    }

    pub fn cancel_navigation(
        &mut self,
        request: EngineNavigationRequest,
    ) -> Result<bool, EngineHostError> {
        let Some(pending) = self.pending_navigation_for(request)? else {
            return Ok(false);
        };

        let _ = self
            .view_mut(request.tab)?
            .view
            .cancel_navigation_exchange(pending.exchange);
        let removed = self.take_pending_navigation(request)?;
        if removed.map(|state| state.exchange) != Some(pending.exchange) {
            return Err(EngineHostError::InconsistentNavigationState { tab: request.tab });
        }
        self.cancel_pending_authority(pending)?;
        Ok(true)
    }

    #[cfg(any(target_os = "windows", test))]
    pub(crate) fn scroll_root_for_document(
        &mut self,
        tab: TabId,
        expected: EngineCommittedDocumentAuthority,
        delta_y: f32,
    ) -> Result<bool, EngineHostError> {
        if expected.tab() != tab
            || !delta_y.is_finite()
            || delta_y == 0.0
            || delta_y.abs() > MAX_ROOT_SCROLL_DELTA
            || !self.has_view(tab)
            || self.committed_document_authority(tab)? != Some(expected)
        {
            return Ok(false);
        }
        let hosted = self.view_mut(tab)?;
        if hosted.pending_navigation.is_some()
            || hosted.prepared_link.is_some()
            || hosted.view.root_scroll_node().is_none()
        {
            return Ok(false);
        }
        let delta = hosted
            .view
            .scroll_root_by(rarog_types::Point { x: 0.0, y: delta_y })?;
        Ok(delta.changed())
    }

    pub fn request_frame(
        &mut self,
        tab: TabId,
        cause: EngineFrameCause,
    ) -> Result<(), EngineHostError> {
        self.view_mut(tab)?.view.request_frame(cause.rarog());
        Ok(())
    }

    pub fn begin_frame(
        &mut self,
        tab: TabId,
    ) -> Result<Option<EngineFrameRequest>, EngineHostError> {
        let host_instance = self.instance;
        let hosted = self.view_mut(tab)?;
        let Some(scheduled) = hosted.view.begin_frame_request()? else {
            return Ok(None);
        };

        Ok(Some(EngineFrameRequest {
            host_instance,
            tab,
            view_generation: hosted.generation,
            request_id: scheduled.id().get(),
        }))
    }

    pub fn render_frame(
        &mut self,
        request: EngineFrameRequest,
        viewport: Viewport,
    ) -> Result<EngineRenderedFrame<'_>, EngineHostError> {
        let hosted = self.validate_frame_request(request)?;
        let frame = hosted.view.render(viewport.rarog_size())?;
        Ok(EngineRenderedFrame { inner: frame })
    }

    pub fn complete_frame(&mut self, request: EngineFrameRequest) -> Result<(), EngineHostError> {
        let hosted = self.validate_frame_request(request)?;
        let active = hosted
            .view
            .active_frame_request()
            .expect("validated frame request remains active");
        hosted.view.complete_frame_request(active)?;
        self.discover_document_resources(request.tab)
    }

    pub fn discard_frame(&mut self, request: EngineFrameRequest) -> Result<(), EngineHostError> {
        let hosted = self.validate_frame_request(request)?;
        let active = hosted
            .view
            .active_frame_request()
            .expect("validated frame request remains active");
        hosted.view.discard_frame_request(active)?;
        Ok(())
    }

    fn pending_navigation_for(
        &self,
        request: EngineNavigationRequest,
    ) -> Result<Option<PendingHostedNavigation>, EngineHostError> {
        if request.host_instance != self.instance {
            return Ok(None);
        }
        let hosted = self
            .views
            .get(&request.tab)
            .ok_or(EngineHostError::UnknownTab(request.tab))?;
        if hosted.generation != request.view_generation {
            return Ok(None);
        }
        Ok(hosted
            .pending_navigation
            .filter(|pending| pending.navigation.get() == request.navigation_id))
    }

    fn take_pending_navigation(
        &mut self,
        request: EngineNavigationRequest,
    ) -> Result<Option<PendingHostedNavigation>, EngineHostError> {
        if request.host_instance != self.instance {
            return Ok(None);
        }
        let hosted = self.view_mut(request.tab)?;
        if hosted.generation != request.view_generation
            || !hosted
                .pending_navigation
                .is_some_and(|pending| pending.navigation.get() == request.navigation_id)
        {
            return Ok(None);
        }
        Ok(hosted.pending_navigation.take())
    }

    fn abort_pending_navigation(
        &mut self,
        request: EngineNavigationRequest,
        pending: PendingHostedNavigation,
    ) {
        let _ = self
            .view_mut(request.tab)
            .map(|hosted| hosted.view.cancel_navigation(pending.navigation));
        let _ = self.take_pending_navigation(request);
        let _ = self.host.close_navigation_context(pending.context);
    }

    fn cleanup_navigation_authority(
        &mut self,
        pending: Option<PendingHostedNavigation>,
        committed: Option<NavigationContextId>,
    ) -> Result<(), EngineHostError> {
        let mut cleanup_error = None;
        if let Some(pending) = pending {
            if let Err(error) = self.cancel_pending_authority(pending) {
                cleanup_error = Some(error);
            }
        }
        if let Some(context) = committed {
            if let Err(error) = self.host.close_navigation_context(context) {
                cleanup_error.get_or_insert_with(|| EngineHostError::Host(error.to_string()));
            }
        }
        match cleanup_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn cancel_pending_authority(
        &mut self,
        pending: PendingHostedNavigation,
    ) -> Result<(), EngineHostError> {
        let cancel_error = match self.network.as_deref_mut() {
            Some(network) => self
                .host
                .cancel_navigation_context_network_operation(
                    pending.capability,
                    pending.operation,
                    network,
                )
                .err()
                .map(|error| error.to_string()),
            None => Some("pending network authority exists without a transport".into()),
        };
        let close_result = self.host.close_navigation_context(pending.context);

        if let Err(error) = close_result {
            return Err(EngineHostError::Host(error.to_string()));
        }
        if let Some(error) = cancel_error {
            return Err(EngineHostError::Host(error));
        }
        Ok(())
    }

    fn allocate_view_generation(&mut self) -> Result<u64, EngineHostError> {
        let generation = self.next_view_generation;
        if generation == 0 {
            return Err(EngineHostError::ViewGenerationExhausted);
        }

        self.next_view_generation = generation.checked_add(1).unwrap_or(0);
        Ok(generation)
    }

    fn allocate_internal_document_token(
        &mut self,
    ) -> Result<EngineInternalDocumentToken, EngineHostError> {
        let raw = self.next_internal_document_token;
        if raw == 0 {
            return Err(EngineHostError::InternalDocumentIdentitySpaceExhausted);
        }

        self.next_internal_document_token = raw.checked_add(1).unwrap_or(0);
        Ok(EngineInternalDocumentToken(raw))
    }

    fn view_mut(&mut self, tab: TabId) -> Result<&mut HostedView, EngineHostError> {
        self.views
            .get_mut(&tab)
            .ok_or(EngineHostError::UnknownTab(tab))
    }

    fn validate_frame_request(
        &mut self,
        request: EngineFrameRequest,
    ) -> Result<&mut HostedView, EngineHostError> {
        let host_instance = self.instance;
        let hosted = self.view_mut(request.tab)?;
        let active_matches = request.host_instance == host_instance
            && hosted.generation == request.view_generation
            && hosted
                .view
                .active_frame_request()
                .is_some_and(|active| active.get() == request.request_id);

        if active_matches {
            Ok(hosted)
        } else {
            Err(EngineHostError::StaleFrameRequest {
                tab: request.tab,
                view_generation: request.view_generation,
                request_id: request.request_id,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BrowserApp, BrowserWindow, EnginePrivilegedRequestError, EnginePrivilegedRequestTracker,
    };

    fn initial_tab() -> TabId {
        let app = BrowserApp::bootstrap().expect("browser bootstrap");
        app.windows()
            .next()
            .and_then(BrowserWindow::active_tab_id)
            .expect("bootstrap creates an active tab")
    }

    #[test]
    fn product_host_policy_allows_only_http_https_styles_and_images() {
        let policy = ZoryaHostPolicy;
        let view = ViewId(1);

        for location in ["http://example.com/", "https://example.com/path"] {
            let request = NavigationRequest::new(BaseUrl::new(location));
            assert!(policy.allow_navigation(view, &request), "{location}");
        }

        for location in [
            "../relative",
            "http://",
            "file:///tmp/zorya",
            "data:text/plain,zorya",
            "mailto:zorya@example.com",
            "zorya-external:payload",
        ] {
            let request = NavigationRequest::new(BaseUrl::new(location));
            assert!(!policy.allow_navigation(view, &request), "{location}");
        }

        let resource = ResourceRequest::new(
            BaseUrl::new("https://example.com/style.css"),
            rarog_engine::RequestDestination::Style,
        );
        assert!(policy.allow_resource_request(view, &resource));
        let image = ResourceRequest::new(
            BaseUrl::new("https://example.com/image.png"),
            rarog_engine::RequestDestination::Image,
        );
        assert!(policy.allow_resource_request(view, &image));
        for destination in [
            rarog_engine::RequestDestination::Script,
            rarog_engine::RequestDestination::Font,
            rarog_engine::RequestDestination::Other,
        ] {
            let request =
                ResourceRequest::new(BaseUrl::new("https://example.com/asset"), destination);
            assert!(!policy.allow_resource_request(view, &request));
        }
        let local = ResourceRequest::new(
            BaseUrl::new("file:///tmp/style.css"),
            rarog_engine::RequestDestination::Style,
        );
        assert!(!policy.allow_resource_request(view, &local));
    }

    #[test]
    fn one_engine_view_is_owned_per_tab() {
        let tab = initial_tab();
        let mut host = EngineHost::new().expect("engine host");

        host.create_view(tab).expect("first view");
        assert!(host.has_view(tab));
        assert_eq!(
            host.create_view(tab),
            Err(EngineHostError::DuplicateView(tab))
        );
        assert!(host.close_view(tab).expect("close view"));
        assert!(!host.has_view(tab));
    }

    #[test]
    fn local_document_runs_through_view_frame_lifecycle() {
        let tab = initial_tab();
        let mut host = EngineHost::new().expect("engine host");
        host.create_view(tab).expect("view");
        host.load_local_html(tab, "<main>Zorya</main>")
            .expect("local document");
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("local authority query"),
            None
        );

        let request = host
            .begin_frame(tab)
            .expect("begin frame")
            .expect("document load schedules an initial frame");
        {
            let frame = host
                .render_frame(request, Viewport::new(640, 480))
                .expect("render frame");
            assert_eq!(frame.status(), EngineFrameStatus::Initial);
        }

        host.complete_frame(request).expect("complete frame");
        assert_eq!(host.begin_frame(tab).expect("next frame"), None);
    }

    #[test]
    fn local_document_text_changes_the_rarog_frame_pixels() {
        let tab = initial_tab();
        let mut host = EngineHost::new().expect("engine host");
        host.create_view(tab).expect("view");

        let mut render_text = |text: &str| {
            let html = format!("<p>{text}</p>");
            host.load_local_html(tab, &html).expect("local document");
            let request = host.begin_frame(tab).unwrap().expect("scheduled frame");
            let pixels = {
                let frame = host.render_frame(request, Viewport::new(240, 96)).unwrap();
                frame.inner.framebuffer.to_rgba8()
            };
            host.complete_frame(request).unwrap();
            pixels
        };

        for (first, second) in [("ABCD", "WXYZ"), ("Привет", "Рарог!")] {
            assert!(
                render_text(first) != render_text(second),
                "equal-length document text must produce distinct glyph pixels"
            );
        }
    }

    #[test]
    fn stale_request_cannot_target_recreated_view_for_same_tab() {
        let tab = initial_tab();
        let mut host = EngineHost::new().expect("engine host");
        host.create_view(tab).expect("first view");
        host.load_local_html(tab, "<p>first</p>")
            .expect("first document");
        let stale = host
            .begin_frame(tab)
            .expect("first frame")
            .expect("first request");

        assert!(host.close_view(tab).expect("close view"));
        host.create_view(tab).expect("replacement view");
        host.load_local_html(tab, "<p>replacement</p>")
            .expect("replacement document");
        let current = host
            .begin_frame(tab)
            .expect("replacement frame")
            .expect("replacement request");

        assert_eq!(stale.request_id(), current.request_id());
        assert_ne!(stale.view_generation(), current.view_generation());
        assert_eq!(
            host.render_frame(stale, Viewport::new(640, 480))
                .map(|_| ()),
            Err(EngineHostError::StaleFrameRequest {
                tab,
                view_generation: stale.view_generation(),
                request_id: stale.request_id(),
            })
        );

        {
            let frame = host
                .render_frame(current, Viewport::new(640, 480))
                .expect("current request remains valid");
            assert_eq!(frame.status(), EngineFrameStatus::Initial);
        }
        host.complete_frame(current)
            .expect("complete current frame");
    }

    #[test]
    fn simultaneous_views_keep_frame_requests_isolated_by_tab_and_generation() {
        let mut app = BrowserApp::new();
        let window = app.create_window().expect("window");
        let first_tab = app.create_tab(window).expect("first tab");
        let second_tab = app.create_tab(window).expect("second tab");
        let mut host = EngineHost::new().expect("engine host");

        host.create_view(first_tab).expect("first view");
        host.create_view(second_tab).expect("second view");
        host.load_local_html(first_tab, "<p>first tab</p>")
            .expect("first document");
        host.load_local_html(second_tab, "<p>second tab</p>")
            .expect("second document");

        let first = host
            .begin_frame(first_tab)
            .expect("first begin")
            .expect("first frame");
        let second = host
            .begin_frame(second_tab)
            .expect("second begin")
            .expect("second frame");

        assert_eq!(first.tab(), first_tab);
        assert_eq!(second.tab(), second_tab);
        assert_ne!(first.view_generation(), second.view_generation());

        let forged_second = EngineFrameRequest {
            host_instance: first.host_instance,
            tab: second_tab,
            view_generation: first.view_generation(),
            request_id: second.request_id(),
        };
        assert_eq!(
            host.render_frame(forged_second, Viewport::new(640, 480))
                .map(|_| ()),
            Err(EngineHostError::StaleFrameRequest {
                tab: second_tab,
                view_generation: first.view_generation(),
                request_id: second.request_id(),
            })
        );

        {
            let frame = host
                .render_frame(first, Viewport::new(640, 480))
                .expect("render first");
            assert_eq!(frame.status(), EngineFrameStatus::Initial);
        }
        host.complete_frame(first).expect("complete first");
        assert!(host.close_view(first_tab).expect("close first view"));

        {
            let frame = host
                .render_frame(second, Viewport::new(640, 480))
                .expect("second remains independently valid");
            assert_eq!(frame.status(), EngineFrameStatus::Initial);
        }
        host.complete_frame(second).expect("complete second");
    }

    #[test]
    fn render_failure_keeps_request_available_for_explicit_discard() {
        let tab = initial_tab();
        let mut host = EngineHost::new().expect("engine host");
        host.create_view(tab).expect("view");
        host.load_local_html(tab, "<p>bounded</p>")
            .expect("local document");

        let request = host
            .begin_frame(tab)
            .expect("begin frame")
            .expect("initial frame");
        assert!(matches!(
            host.render_frame(request, Viewport::new(u32::MAX, u32::MAX)),
            Err(EngineHostError::Engine(_))
        ));

        host.discard_frame(request)
            .expect("failed render leaves the request active");
        assert!(host.begin_frame(tab).expect("begin retry").is_some());
    }

    #[test]
    fn host_can_schedule_a_resize_frame_after_initial_presentation() {
        let tab = initial_tab();
        let mut host = EngineHost::new().expect("engine host");
        host.create_view(tab).expect("view");
        host.load_local_html(tab, "<p>resize</p>")
            .expect("local document");

        let initial = host
            .begin_frame(tab)
            .expect("begin initial frame")
            .expect("initial frame");
        {
            let frame = host
                .render_frame(initial, Viewport::new(640, 480))
                .expect("render initial frame");
            assert_eq!(frame.status(), EngineFrameStatus::Initial);
        }
        host.complete_frame(initial)
            .expect("complete initial frame");

        host.request_frame(tab, EngineFrameCause::Resize)
            .expect("schedule resize");
        assert!(host.begin_frame(tab).expect("begin resize frame").is_some());
    }

    use rarog_fetch::{FetchError, FetchResponse, HeaderList, NetworkRequest, NetworkTicket};
    use std::num::NonZeroU64;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FixtureNetworkStats {
        starts: usize,
        polls: usize,
        cancels: usize,
    }

    struct FixtureNetwork {
        next_ticket: u64,
        requests: BTreeMap<NetworkTicket, NetworkRequest>,
        fail_on_poll: Option<usize>,
        fail_on_cancel: bool,
        stats: Arc<Mutex<FixtureNetworkStats>>,
    }

    impl FixtureNetwork {
        fn new(
            fail_on_poll: Option<usize>,
            fail_on_cancel: bool,
            stats: Arc<Mutex<FixtureNetworkStats>>,
        ) -> Self {
            Self {
                next_ticket: 1,
                requests: BTreeMap::new(),
                fail_on_poll,
                fail_on_cancel,
                stats,
            }
        }
    }

    impl NetworkCapability for FixtureNetwork {
        fn start(&mut self, request: NetworkRequest) -> Result<NetworkTicket, FetchError> {
            let ticket = NetworkTicket::new(NonZeroU64::new(self.next_ticket).expect("ticket"));
            self.next_ticket += 1;
            self.requests.insert(ticket, request);
            self.stats.lock().expect("stats").starts += 1;
            Ok(ticket)
        }

        fn poll(&mut self, ticket: NetworkTicket) -> Result<NetworkPoll, FetchError> {
            let mut stats = self.stats.lock().expect("stats");
            stats.polls += 1;
            let poll_number = stats.polls;
            drop(stats);

            if self.fail_on_poll == Some(poll_number) {
                self.requests.remove(&ticket);
                return Err(FetchError::network("fixture network failure"));
            }

            let request = self
                .requests
                .remove(&ticket)
                .ok_or_else(|| FetchError::network("unknown fixture ticket"))?;
            let path = request.url().as_str().rsplit('/').next();
            if path == Some("connection-failure") {
                return Err(FetchError::network(
                    crate::http_transport::CONNECTION_FAILED,
                ));
            }
            let redirect = match path {
                Some("redirect-first") => Some((302, "/redirect-second")),
                Some("redirect-second") => Some((307, "/target")),
                Some("redirect-loop") => Some((302, "/redirect-loop")),
                Some("redirect-external") => Some((302, "https://other.example/target")),
                _ => None,
            };
            if let Some((status, location)) = redirect {
                let mut headers = HeaderList::default();
                headers
                    .append("location", location)
                    .expect("fixture redirect");
                return FetchResponse::try_new(
                    Some(request.url().clone()),
                    status,
                    headers,
                    Vec::new(),
                    request.max_response_body_bytes(),
                )
                .map(NetworkPoll::Complete);
            }
            let (content_type, body) = match path {
                Some("stylesheet") => (
                    "text/html; charset=utf-8",
                    b"<head><link rel=\"stylesheet\" href=\"/style.css\"><link rel=\"stylesheet\" href=\"https://other.example/style.css\"><script src=\"/script.js\"></script></head><body style=\"margin:0\"><div id=\"paint\"></div><img src=\"https://other.example/image.png\"></body>".to_vec(),
                ),
                Some("image-document") => (
                    "text/html; charset=utf-8",
                    b"<body style=\"margin:0\"><img src=\"/image.png\"><img src=\"https://other.example/image.png\"><img src=\"/bad-image.png\"></body>".to_vec(),
                ),
                Some("image.png") => ("image/png", PNG_SMOKE_FIXTURE.to_vec()),
                Some("bad-image.png") => ("image/png", b"not a PNG".to_vec()),
                Some("style.css") => (
                    "text/css; charset=utf-8",
                    b"#paint{display:block;width:100px;height:40px;background:#00ff00}".to_vec(),
                ),
                Some("legacy-css") => (
                    "text/html; charset=utf-8",
                    b"<head><link rel='stylesheet' href='/legacy.css'></head><body style='margin:0'><div id='card' class='ready'></div></body>".to_vec(),
                ),
                Some("standards-css") => (
                    "text/html; charset=utf-8",
                    b"<!doctype html><head><link rel='stylesheet' href='/legacy.css'></head><body style='margin:0'><div id='card' class='ready'></div></body>".to_vec(),
                ),
                Some("legacy.css") => (
                    "text/css; charset=utf-8",
                    b"#CARD.Ready{display:block;width:100px;height:40px;background:#00ff00}".to_vec(),
                ),
                Some("attribute-links") => (
                    "text/html; charset=utf-8",
                    b"<!doctype html><head><link rel='stylesheet' href='/attribute-links.css'></head><body style='margin:0'><div hidden><a href='/ignored' style='display:block;width:100px;height:20px;background:#ff0000'>Hidden</a></div><a rel='TAG alternate' href='/target' style='display:block;width:100px;height:20px'>Target</a></body>".to_vec(),
                ),
                Some("attribute-links-no-match") => (
                    "text/html; charset=utf-8",
                    b"<!doctype html><head><link rel='stylesheet' href='/attribute-links.css'></head><body style='margin:0'><div hidden><a href='/ignored' style='display:block;width:100px;height:20px;background:#ff0000'>Hidden</a></div><a rel='TAGGER alternate' href='/target' style='display:block;width:100px;height:20px'>Target</a></body>".to_vec(),
                ),
                Some("attribute-links.css") => (
                    "text/css; charset=utf-8",
                    b"[REL~=tag i][href^='/tar'][href$='get']{background:#00ff00}".to_vec(),
                ),
                Some("title") => (
                    "text/html; charset=utf-8",
                    "<head><title>  Zorya &amp; Рарог </title></head><body>Document</body>".as_bytes().to_vec(),
                ),
                Some("scroll") => (
                    "text/html; charset=utf-8",
                    b"<div style=\"height:40px;background:#ff0000\"></div><div style=\"height:100px;background:#0000ff\"></div>".to_vec(),
                ),
                Some("external-link") => (
                    "text/html; charset=utf-8",
                    b"<body style=\"margin:0\"><a href=\"https://other.example/target\" style=\"display:block;background:#ff0000;width:100px;height:40px\">Next</a></body>".to_vec(),
                ),
                Some("links") => (
                    "text/html; charset=utf-8",
                    b"<body style=\"margin:0\"><a href=\"/target\" style=\"display:block;background:#ff0000;width:100px;height:40px\">Next</a></body>".to_vec(),
                ),
                Some("utf8-bom") => (
                    "text/html",
                    "\u{feff}<p>Привет</p>".as_bytes().to_vec(),
                ),
                Some("utf8-meta") => (
                    "text/html",
                    "<meta charset=utf-8><p>Рарог!</p>".as_bytes().to_vec(),
                ),
                Some("utf8-undeclared") => ("text/html", b"<p>Undeclared</p>".to_vec()),
                Some("utf8-invalid") => ("text/html; charset=utf-8", b"<p>\xff</p>".to_vec()),
                Some("utf8-conflict") => (
                    "text/html; charset=iso-8859-1",
                    b"<meta charset=utf-8><p>Conflict</p>".to_vec(),
                ),
                _ => ("text/html; charset=utf-8", b"<main>Zorya HTTP</main>".to_vec()),
            };
            let mut headers = HeaderList::default();
            headers
                .append("content-type", content_type)
                .expect("fixture content type");
            FetchResponse::try_new(
                Some(request.url().clone()),
                200,
                headers,
                body,
                request.max_response_body_bytes(),
            )
            .map(NetworkPoll::Complete)
        }

        fn cancel(&mut self, ticket: NetworkTicket) -> Result<(), FetchError> {
            self.requests.remove(&ticket);
            self.stats.lock().expect("stats").cancels += 1;
            if self.fail_on_cancel {
                return Err(FetchError::network("fixture cancellation failure"));
            }
            Ok(())
        }
    }

    fn engine_host_with_fixture(
        fail_on_poll: Option<usize>,
    ) -> (EngineHost, Arc<Mutex<FixtureNetworkStats>>) {
        let stats = Arc::new(Mutex::new(FixtureNetworkStats::default()));
        let network = FixtureNetwork::new(fail_on_poll, false, Arc::clone(&stats));
        let host = EngineHost::with_network(Some(Box::new(network))).expect("engine host");
        (host, stats)
    }

    #[test]
    fn remote_utf8_declarations_render_and_invalid_encoding_preserves_document() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();

        let mut previous_pixels = None;
        for path in ["utf8-bom", "utf8-meta"] {
            let location = format!("https://same.example/{path}");
            let navigation = host.begin_navigation(tab, &location).unwrap().unwrap();
            assert!(matches!(
                host.poll_navigation(navigation).unwrap(),
                EngineNavigationPoll::Committed {
                    location: committed,
                    status: 200,
                    source_bytes,
                } if committed == location && source_bytes > 0
            ));
            let request = host.begin_frame(tab).unwrap().unwrap();
            let pixels = {
                let frame = host.render_frame(request, Viewport::new(240, 96)).unwrap();
                assert_eq!(frame.status(), EngineFrameStatus::Initial);
                frame.inner.framebuffer.to_rgba8()
            };
            host.complete_frame(request).unwrap();
            if let Some(previous) = &previous_pixels {
                assert_ne!(&pixels, previous);
            }
            previous_pixels = Some(pixels);
        }

        let authority = host.committed_document_authority(tab).unwrap().unwrap();
        let expected_pixels = previous_pixels.unwrap();
        for (path, error) in [
            ("utf8-undeclared", "UnsupportedEncoding"),
            ("utf8-invalid", "InvalidDocumentEncoding"),
            ("utf8-conflict", "UnsupportedEncoding"),
        ] {
            let location = format!("https://same.example/{path}");
            let navigation = host.begin_navigation(tab, &location).unwrap().unwrap();
            assert!(matches!(
                host.poll_navigation(navigation).unwrap(),
                EngineNavigationPoll::Failed { message }
                    if message == format!("Document navigation failed: {error}")
            ));
            assert_eq!(
                host.committed_document_authority(tab).unwrap(),
                Some(authority)
            );
            assert_eq!(host.host.active_navigation_contexts(), 1);
            host.request_frame(tab, EngineFrameCause::Explicit).unwrap();
            let request = host.begin_frame(tab).unwrap().unwrap();
            let pixels = {
                let frame = host.render_frame(request, Viewport::new(240, 96)).unwrap();
                frame.inner.framebuffer.to_rgba8()
            };
            host.complete_frame(request).unwrap();
            assert_eq!(pixels, expected_pixels);
        }
    }

    #[test]
    fn painted_link_is_staged_without_network_until_browser_acceptance() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let first = host
            .begin_navigation(tab, "https://same.example/links")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(first).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let authority = host.committed_document_authority(tab).unwrap().unwrap();
        let point = rarog_types::Point { x: 10.0, y: 10.0 };
        assert!(
            host.prepare_painted_link_navigation(authority, point)
                .unwrap()
                .is_none()
        );
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(240, 96)).unwrap();
        host.complete_frame(frame).unwrap();

        let prepared = host
            .prepare_painted_link_navigation(authority, point)
            .unwrap()
            .expect("painted link");
        assert_eq!(prepared.location(), "https://same.example/target");
        assert_eq!(prepared.authority(), authority);
        assert_eq!(stats.lock().unwrap().starts, 1);
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert!(
            host.prepare_painted_link_navigation(authority, point)
                .unwrap()
                .is_none()
        );
        assert!(host.discard_prepared_link_navigation(prepared).unwrap());
        assert_eq!(stats.lock().unwrap().starts, 1);

        let prepared = host
            .prepare_painted_link_navigation(authority, point)
            .unwrap()
            .expect("painted link");
        let request = host
            .accept_prepared_link_navigation(prepared)
            .unwrap()
            .unwrap();
        assert_eq!(stats.lock().unwrap().starts, 2);
        assert!(matches!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Committed { location, .. }
                if location == "https://same.example/target"
        ));
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert!(
            host.prepare_painted_link_navigation(authority, point)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn prepared_link_rejects_cross_origin_and_replacement() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let point = rarog_types::Point { x: 10.0, y: 10.0 };

        let external = host
            .begin_navigation(tab, "https://same.example/external-link")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(external).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(240, 96)).unwrap();
        host.complete_frame(frame).unwrap();
        let authority = host.committed_document_authority(tab).unwrap().unwrap();
        assert!(
            host.prepare_painted_link_navigation(authority, point)
                .unwrap()
                .is_none()
        );
        assert_eq!(stats.lock().unwrap().starts, 1);

        let first = host
            .begin_navigation(tab, "https://same.example/links")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(first).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(240, 96)).unwrap();
        host.complete_frame(frame).unwrap();
        let authority = host.committed_document_authority(tab).unwrap().unwrap();
        let prepared = host
            .prepare_painted_link_navigation(authority, point)
            .unwrap()
            .expect("painted link");
        host.load_internal_page(tab, EngineInternalPage::Start)
            .unwrap();
        assert!(
            host.accept_prepared_link_navigation(prepared)
                .unwrap()
                .is_none()
        );
        assert_eq!(stats.lock().unwrap().starts, 2);
        assert_eq!(host.host.active_navigation_contexts(), 0);
    }

    #[test]
    fn redirect_exchanges_keep_intent_and_replace_only_pending_authority() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let original = host
            .begin_navigation(tab, "https://same.example/original")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(original).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let committed = host.committed_document_authority(tab).unwrap().unwrap();
        let request = host
            .begin_navigation(tab, "https://same.example/redirect-first")
            .unwrap()
            .unwrap();
        let mut previous = host.pending_navigation_for(request).unwrap().unwrap();
        assert!(previous.exchange.is_initial());
        for path in ["redirect-second", "target"] {
            assert_eq!(
                host.poll_navigation(request).unwrap(),
                EngineNavigationPoll::Pending
            );
            let current = host.pending_navigation_for(request).unwrap().unwrap();
            assert_eq!(current.navigation, previous.navigation);
            assert_eq!(current.context, previous.context);
            assert_ne!(current.exchange, previous.exchange);
            assert_ne!(current.capability, previous.capability);
            assert_ne!(current.operation, previous.operation);
            assert_eq!(
                host.host
                    .navigation_context(current.context)
                    .unwrap()
                    .url()
                    .map(WebUrl::as_str),
                Some(format!("https://same.example/{path}").as_str())
            );
            assert_eq!(
                host.committed_document_authority(tab).unwrap(),
                Some(committed)
            );
            assert_eq!(host.host.active_navigation_contexts(), 2);
            previous = current;
        }
        assert!(matches!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Committed { location, status: 200, .. }
                if location == "https://same.example/target"
        ));
        assert_eq!(stats.lock().unwrap().starts, 4);
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert_ne!(
            host.committed_document_authority(tab).unwrap(),
            Some(committed)
        );
        assert_eq!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Stale
        );
    }

    #[test]
    fn rejected_redirects_and_cancelled_followup_preserve_committed_document() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let original = host
            .begin_navigation(tab, "https://same.example/original")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(original).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let committed = host.committed_document_authority(tab).unwrap().unwrap();
        for (path, error) in [
            ("redirect-loop", "RedirectLoop"),
            ("redirect-external", "RedirectBlocked"),
        ] {
            let request = host
                .begin_navigation(tab, format!("https://same.example/{path}"))
                .unwrap()
                .unwrap();
            let starts = stats.lock().unwrap().starts;
            assert!(matches!(
                host.poll_navigation(request).unwrap(),
                EngineNavigationPoll::Failed { message }
                    if message == format!("Document navigation failed: {error}")
            ));
            assert_eq!(stats.lock().unwrap().starts, starts);
            assert_eq!(
                host.committed_document_authority(tab).unwrap(),
                Some(committed)
            );
            assert_eq!(host.host.active_navigation_contexts(), 1);
        }
        let request = host
            .begin_navigation(tab, "https://same.example/redirect-first")
            .unwrap()
            .unwrap();
        assert_eq!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Pending
        );
        assert!(host.cancel_navigation(request).unwrap());
        assert_eq!(stats.lock().unwrap().cancels, 1);
        assert_eq!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Stale
        );
        assert_eq!(
            host.committed_document_authority(tab).unwrap(),
            Some(committed)
        );
        assert_eq!(host.host.active_navigation_contexts(), 1);
    }

    #[test]
    fn followup_transport_failure_preserves_prior_committed_authority() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(Some(3));
        host.create_view(tab).unwrap();
        let original = host
            .begin_navigation(tab, "https://same.example/original")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(original).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let committed = host.committed_document_authority(tab).unwrap().unwrap();
        let request = host
            .begin_navigation(tab, "https://same.example/redirect-first")
            .unwrap()
            .unwrap();
        assert_eq!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Pending
        );
        assert!(matches!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Failed { .. }
        ));
        assert_eq!(
            host.committed_document_authority(tab).unwrap(),
            Some(committed)
        );
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert_eq!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Stale
        );
    }

    #[test]
    fn superseding_redirect_followup_retires_only_the_old_pending_context() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let original = host
            .begin_navigation(tab, "https://same.example/original")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(original).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let committed = host.committed_document_authority(tab).unwrap().unwrap();
        let redirect = host
            .begin_navigation(tab, "https://same.example/redirect-first")
            .unwrap()
            .unwrap();
        assert_eq!(
            host.poll_navigation(redirect).unwrap(),
            EngineNavigationPoll::Pending
        );
        let old = host.pending_navigation_for(redirect).unwrap().unwrap();
        assert!(!old.exchange.is_initial());
        let replacement = host
            .begin_navigation(tab, "https://same.example/replacement")
            .unwrap()
            .unwrap();
        assert!(replacement.navigation_id() > redirect.navigation_id());
        assert_eq!(stats.lock().unwrap().cancels, 1);
        assert!(host.host.navigation_context(old.context).is_err());
        assert_eq!(
            host.poll_navigation(redirect).unwrap(),
            EngineNavigationPoll::Stale
        );
        assert!(!host.cancel_navigation(redirect).unwrap());
        assert_eq!(
            host.committed_document_authority(tab).unwrap(),
            Some(committed)
        );
        assert_eq!(host.host.active_navigation_contexts(), 2);
        assert!(matches!(
            host.poll_navigation(replacement).unwrap(),
            EngineNavigationPoll::Committed { location, status: 200, .. }
                if location == "https://same.example/replacement"
        ));
        assert_eq!(stats.lock().unwrap().starts, 4);
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert_ne!(
            host.committed_document_authority(tab).unwrap(),
            Some(committed)
        );
    }

    #[test]
    fn linked_stylesheet_uses_committed_authority_and_changes_paint() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let navigation = host
            .begin_navigation(tab, "https://same.example/stylesheet")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(navigation).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let document = host.committed_document_authority(tab).unwrap().unwrap();
        assert!(!host.has_pending_document_resources());
        let frame = host.begin_frame(tab).unwrap().unwrap();
        let before = host
            .render_frame(frame, Viewport::new(240, 96))
            .unwrap()
            .inner
            .framebuffer
            .to_rgba8();
        host.complete_frame(frame).unwrap();
        assert!(host.has_pending_document_resources());
        assert_eq!(stats.lock().unwrap().starts, 1);
        assert_eq!(host.poll_document_resources().unwrap(), None);
        assert_eq!(stats.lock().unwrap().starts, 2);
        assert_eq!(
            host.poll_document_resources().unwrap(),
            Some((document, rarog_engine::RequestDestination::Style))
        );
        assert!(!host.has_pending_document_resources());
        let frame = host.begin_frame(tab).unwrap().unwrap();
        let after = host
            .render_frame(frame, Viewport::new(240, 96))
            .unwrap()
            .inner
            .framebuffer
            .to_rgba8();
        host.complete_frame(frame).unwrap();
        assert_ne!(before, after);
        assert!(after.chunks_exact(4).any(|pixel| pixel == [0, 255, 0, 255]));
        assert_eq!(
            host.committed_document_authority(tab).unwrap(),
            Some(document)
        );
        assert!(!host.has_pending_document_resources());
        assert_eq!(stats.lock().unwrap().starts, 2);
        assert_eq!(host.host.active_navigation_contexts(), 1);
    }

    #[test]
    fn linked_png_changes_paint_and_releases_budget_on_replacement() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let navigation = host
            .begin_navigation(tab, "https://same.example/image-document")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(navigation).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let document = host.committed_document_authority(tab).unwrap().unwrap();
        let frame = host.begin_frame(tab).unwrap().unwrap();
        let before = host
            .render_frame(frame, Viewport::new(240, 96))
            .unwrap()
            .inner
            .framebuffer
            .to_rgba8();
        host.complete_frame(frame).unwrap();
        assert_eq!(host.poll_document_resources().unwrap(), None);
        assert_eq!(
            host.poll_document_resources().unwrap(),
            Some((document, rarog_engine::RequestDestination::Image))
        );
        assert_eq!(host.views.get(&tab).unwrap().image_pixels, 4);
        assert_eq!(host.poll_document_resources().unwrap(), None);
        assert_eq!(host.poll_document_resources().unwrap(), None);
        assert!(!host.has_pending_document_resources());
        assert_eq!(stats.lock().unwrap().starts, 3);
        assert_eq!(host.views.get(&tab).unwrap().image_pixels, 4);

        let frame = host.begin_frame(tab).unwrap().unwrap();
        let after = host
            .render_frame(frame, Viewport::new(240, 96))
            .unwrap()
            .inner
            .framebuffer
            .to_rgba8();
        host.complete_frame(frame).unwrap();
        assert_ne!(before, after);
        assert!(
            after
                .chunks_exact(4)
                .any(|pixel| pixel == [17, 119, 231, 255])
        );
        host.load_internal_page(tab, EngineInternalPage::Start)
            .unwrap();
        assert_eq!(host.views.get(&tab).unwrap().image_pixels, 0);
        assert!(!host.has_pending_document_resources());
    }

    #[test]
    fn replacing_document_cancels_active_stylesheet_before_releasing_context() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let navigation = host
            .begin_navigation(tab, "https://same.example/stylesheet")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(navigation).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let document = host.committed_document_authority(tab).unwrap().unwrap();
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(240, 96)).unwrap();
        host.complete_frame(frame).unwrap();
        host.poll_document_resources().unwrap();
        assert!(host.has_pending_document_resources());
        let replacement = host
            .begin_navigation(tab, "https://same.example/replacement")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(replacement).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        assert_eq!(stats.lock().unwrap().cancels, 1);
        assert!(!host.has_pending_document_resources());
        assert_eq!(host.poll_document_resources().unwrap(), None);
        assert_ne!(
            host.committed_document_authority(tab).unwrap(),
            Some(document)
        );
        assert_eq!(host.host.active_navigation_contexts(), 1);
    }

    #[test]
    fn local_document_replacement_retires_stylesheet_transport() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let navigation = host
            .begin_navigation(tab, "https://same.example/stylesheet")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(navigation).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(240, 96)).unwrap();
        host.complete_frame(frame).unwrap();
        host.poll_document_resources().unwrap();
        assert!(host.has_pending_document_resources());
        host.load_local_html(tab, "<p>Local</p>").unwrap();
        assert!(!host.has_pending_document_resources());
        assert_eq!(host.poll_document_resources().unwrap(), None);
        assert_eq!(stats.lock().unwrap().cancels, 1);
        assert_eq!(host.host.active_navigation_contexts(), 0);
        assert_eq!(host.committed_document_authority(tab).unwrap(), None);
    }

    #[test]
    fn closing_view_retires_stylesheet_transport() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let navigation = host
            .begin_navigation(tab, "https://same.example/stylesheet")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(navigation).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(240, 96)).unwrap();
        host.complete_frame(frame).unwrap();
        host.poll_document_resources().unwrap();
        assert!(host.has_pending_document_resources());
        assert!(host.close_view(tab).unwrap());
        assert!(!host.has_pending_document_resources());
        assert_eq!(host.poll_document_resources().unwrap(), None);
        assert_eq!(stats.lock().unwrap().cancels, 1);
        assert_eq!(host.host.active_navigation_contexts(), 0);
    }

    #[test]
    fn stylesheet_transport_failure_keeps_document_and_does_not_retry() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(Some(2));
        host.create_view(tab).unwrap();
        let navigation = host
            .begin_navigation(tab, "https://same.example/stylesheet")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(navigation).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let document = host.committed_document_authority(tab).unwrap().unwrap();
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(240, 96)).unwrap();
        host.complete_frame(frame).unwrap();
        host.poll_document_resources().unwrap();
        assert_eq!(host.poll_document_resources().unwrap(), None);
        assert!(!host.has_pending_document_resources());
        assert_eq!(
            host.committed_document_authority(tab).unwrap(),
            Some(document)
        );
        assert_eq!(stats.lock().unwrap().starts, 2);
        assert_eq!(host.host.active_navigation_contexts(), 1);
    }

    #[test]
    fn linked_css_respects_rarog_document_mode_across_navigation() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let mut previous = None;

        for (path, expected_green) in [
            ("legacy-css", true),
            ("standards-css", false),
            ("legacy-css", true),
        ] {
            let location = format!("https://same.example/{path}");
            let request = host.begin_navigation(tab, &location).unwrap().unwrap();
            assert!(matches!(
                host.poll_navigation(request).unwrap(),
                EngineNavigationPoll::Committed { .. }
            ));
            let document = host.committed_document_authority(tab).unwrap().unwrap();
            assert_ne!(previous, Some(document));
            let frame = host.begin_frame(tab).unwrap().unwrap();
            let before = host
                .render_frame(frame, Viewport::new(240, 96))
                .unwrap()
                .inner
                .framebuffer
                .to_rgba8();
            host.complete_frame(frame).unwrap();
            assert!(
                !before
                    .chunks_exact(4)
                    .any(|pixel| pixel == [0, 255, 0, 255])
            );
            assert!(host.has_pending_document_resources());
            assert_eq!(host.poll_document_resources().unwrap(), None);
            assert_eq!(
                host.poll_document_resources().unwrap(),
                Some((document, rarog_engine::RequestDestination::Style))
            );
            let frame = host.begin_frame(tab).unwrap().unwrap();
            let after = host
                .render_frame(frame, Viewport::new(240, 96))
                .unwrap()
                .inner
                .framebuffer
                .to_rgba8();
            host.complete_frame(frame).unwrap();
            assert_eq!(
                after.chunks_exact(4).any(|pixel| pixel == [0, 255, 0, 255]),
                expected_green
            );
            assert_eq!(
                host.committed_document_authority(tab).unwrap(),
                Some(document)
            );
            assert_eq!(host.host.active_navigation_contexts(), 1);
            assert!(!host.has_pending_document_resources());
            previous = Some(document);
        }
        assert_eq!(stats.lock().unwrap().starts, 6);
    }

    #[test]
    fn linked_attribute_selectors_and_hidden_links_use_rarog_paint() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let mut previous = None;
        let has_color =
            |pixels: &[u8], color: [u8; 4]| pixels.chunks_exact(4).any(|pixel| pixel == color);

        for (path, expected_green) in [
            ("attribute-links", true),
            ("attribute-links-no-match", false),
        ] {
            let location = format!("https://same.example/{path}");
            let request = host.begin_navigation(tab, &location).unwrap().unwrap();
            assert!(matches!(
                host.poll_navigation(request).unwrap(),
                EngineNavigationPoll::Committed { .. }
            ));
            let document = host.committed_document_authority(tab).unwrap().unwrap();
            assert_ne!(previous, Some(document));
            let frame = host.begin_frame(tab).unwrap().unwrap();
            let before = host
                .render_frame(frame, Viewport::new(240, 96))
                .unwrap()
                .inner
                .framebuffer
                .to_rgba8();
            host.complete_frame(frame).unwrap();
            assert!(!has_color(&before, [255, 0, 0, 255]));
            assert!(!has_color(&before, [0, 255, 0, 255]));
            assert!(host.has_pending_document_resources());
            assert_eq!(host.poll_document_resources().unwrap(), None);
            assert_eq!(
                host.poll_document_resources().unwrap(),
                Some((document, rarog_engine::RequestDestination::Style))
            );
            let frame = host.begin_frame(tab).unwrap().unwrap();
            let after = host
                .render_frame(frame, Viewport::new(240, 96))
                .unwrap()
                .inner
                .framebuffer
                .to_rgba8();
            host.complete_frame(frame).unwrap();
            assert!(!has_color(&after, [255, 0, 0, 255]));
            assert_eq!(has_color(&after, [0, 255, 0, 255]), expected_green);
            let point = rarog_types::Point { x: 10.0, y: 10.0 };
            let prepared = host
                .prepare_painted_link_navigation(document, point)
                .unwrap()
                .expect("visible painted link");
            assert_eq!(prepared.location(), "https://same.example/target");
            assert_eq!(prepared.authority(), document);
            assert!(host.discard_prepared_link_navigation(prepared).unwrap());
            assert_eq!(
                host.committed_document_authority(tab).unwrap(),
                Some(document)
            );
            assert_eq!(host.host.active_navigation_contexts(), 1);
            assert!(!host.has_pending_document_resources());
            previous = Some(document);
        }
        assert_eq!(stats.lock().unwrap().starts, 4);
    }

    #[test]
    fn committed_title_is_observed_from_rarog_and_clears_on_replacement() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        assert_eq!(host.committed_document_title(tab).unwrap(), None);
        let request = host
            .begin_navigation(tab, "https://same.example/title")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(request).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        assert_eq!(host.committed_document_title(tab).unwrap(), None);
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(240, 96)).unwrap();
        host.complete_frame(frame).unwrap();
        assert_eq!(
            host.committed_document_title(tab).unwrap().as_deref(),
            Some("Zorya & Рарог")
        );
        let invalid = host
            .begin_navigation(tab, "https://same.example/utf8-invalid")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(invalid).unwrap(),
            EngineNavigationPoll::Failed { .. }
        ));
        assert_eq!(
            host.committed_document_title(tab).unwrap().as_deref(),
            Some("Zorya & Рарог")
        );
        host.load_internal_page(tab, EngineInternalPage::Start)
            .unwrap();
        assert_eq!(host.committed_document_title(tab).unwrap(), None);
    }

    #[test]
    fn root_scroll_is_bound_to_the_exact_committed_document() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(None);
        host.create_view(tab).unwrap();
        let first = host
            .begin_navigation(tab, "https://same.example/scroll")
            .unwrap()
            .unwrap();
        assert!(matches!(
            host.poll_navigation(first).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let authority = host.committed_document_authority(tab).unwrap().unwrap();
        assert!(!host.scroll_root_for_document(tab, authority, 20.0).unwrap());

        let initial = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(initial, Viewport::new(100, 80)).unwrap();
        host.complete_frame(initial).unwrap();
        for delta in [f32::NAN, f32::INFINITY, 0.0, MAX_ROOT_SCROLL_DELTA + 1.0] {
            assert!(
                !host
                    .scroll_root_for_document(tab, authority, delta)
                    .unwrap()
            );
        }
        assert!(host.scroll_root_for_document(tab, authority, 50.0).unwrap());
        let next = host.begin_frame(tab).unwrap().unwrap();
        let frame = host.render_frame(next, Viewport::new(100, 80)).unwrap();
        assert_eq!(frame.inner.viewport_translation.y, -50.0);
        host.complete_frame(next).unwrap();

        let replacement = host
            .begin_navigation(tab, "https://same.example/scroll")
            .unwrap()
            .unwrap();
        assert!(
            !host
                .scroll_root_for_document(tab, authority, -20.0)
                .unwrap()
        );
        assert!(matches!(
            host.poll_navigation(replacement).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        let current = host.committed_document_authority(tab).unwrap().unwrap();
        assert_ne!(current, authority);
        assert!(!host.scroll_root_for_document(tab, authority, 20.0).unwrap());
        let frame = host.begin_frame(tab).unwrap().unwrap();
        host.render_frame(frame, Viewport::new(100, 80)).unwrap();
        host.complete_frame(frame).unwrap();
        assert!(host.scroll_root_for_document(tab, current, 20.0).unwrap());
        assert!(host.close_view(tab).unwrap());
        assert!(!host.scroll_root_for_document(tab, current, 20.0).unwrap());
    }

    #[test]
    fn blocked_navigation_mints_no_authority_and_preserves_committed_authority() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).expect("view");

        for location in [
            "../relative",
            "file:///tmp/zorya",
            "data:text/plain,zorya",
            "mailto:zorya@example.com",
            "zorya-external:payload",
        ] {
            assert_eq!(
                host.begin_navigation(tab, location)
                    .expect("blocked navigation result"),
                None,
                "{location}"
            );
        }
        assert_eq!(stats.lock().expect("stats").starts, 0);
        assert_eq!(host.host.active_navigation_contexts(), 0);
        assert_eq!(host.host.active_capabilities(), 0);
        assert_eq!(host.host.active_network_operations(), 0);
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("empty committed authority"),
            None
        );

        let committed = host
            .begin_navigation(tab, "https://committed.example/")
            .expect("begin committed")
            .expect("forwarded");
        assert!(matches!(
            host.poll_navigation(committed).expect("commit"),
            EngineNavigationPoll::Committed { .. }
        ));
        let authority = host
            .committed_document_authority(tab)
            .expect("committed authority query")
            .expect("committed authority");

        assert_eq!(
            host.begin_navigation(tab, "file:///tmp/replacement")
                .expect("blocked replacement result"),
            None
        );
        assert_eq!(stats.lock().expect("stats").starts, 1);
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert_eq!(host.host.active_capabilities(), 0);
        assert_eq!(host.host.active_network_operations(), 0);
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("authority after blocked replacement"),
            Some(authority)
        );
    }

    #[test]
    fn committed_authority_tracks_same_site_reuse_and_cross_site_replacement() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(None);
        host.create_view(tab).expect("view");
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("empty authority"),
            None
        );

        let first = host
            .begin_navigation(tab, "https://same.example/first")
            .expect("begin first")
            .expect("first forwarded");
        assert!(matches!(
            host.poll_navigation(first).expect("poll first"),
            EngineNavigationPoll::Committed { .. }
        ));
        let first_authority = host
            .committed_document_authority(tab)
            .expect("first authority query")
            .expect("first authority");
        assert_eq!(first_authority.tab(), tab);
        assert!(first_authority.host_instance().get() > 0);
        assert!(first_authority.view_generation() > 0);
        assert!(first_authority.navigation_context().get() > 0);
        assert!(first_authority.site_process().get() > 0);

        let same_site = host
            .begin_navigation(tab, "https://same.example/second")
            .expect("begin same-site")
            .expect("same-site forwarded");
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("pending same-site authority"),
            Some(first_authority)
        );
        assert!(matches!(
            host.poll_navigation(same_site).expect("poll same-site"),
            EngineNavigationPoll::Committed { .. }
        ));
        let same_site_authority = host
            .committed_document_authority(tab)
            .expect("same-site authority query")
            .expect("same-site authority");
        assert_eq!(
            same_site_authority.host_instance(),
            first_authority.host_instance()
        );
        assert_ne!(
            same_site_authority.navigation_context(),
            first_authority.navigation_context()
        );
        assert_eq!(
            same_site_authority.site_process(),
            first_authority.site_process()
        );
        assert_eq!(
            same_site_authority.view_generation(),
            first_authority.view_generation()
        );

        let cross_site = host
            .begin_navigation(tab, "https://other.invalid/")
            .expect("begin cross-site")
            .expect("cross-site forwarded");
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("pending cross-site authority"),
            Some(same_site_authority)
        );
        assert!(matches!(
            host.poll_navigation(cross_site).expect("poll cross-site"),
            EngineNavigationPoll::Committed { .. }
        ));
        let cross_site_authority = host
            .committed_document_authority(tab)
            .expect("cross-site authority query")
            .expect("cross-site authority");
        assert_eq!(
            cross_site_authority.host_instance(),
            first_authority.host_instance()
        );
        assert_ne!(
            cross_site_authority.navigation_context(),
            same_site_authority.navigation_context()
        );
        assert_ne!(
            cross_site_authority.site_process(),
            same_site_authority.site_process()
        );
        assert_eq!(
            cross_site_authority.view_generation(),
            first_authority.view_generation()
        );
    }

    #[test]
    fn successful_remote_navigation_promotes_target_before_retiring_committed_context() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(None);
        host.create_view(tab).expect("view");

        let first = host
            .begin_navigation(tab, "https://first.example/")
            .expect("begin first")
            .expect("first forwarded");
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert!(matches!(
            host.poll_navigation(first).expect("poll first"),
            EngineNavigationPoll::Committed { .. }
        ));
        let first_context = host
            .views
            .get(&tab)
            .and_then(|hosted| hosted.committed_context)
            .expect("first committed context");

        let second = host
            .begin_navigation(tab, "https://second.example/")
            .expect("begin second")
            .expect("second forwarded");
        assert_eq!(host.host.active_navigation_contexts(), 2);
        assert_eq!(
            host.views
                .get(&tab)
                .and_then(|hosted| hosted.committed_context),
            Some(first_context)
        );

        assert!(matches!(
            host.poll_navigation(second).expect("poll second"),
            EngineNavigationPoll::Committed { .. }
        ));
        let second_context = host
            .views
            .get(&tab)
            .and_then(|hosted| hosted.committed_context)
            .expect("second committed context");
        assert_ne!(second_context, first_context);
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert!(host.host.navigation_context(first_context).is_err());
        assert!(host.host.navigation_context(second_context).is_ok());
    }

    #[test]
    fn network_failure_closes_only_pending_target_authority() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(Some(2));
        host.create_view(tab).expect("view");

        let committed = host
            .begin_navigation(tab, "https://committed.example/")
            .expect("begin committed")
            .expect("forwarded");
        assert!(matches!(
            host.poll_navigation(committed).expect("commit"),
            EngineNavigationPoll::Committed { .. }
        ));
        let committed_context = host
            .views
            .get(&tab)
            .and_then(|hosted| hosted.committed_context)
            .expect("committed context");
        let committed_authority = host
            .committed_document_authority(tab)
            .expect("committed authority query")
            .expect("committed authority");

        let failing = host
            .begin_navigation(tab, "https://failing.example/")
            .expect("begin failing")
            .expect("forwarded");
        assert_eq!(host.host.active_navigation_contexts(), 2);
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("pending failing authority"),
            Some(committed_authority)
        );
        assert!(matches!(
            host.poll_navigation(failing).expect("network failure"),
            EngineNavigationPoll::Failed { message }
                if message == "Network navigation failed: Network"
        ));
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert_eq!(
            host.views
                .get(&tab)
                .and_then(|hosted| hosted.committed_context),
            Some(committed_context)
        );
        assert!(host.host.navigation_context(committed_context).is_ok());
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("authority after failure"),
            Some(committed_authority)
        );

        let failing = host
            .begin_navigation(tab, "https://failing.example/connection-failure")
            .expect("begin connection failure")
            .expect("forwarded");
        assert!(matches!(
            host.poll_navigation(failing).expect("connection failure"),
            EngineNavigationPoll::Failed { message }
                if message == "Network navigation failed: Connection"
        ));
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert_eq!(
            host.committed_document_authority(tab).unwrap(),
            Some(committed_authority)
        );
    }

    #[test]
    fn newer_remote_navigation_cancels_and_closes_superseded_pending_authority() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).expect("view");

        let stale = host
            .begin_navigation(tab, "https://stale.example/")
            .expect("begin stale")
            .expect("forwarded");
        let current = host
            .begin_navigation(tab, "https://current.example/")
            .expect("begin current")
            .expect("forwarded");

        assert!(current.navigation_id() > stale.navigation_id());
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert_eq!(stats.lock().expect("stats").cancels, 1);
        assert_eq!(
            host.poll_navigation(stale).expect("stale poll"),
            EngineNavigationPoll::Stale
        );
        assert!(matches!(
            host.poll_navigation(current).expect("current poll"),
            EngineNavigationPoll::Committed { .. }
        ));
    }

    #[test]
    fn supersession_cleanup_failure_cancels_new_rarog_navigation() {
        let tab = initial_tab();
        let stats = Arc::new(Mutex::new(FixtureNetworkStats::default()));
        let network = FixtureNetwork::new(None, true, Arc::clone(&stats));
        let mut host = EngineHost::with_network(Some(Box::new(network))).expect("engine host");
        host.create_view(tab).expect("view");

        host.begin_navigation(tab, "https://stale.example/")
            .expect("begin stale")
            .expect("forwarded");
        assert!(matches!(
            host.begin_navigation(tab, "https://cleanup-fails.example/"),
            Err(EngineHostError::Host(_))
        ));

        let current = host
            .begin_navigation(tab, "https://current.example/")
            .expect("new Rarog navigation was cancelled after cleanup failure")
            .expect("forwarded");
        assert!(current.navigation_id() > 0);
    }

    #[test]
    fn close_view_attempts_committed_cleanup_after_pending_cleanup_failure() {
        let tab = initial_tab();
        let stats = Arc::new(Mutex::new(FixtureNetworkStats::default()));
        let network = FixtureNetwork::new(None, true, Arc::clone(&stats));
        let mut host = EngineHost::with_network(Some(Box::new(network))).expect("engine host");
        host.create_view(tab).expect("view");

        let committed = host
            .begin_navigation(tab, "https://committed.example/")
            .expect("begin committed")
            .expect("forwarded");
        assert!(matches!(
            host.poll_navigation(committed).expect("commit"),
            EngineNavigationPoll::Committed { .. }
        ));
        let committed_context = host
            .views
            .get(&tab)
            .and_then(|hosted| hosted.committed_context)
            .expect("committed context");

        host.begin_navigation(tab, "https://pending.example/")
            .expect("begin pending")
            .expect("forwarded");
        assert!(matches!(
            host.close_view(tab),
            Err(EngineHostError::Host(_))
        ));
        assert!(host.host.navigation_context(committed_context).is_err());
    }

    #[test]
    fn cancellation_without_transport_still_closes_pending_context() {
        let tab = initial_tab();
        let stats = Arc::new(Mutex::new(FixtureNetworkStats::default()));
        let network = FixtureNetwork::new(None, false, Arc::clone(&stats));
        let mut host = EngineHost::with_network(Some(Box::new(network))).expect("engine host");
        host.create_view(tab).expect("view");

        let request = host
            .begin_navigation(tab, "https://pending.example/")
            .expect("begin")
            .expect("forwarded");
        let context = host
            .views
            .get(&tab)
            .and_then(|hosted| hosted.pending_navigation)
            .expect("pending authority")
            .context;
        host.network = None;

        assert!(matches!(
            host.cancel_navigation(request),
            Err(EngineHostError::Host(_))
        ));
        assert!(host.host.navigation_context(context).is_err());
    }

    #[test]
    fn cancelling_remote_navigation_keeps_committed_authority_alive() {
        let tab = initial_tab();
        let (mut host, stats) = engine_host_with_fixture(None);
        host.create_view(tab).expect("view");

        let committed = host
            .begin_navigation(tab, "https://committed.example/")
            .expect("begin committed")
            .expect("forwarded");
        assert!(matches!(
            host.poll_navigation(committed).expect("commit"),
            EngineNavigationPoll::Committed { .. }
        ));
        let committed_context = host
            .views
            .get(&tab)
            .and_then(|hosted| hosted.committed_context)
            .expect("committed context");
        let committed_authority = host
            .committed_document_authority(tab)
            .expect("committed authority query")
            .expect("committed authority");

        let pending = host
            .begin_navigation(tab, "https://pending.example/")
            .expect("begin pending")
            .expect("forwarded");
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("pending authority query"),
            Some(committed_authority)
        );
        assert!(host.cancel_navigation(pending).expect("cancel"));
        assert_eq!(host.host.active_navigation_contexts(), 1);
        assert_eq!(stats.lock().expect("stats").cancels, 1);
        assert!(host.host.navigation_context(committed_context).is_ok());
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("authority after cancel"),
            Some(committed_authority)
        );
        assert!(!host.cancel_navigation(pending).expect("stale cancel"));
    }

    #[test]
    fn recreated_view_invalidates_committed_authority_by_generation() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(None);
        host.create_view(tab).expect("first view");

        let first = host
            .begin_navigation(tab, "https://same.example/first")
            .expect("begin first")
            .expect("first forwarded");
        assert!(matches!(
            host.poll_navigation(first).expect("commit first"),
            EngineNavigationPoll::Committed { .. }
        ));
        let stale_authority = host
            .committed_document_authority(tab)
            .expect("first authority query")
            .expect("first authority");

        assert!(host.close_view(tab).expect("close first view"));
        host.create_view(tab).expect("replacement view");
        assert_eq!(
            host.committed_document_authority(tab)
                .expect("replacement empty authority"),
            None
        );

        let replacement = host
            .begin_navigation(tab, "https://same.example/replacement")
            .expect("begin replacement")
            .expect("replacement forwarded");
        assert!(matches!(
            host.poll_navigation(replacement)
                .expect("commit replacement"),
            EngineNavigationPoll::Committed { .. }
        ));
        let current_authority = host
            .committed_document_authority(tab)
            .expect("replacement authority query")
            .expect("replacement authority");
        assert_ne!(
            current_authority.view_generation(),
            stale_authority.view_generation()
        );
        assert_ne!(
            current_authority.navigation_context(),
            stale_authority.navigation_context()
        );
        assert_ne!(
            current_authority.site_process(),
            stale_authority.site_process()
        );
    }

    #[test]
    fn retired_host_authority_fails_closed_instead_of_guessing_process_identity() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(None);
        host.create_view(tab).expect("view");

        let committed = host
            .begin_navigation(tab, "https://lost.example/")
            .expect("begin committed")
            .expect("forwarded");
        assert!(matches!(
            host.poll_navigation(committed).expect("commit"),
            EngineNavigationPoll::Committed { .. }
        ));
        let authority = host
            .committed_document_authority(tab)
            .expect("authority before process loss")
            .expect("remote authority before process loss");
        let source = host
            .committed_document_source(tab)
            .expect("source before process loss")
            .expect("remote source before process loss");
        assert_eq!(source.authority(), authority);
        let mut tracker = EnginePrivilegedRequestTracker::try_new(1).expect("tracker");
        let request = tracker
            .register_network(&source, "https://lost.example/resource")
            .expect("register exact Network request");
        let context = host
            .views
            .get(&tab)
            .and_then(|hosted| hosted.committed_context)
            .expect("committed context");
        let site = host
            .host
            .navigation_context(context)
            .expect("live context")
            .site()
            .clone();
        let process = host.host.process_for_site(&site).expect("live process");
        host.host.process_lost(process).expect("process loss");

        assert_eq!(
            host.committed_document_authority(tab),
            Err(EngineHostError::InconsistentNavigationState { tab })
        );
        assert_eq!(
            tracker.preflight_network_once(&host, request),
            Err(EnginePrivilegedRequestError::Host(
                EngineHostError::InconsistentNavigationState { tab }
            ))
        );
        assert_eq!(tracker.pending_requests(), 0);
    }

    #[test]
    fn retired_host_authority_fails_closed_for_clipboard_one_shot_source() {
        let tab = initial_tab();
        let (mut host, _) = engine_host_with_fixture(None);
        host.create_view(tab).expect("view");

        let committed = host
            .begin_navigation(tab, "https://lost-clipboard.example/")
            .expect("begin committed")
            .expect("forwarded");
        assert!(matches!(
            host.poll_navigation(committed).expect("commit"),
            EngineNavigationPoll::Committed { .. }
        ));
        let source = host
            .committed_document_source(tab)
            .expect("source before process loss")
            .expect("remote source before process loss");
        let mut tracker = EnginePrivilegedRequestTracker::try_new(1).expect("tracker");
        let request = tracker
            .register_clipboard_read(&source)
            .expect("register exact Clipboard request");

        let context = host
            .views
            .get(&tab)
            .and_then(|hosted| hosted.committed_context)
            .expect("committed context");
        let site = host
            .host
            .navigation_context(context)
            .expect("live context")
            .site()
            .clone();
        let process = host.host.process_for_site(&site).expect("live process");
        host.host.process_lost(process).expect("process loss");

        assert_eq!(
            host.committed_document_authority(tab),
            Err(EngineHostError::InconsistentNavigationState { tab })
        );
        assert_eq!(
            tracker.request_clipboard_permission_once(&host, request),
            Err(EnginePrivilegedRequestError::Host(
                EngineHostError::InconsistentNavigationState { tab }
            ))
        );
        assert_eq!(tracker.pending_requests(), 0);
    }

    #[test]
    fn internal_document_token_exhaustion_fails_before_replacing_current_document() {
        let tab = initial_tab();
        let mut host = EngineHost::new().expect("engine host");
        host.create_view(tab).expect("view");
        host.next_internal_document_token = u64::MAX;

        let current = host
            .load_internal_page(tab, EngineInternalPage::Start)
            .expect("last internal document token");
        assert_eq!(current.document().get(), u64::MAX);
        assert_eq!(
            host.committed_internal_page_authority(tab),
            Ok(Some(current))
        );

        assert_eq!(
            host.load_internal_page(tab, EngineInternalPage::Start),
            Err(EngineHostError::InternalDocumentIdentitySpaceExhausted)
        );
        assert_eq!(
            host.committed_internal_page_authority(tab),
            Ok(Some(current))
        );
    }

    #[test]
    fn foreign_frame_request_cannot_target_another_host() {
        let tab = initial_tab();
        let mut first = EngineHost::new().unwrap();
        let mut second = EngineHost::new().unwrap();
        for host in [&mut first, &mut second] {
            host.create_view(tab).unwrap();
            host.load_local_html(tab, "<p>frame</p>").unwrap();
        }
        let stale = first.begin_frame(tab).unwrap().unwrap();
        let current = second.begin_frame(tab).unwrap().unwrap();
        assert_eq!(stale.view_generation(), current.view_generation());
        assert_eq!(stale.request_id(), current.request_id());
        assert_ne!(stale, current);

        assert!(matches!(
            second.render_frame(stale, Viewport::new(640, 480)),
            Err(EngineHostError::StaleFrameRequest { .. })
        ));
        assert!(matches!(
            second.complete_frame(stale),
            Err(EngineHostError::StaleFrameRequest { .. })
        ));
        assert!(matches!(
            second.discard_frame(stale),
            Err(EngineHostError::StaleFrameRequest { .. })
        ));
        second
            .render_frame(current, Viewport::new(640, 480))
            .unwrap();
        second.complete_frame(current).unwrap();
        first.discard_frame(stale).unwrap();
    }

    #[test]
    fn foreign_navigation_request_cannot_poll_or_cancel_another_host() {
        let tab = initial_tab();
        let (mut first, _) = engine_host_with_fixture(None);
        let (mut second, stats) = engine_host_with_fixture(None);
        first.create_view(tab).unwrap();
        second.create_view(tab).unwrap();
        let stale = first
            .begin_navigation(tab, "https://first.example/")
            .unwrap()
            .unwrap();
        let current = second
            .begin_navigation(tab, "https://second.example/")
            .unwrap()
            .unwrap();
        assert_eq!(stale.view_generation(), current.view_generation());
        assert_eq!(stale.navigation_id(), current.navigation_id());
        assert_ne!(stale, current);

        assert_eq!(
            second.poll_navigation(stale).unwrap(),
            EngineNavigationPoll::Stale
        );
        assert!(!second.cancel_navigation(stale).unwrap());
        assert_eq!(stats.lock().unwrap().polls, 0);
        assert_eq!(stats.lock().unwrap().cancels, 0);
        assert!(matches!(
            second.poll_navigation(current).unwrap(),
            EngineNavigationPoll::Committed { .. }
        ));
        assert!(first.cancel_navigation(stale).unwrap());
    }

    #[test]
    fn local_document_load_retires_committed_context_even_if_pending_cancel_fails() {
        for internal in [false, true] {
            let tab = initial_tab();
            let stats = Arc::new(Mutex::new(FixtureNetworkStats::default()));
            let network = FixtureNetwork::new(None, true, Arc::clone(&stats));
            let mut host = EngineHost::with_network(Some(Box::new(network))).unwrap();
            host.create_view(tab).unwrap();

            let committed = host
                .begin_navigation(tab, "https://committed.example/")
                .unwrap()
                .unwrap();
            assert!(matches!(
                host.poll_navigation(committed).unwrap(),
                EngineNavigationPoll::Committed { .. }
            ));
            host.begin_navigation(tab, "https://pending.example/")
                .unwrap()
                .unwrap();

            let result = if internal {
                host.load_internal_page(tab, EngineInternalPage::Start)
                    .map(|_| ())
            } else {
                host.load_local_html(tab, "<p>local</p>")
            };
            assert!(matches!(result, Err(EngineHostError::Host(_))));
            assert_eq!(host.host.active_navigation_contexts(), 0);
            assert_eq!(host.host.active_capabilities(), 0);
            assert_eq!(host.host.active_network_operations(), 0);
            assert_eq!(host.committed_document_authority(tab).unwrap(), None);
            assert_eq!(host.committed_internal_page_authority(tab).unwrap(), None);
        }
    }

    #[test]
    fn discarded_request_is_requeued_by_rarog_scheduler() {
        let tab = initial_tab();
        let mut host = EngineHost::new().expect("engine host");
        host.create_view(tab).expect("view");
        host.load_local_html(tab, "<p>retry</p>")
            .expect("local document");

        let first = host
            .begin_frame(tab)
            .expect("begin frame")
            .expect("initial frame");
        host.discard_frame(first).expect("discard frame");
        let retry = host
            .begin_frame(tab)
            .expect("begin retry")
            .expect("discard requeues work");

        assert!(retry.request_id() > first.request_id());
        assert_eq!(retry.view_generation(), first.view_generation());
    }
}
