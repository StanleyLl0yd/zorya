use crate::{Tab, engine::EngineInternalPage};
use std::collections::VecDeque;

const MAX_RECENTLY_CLOSED_TABS: usize = 16;

#[derive(Default)]
pub(crate) struct RecentlyClosedTabs {
    locations: VecDeque<String>,
}

impl RecentlyClosedTabs {
    pub(crate) fn remember(&mut self, tab: &Tab) {
        let Some(entry) = tab.navigation().current_entry() else {
            return;
        };
        let location = entry.location();
        let location = if location == EngineInternalPage::Start.display_location() {
            location.to_owned()
        } else {
            let Ok(location) = crate::validate_startup_location(location) else {
                return;
            };
            location
        };
        if self.locations.len() == MAX_RECENTLY_CLOSED_TABS {
            let _ = self.locations.pop_front();
        }
        self.locations.push_back(location);
    }

    pub(crate) fn latest(&self) -> Option<&str> {
        self.locations.back().map(String::as_str)
    }

    pub(crate) fn consume_latest(&mut self, expected: &str) -> bool {
        if self.latest() != Some(expected) {
            return false;
        }
        self.locations.pop_back().is_some()
    }

    pub(crate) fn clear(&mut self) {
        self.locations.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BrowserApp;

    fn remember_location(recent: &mut RecentlyClosedTabs, location: &str, pending: bool) {
        let mut browser = BrowserApp::bootstrap().unwrap();
        let window = browser.windows().next().unwrap().id();
        let tab = browser.create_tab(window).unwrap();
        let navigation = browser
            .begin_navigation(window, tab, location)
            .unwrap()
            .intent()
            .id();
        browser
            .commit_navigation(window, tab, navigation, location)
            .unwrap();
        if pending {
            browser
                .begin_navigation(window, tab, "https://example.test/uncommitted")
                .unwrap();
        }
        let closed = browser.close_tab(window, tab).unwrap();
        recent.remember(closed.tab());
    }

    #[test]
    fn only_supported_committed_locations_are_remembered() {
        let mut recent = RecentlyClosedTabs::default();
        let mut browser = BrowserApp::bootstrap().unwrap();
        let window = browser.windows().next().unwrap().id();
        let tab = browser.create_tab(window).unwrap();
        recent.remember(browser.close_tab(window, tab).unwrap().tab());
        assert_eq!(recent.latest(), None);
        remember_location(&mut recent, "https://example.test/committed", true);
        assert_eq!(recent.latest(), Some("https://example.test/committed"));
        for location in [
            "file:///private.txt",
            "https://user:secret@example.test/",
            "data:text/html,test",
        ] {
            remember_location(&mut recent, location, false);
        }
        let oversized = format!(
            "https://example.test/{}",
            "x".repeat(crate::MAX_SESSION_LOCATION_BYTES)
        );
        remember_location(&mut recent, &oversized, false);
        assert_eq!(recent.latest(), Some("https://example.test/committed"));
        assert!(!recent.consume_latest("https://example.test/uncommitted"));
        assert!(recent.consume_latest("https://example.test/committed"));
        assert_eq!(recent.latest(), None);
        remember_location(
            &mut recent,
            EngineInternalPage::Start.display_location(),
            false,
        );
        assert_eq!(
            recent.latest(),
            Some(EngineInternalPage::Start.display_location())
        );
        recent.clear();
        assert_eq!(recent.latest(), None);
    }

    #[test]
    fn reopening_is_bounded_lifo_and_keeps_duplicate_visits_distinct() {
        let mut recent = RecentlyClosedTabs::default();
        for index in 0..=MAX_RECENTLY_CLOSED_TABS {
            remember_location(
                &mut recent,
                &format!("https://example.test/{index}"),
                false,
            );
        }
        for index in (1..=MAX_RECENTLY_CLOSED_TABS).rev() {
            let expected = format!("https://example.test/{index}");
            assert_eq!(recent.latest(), Some(expected.as_str()));
            assert!(recent.consume_latest(&expected));
        }
        assert_eq!(recent.latest(), None);
        for _ in 0..2 {
            remember_location(&mut recent, "https://example.test/same", false);
        }
        assert!(recent.consume_latest("https://example.test/same"));
        assert!(recent.consume_latest("https://example.test/same"));
        assert_eq!(recent.latest(), None);
    }
}
