use super::image_decode::decode_png;
use super::{
    CredentialsMode, EngineCommittedDocumentAuthority, EngineHost, EngineHostError,
    HostControlErrorKind, NavigationContextCapability, NetworkOperationId, NetworkPoll, TabId,
};
use rarog_engine::{DocumentSubresourceError, DocumentSubresourceId, RequestDestination};
use std::time::{Duration, Instant};

const DOCUMENT_RESOURCE_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_DOCUMENT_RESOURCE_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MAX_DOCUMENT_IMAGE_PIXELS: u64 = 2 * 1024 * 1024;
const MAX_BROWSER_IMAGE_PIXELS: u64 = 8 * 1024 * 1024;

fn remaining_image_pixels(document_pixels: u64, browser_pixels: u64) -> u64 {
    MAX_DOCUMENT_IMAGE_PIXELS
        .saturating_sub(document_pixels)
        .min(MAX_BROWSER_IMAGE_PIXELS.saturating_sub(browser_pixels))
}

#[derive(Clone, Copy)]
pub(super) struct PendingDocumentResource {
    document: EngineCommittedDocumentAuthority,
    resource: DocumentSubresourceId,
    destination: RequestDestination,
    capability: NavigationContextCapability,
    operation: NetworkOperationId,
    started: Instant,
}

impl EngineHost {
    pub(super) fn discover_document_resources(
        &mut self,
        tab: TabId,
    ) -> Result<(), EngineHostError> {
        if self.committed_document_authority(tab)?.is_none() {
            return Ok(());
        }
        let hosted = self.view_mut(tab)?;
        if hosted.pending_navigation.is_some() || hosted.prepared_link.is_some() {
            return Ok(());
        }
        for resource in hosted.view.begin_document_subresources()? {
            if matches!(
                resource.destination(),
                RequestDestination::Style | RequestDestination::Image
            ) {
                hosted.document_resources.push_back(resource);
            } else {
                let (id, _) = resource.into_parts();
                hosted.view.cancel_document_subresource(id);
            }
        }
        Ok(())
    }

    pub fn has_pending_document_resources(&self) -> bool {
        self.pending_document_resource.is_some()
            || self
                .views
                .values()
                .any(|view| !view.document_resources.is_empty())
    }

    // Poll at most one exchange per tick. The regular navigation transport remains asynchronous.
    pub fn poll_document_resources(
        &mut self,
    ) -> Result<Option<(EngineCommittedDocumentAuthority, RequestDestination)>, EngineHostError>
    {
        if let Some(pending) = self.pending_document_resource {
            let tab = pending.document.tab();
            if self.committed_document_authority(tab)? != Some(pending.document) {
                self.cancel_document_resources(tab)?;
                return Ok(None);
            }
            if pending.started.elapsed() >= DOCUMENT_RESOURCE_TIMEOUT {
                self.cancel_active_document_resource(pending)?;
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
            self.pending_document_resource = None;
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
                    let total_pixels: u64 = self.views.values().map(|view| view.image_pixels).sum();
                    let hosted = self.view_mut(tab)?;
                    let remaining = remaining_image_pixels(hosted.image_pixels, total_pixels);
                    let mut decoded_pixels = 0;
                    let result = hosted.view.complete_document_subresource(
                        pending.resource,
                        response,
                        |mime, bytes, limits| {
                            let image = decode_png(mime, bytes, limits, remaining)?;
                            decoded_pixels = image.pixel_count();
                            Some(image)
                        },
                    );
                    return match result {
                        Ok(applied) => {
                            if applied {
                                hosted.image_pixels += decoded_pixels;
                            }
                            Ok(applied.then_some((pending.document, pending.destination)))
                        }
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
            (!view.document_resources.is_empty()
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
            .document_resources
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
            || !matches!(
                destination,
                RequestDestination::Style | RequestDestination::Image
            )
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
            || request.max_response_body_bytes() > MAX_DOCUMENT_RESOURCE_RESPONSE_BYTES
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
                self.pending_document_resource = Some(PendingDocumentResource {
                    document: source.authority(),
                    resource: id,
                    destination,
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

    pub(super) fn cancel_document_resources(&mut self, tab: TabId) -> Result<(), EngineHostError> {
        let active = self
            .pending_document_resource
            .filter(|pending| pending.document.tab() == tab);
        let hosted = self.view_mut(tab)?;
        while let Some(resource) = hosted.document_resources.pop_front() {
            let (id, _) = resource.into_parts();
            hosted.view.cancel_document_subresource(id);
        }
        let Some(pending) = active else {
            return Ok(());
        };
        self.cancel_active_document_resource(pending)
    }

    fn cancel_active_document_resource(
        &mut self,
        pending: PendingDocumentResource,
    ) -> Result<(), EngineHostError> {
        let tab = pending.document.tab();
        self.view_mut(tab)?
            .view
            .cancel_document_subresource(pending.resource);
        self.pending_document_resource = None;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_image_budget_is_bounded_per_document_and_browser() {
        assert_eq!(remaining_image_pixels(0, 0), MAX_DOCUMENT_IMAGE_PIXELS);
        assert_eq!(remaining_image_pixels(MAX_DOCUMENT_IMAGE_PIXELS - 3, 0), 3);
        assert_eq!(remaining_image_pixels(0, MAX_BROWSER_IMAGE_PIXELS - 2), 2);
        assert_eq!(remaining_image_pixels(MAX_DOCUMENT_IMAGE_PIXELS, 0), 0);
        assert_eq!(remaining_image_pixels(0, MAX_BROWSER_IMAGE_PIXELS), 0);
    }
}
