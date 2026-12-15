use super::{
    CredentialsMode, EngineCommittedDocumentAuthority, EngineHost, EngineHostError,
    HostControlErrorKind, NavigationContextCapability, NetworkOperationId, NetworkPoll, TabId,
};
use rarog_engine::{DocumentSubresourceError, DocumentSubresourceId, RequestDestination};
use std::time::{Duration, Instant};

const STYLESHEET_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_STYLESHEET_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy)]
pub(super) struct PendingStylesheet {
    document: EngineCommittedDocumentAuthority,
    resource: DocumentSubresourceId,
    capability: NavigationContextCapability,
    operation: NetworkOperationId,
    started: Instant,
}

impl EngineHost {
    pub(super) fn discover_stylesheets(&mut self, tab: TabId) -> Result<(), EngineHostError> {
        if self.committed_document_authority(tab)?.is_none() {
            return Ok(());
        }
        let hosted = self.view_mut(tab)?;
        if hosted.pending_navigation.is_some() || hosted.prepared_link.is_some() {
            return Ok(());
        }
        for resource in hosted.view.begin_document_subresources()? {
            if resource.destination() == RequestDestination::Style {
                hosted.stylesheets.push_back(resource);
            } else {
                let (id, _) = resource.into_parts();
                hosted.view.cancel_document_subresource(id);
            }
        }
        Ok(())
    }

    pub fn has_pending_stylesheets(&self) -> bool {
        self.pending_stylesheet.is_some()
            || self.views.values().any(|view| !view.stylesheets.is_empty())
    }

    // Poll at most one exchange per tick. The regular navigation transport remains asynchronous.
    pub fn poll_stylesheets(
        &mut self,
    ) -> Result<Option<EngineCommittedDocumentAuthority>, EngineHostError> {
        if let Some(pending) = self.pending_stylesheet {
            let tab = pending.document.tab();
            if self.committed_document_authority(tab)? != Some(pending.document) {
                self.cancel_stylesheets(tab)?;
                return Ok(None);
            }
            if pending.started.elapsed() >= STYLESHEET_TIMEOUT {
                self.cancel_active_stylesheet(pending)?;
                return Ok(None);
            }
            let hosted = self.view_mut(tab)?;
            // Never mutate paint while a staged link or replacement navigation owns this View.
            if hosted.pending_navigation.is_some() || hosted.prepared_link.is_some() {
                return Ok(None);
            }
            let network = self
                .network
                .as_deref_mut()
                .ok_or(EngineHostError::InconsistentNavigationState { tab })?;
            let poll = self.host.poll_navigation_context_network_operation(
                pending.capability,
                pending.operation,
                network,
            );
            if matches!(poll, Ok(NetworkPoll::Pending)) {
                return Ok(None);
            }
            self.pending_stylesheet = None;
            if let Err(error) = &poll
                && !matches!(error.kind, HostControlErrorKind::Fetch(_))
            {
                // Unexpected Host state is fatal; still try to retire the exact operation.
                if let Some(network) = self.network.as_deref_mut() {
                    let _ = self.host.cancel_navigation_context_network_operation(
                        pending.capability,
                        pending.operation,
                        network,
                    );
                }
            }
            self.host
                .revoke_navigation_context_capability(pending.capability)
                .map_err(|error| EngineHostError::Host(error.to_string()))?;
            match poll {
                Ok(NetworkPoll::Complete(response)) => {
                    let result = self.view_mut(tab)?.view.complete_document_subresource(
                        pending.resource,
                        response,
                        |_, _, _| None,
                    );
                    return match result {
                        Ok(applied) => Ok(applied.then_some(pending.document)),
                        Err(
                            error @ (DocumentSubresourceError::Render(_)
                            | DocumentSubresourceError::UnexpectedDestination),
                        ) => Err(EngineHostError::Navigation(error.to_string())),
                        Err(_) => Ok(None),
                    };
                }
                Err(error) => {
                    self.view_mut(tab)?
                        .view
                        .cancel_document_subresource(pending.resource);
                    if !matches!(error.kind, HostControlErrorKind::Fetch(_)) {
                        return Err(EngineHostError::Host(error.to_string()));
                    }
                    return Ok(None);
                }
                Ok(NetworkPoll::Pending) => unreachable!("pending returned above"),
            }
        }

        let Some(tab) = self.views.iter().find_map(|(&tab, view)| {
            (!view.stylesheets.is_empty()
                && view.pending_navigation.is_none()
                && view.prepared_link.is_none())
            .then_some(tab)
        }) else {
            return Ok(None);
        };
        let source = self
            .committed_document_source(tab)?
            .ok_or(EngineHostError::InconsistentNavigationState { tab })?;
        let resource = self
            .view_mut(tab)?
            .stylesheets
            .pop_front()
            .expect("queued resource");
        // Rarog owns Fetch policy; the transport projection retains only network fields.
        let destination = resource.destination();
        let (id, request) = resource.into_parts();
        let snapshot = self
            .host
            .navigation_context(source.authority().rarog_navigation_context())
            .map_err(|error| EngineHostError::Host(error.to_string()))?;
        if snapshot.origin() != Some(source.origin())
            || destination != RequestDestination::Style
            || request.url().origin().ok().as_ref() != Some(source.origin())
            || !matches!(request.url().scheme(), "http" | "https")
            || !request.url().username().is_empty()
            || request.url().password().is_some()
            || request.method().as_str() != "GET"
            || request.credentials() != CredentialsMode::Omit
            || request.body().is_some()
            || request.headers().values("authorization").next().is_some()
            || request.headers().values("cookie").next().is_some()
            || request
                .headers()
                .values("proxy-authorization")
                .next()
                .is_some()
            || request.max_response_body_bytes() > MAX_STYLESHEET_RESPONSE_BYTES
        {
            self.view_mut(tab)?.view.cancel_document_subresource(id);
            return Err(EngineHostError::InconsistentNavigationState { tab });
        }
        let network = self
            .network
            .as_deref_mut()
            .ok_or(EngineHostError::InconsistentNavigationState { tab })?;
        let capability = self
            .host
            .grant_navigation_context_network_capability(
                source.authority().rarog_navigation_context(),
            )
            .map_err(|error| EngineHostError::Host(error.to_string()))?;
        match self
            .host
            .start_navigation_context_network_operation(capability, request, network)
        {
            Ok(operation) => {
                self.pending_stylesheet = Some(PendingStylesheet {
                    document: source.authority(),
                    resource: id,
                    capability,
                    operation,
                    started: Instant::now(),
                });
            }
            Err(error) => {
                self.view_mut(tab)?.view.cancel_document_subresource(id);
                self.host
                    .revoke_navigation_context_capability(capability)
                    .map_err(|error| EngineHostError::Host(error.to_string()))?;
                if !matches!(error.kind, HostControlErrorKind::Fetch(_)) {
                    return Err(EngineHostError::Host(error.to_string()));
                }
            }
        }
        Ok(None)
    }

    pub(super) fn cancel_stylesheets(&mut self, tab: TabId) -> Result<(), EngineHostError> {
        let active = self
            .pending_stylesheet
            .filter(|pending| pending.document.tab() == tab);
        let hosted = self.view_mut(tab)?;
        while let Some(resource) = hosted.stylesheets.pop_front() {
            let (id, _) = resource.into_parts();
            hosted.view.cancel_document_subresource(id);
        }
        let Some(pending) = active else {
            return Ok(());
        };
        self.cancel_active_stylesheet(pending)
    }

    fn cancel_active_stylesheet(
        &mut self,
        pending: PendingStylesheet,
    ) -> Result<(), EngineHostError> {
        let tab = pending.document.tab();
        self.view_mut(tab)?
            .view
            .cancel_document_subresource(pending.resource);
        self.pending_stylesheet = None;
        let cancel = match self.network.as_deref_mut() {
            Some(network) => self
                .host
                .cancel_navigation_context_network_operation(
                    pending.capability,
                    pending.operation,
                    network,
                )
                .map_err(|error| EngineHostError::Host(error.to_string())),
            None => Err(EngineHostError::InconsistentNavigationState { tab }),
        };
        let revoke = self
            .host
            .revoke_navigation_context_capability(pending.capability)
            .map_err(|error| EngineHostError::Host(error.to_string()));
        cancel?;
        revoke
    }
}
