use crate::{BrowserWindow, PresentationGeneration, ProfileId, ReloadControl, TabId};
use std::collections::BTreeSet;

pub(crate) const HEADER_HEIGHT: u32 = 88;
const MIN_WIDTH: u32 = 360;
const MAX_WIDTH: u32 = 16_384;
const CELL_WIDTH: usize = 10;
const MAX_ADDRESS_BYTES: usize =
    if crate::MAX_SESSION_LOCATION_BYTES < crate::MAX_HISTORY_LOCATION_BYTES {
        crate::MAX_SESSION_LOCATION_BYTES
    } else {
        crate::MAX_HISTORY_LOCATION_BYTES
    };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChromeRect {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl ChromeRect {
    pub(crate) const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn contains(self, x: u32, y: u32) -> bool {
        x >= self.x && y >= self.y && x - self.x < self.width && y - self.y < self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChromeLayout {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) scale: u32,
}

impl ChromeLayout {
    pub(crate) fn new(width: u32, height: u32, scale_factor: f64) -> Option<Self> {
        let scale = scale_factor.round().clamp(1.0, 3.0) as u32;
        (scale != 0
            && width / scale >= MIN_WIDTH
            && width <= MAX_WIDTH
            && height > HEADER_HEIGHT * scale)
            .then_some(Self {
                width,
                height,
                scale,
            })
    }

    pub(crate) const fn header_height(self) -> u32 {
        HEADER_HEIGHT * self.scale
    }

    pub(crate) const fn content_height(self) -> u32 {
        self.height - self.header_height()
    }

    pub(crate) const fn logical_width(self) -> u32 {
        self.width / self.scale
    }

    pub(crate) fn contains_content(self, x: f64, y: f64) -> bool {
        x.is_finite()
            && y.is_finite()
            && x >= 0.0
            && x < f64::from(self.width)
            && y >= f64::from(self.header_height())
            && y < f64::from(self.height)
    }

    fn point(self, x: f64, y: f64) -> Option<(u32, u32)> {
        if !x.is_finite()
            || !y.is_finite()
            || x < 0.0
            || y < 0.0
            || x >= f64::from(self.width)
            || y >= f64::from(self.header_height())
        {
            return None;
        }
        Some((x as u32 / self.scale, y as u32 / self.scale))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChromeAction {
    SelectTab(TabId),
    PreviousTab,
    NextTab,
    NewTab,
    CloseTab,
    Back,
    Forward,
    Reload,
    Stop,
    FocusAddress,
    SubmitAddress,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChromeButton {
    pub(crate) rect: ChromeRect,
    pub(crate) action: ChromeAction,
    pub(crate) label: String,
    pub(crate) enabled: bool,
    pub(crate) selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AddressCursor {
    pub(crate) tab: TabId,
    caret: usize,
    selected: bool,
    pub(crate) invalid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AddressKey {
    SelectAll,
    Left,
    Right,
    Home,
    End,
    Backspace,
    Delete,
}

impl AddressCursor {
    pub(crate) const fn new(tab: TabId, text_len: usize) -> Self {
        Self {
            tab,
            caret: text_len,
            selected: true,
            invalid: false,
        }
    }

    fn clamp(&mut self, text: &str) {
        self.caret = self.caret.min(text.len());
        while !text.is_char_boundary(self.caret) {
            self.caret -= 1;
        }
    }

    pub(crate) fn insert(&mut self, text: &mut String, input: &str) -> bool {
        if input.is_empty() || !input.bytes().all(|byte| (b' '..=b'~').contains(&byte)) {
            return false;
        }
        self.clamp(text);
        let retained = if self.selected { 0 } else { text.len() };
        if input.len() > MAX_ADDRESS_BYTES.saturating_sub(retained) {
            return false;
        }
        if self.selected {
            text.clear();
            self.caret = 0;
            self.selected = false;
        }
        text.insert_str(self.caret, input);
        self.caret += input.len();
        self.invalid = false;
        true
    }

    pub(crate) fn key(&mut self, text: &mut String, key: AddressKey) {
        self.clamp(text);
        let previous = text[..self.caret]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index);
        let next = self.caret + text[self.caret..].chars().next().map_or(0, char::len_utf8);
        match key {
            AddressKey::SelectAll => {
                self.selected = true;
                self.caret = text.len();
                return;
            }
            AddressKey::Left => self.caret = if self.selected { 0 } else { previous },
            AddressKey::Right => {
                self.caret = if self.selected { text.len() } else { next };
            }
            AddressKey::Home => self.caret = 0,
            AddressKey::End => self.caret = text.len(),
            AddressKey::Backspace | AddressKey::Delete => {
                if self.selected {
                    text.clear();
                    self.caret = 0;
                } else if key == AddressKey::Backspace {
                    text.drain(previous..self.caret);
                    self.caret = previous;
                } else {
                    text.drain(self.caret..next);
                }
                self.invalid = false;
            }
        }
        self.selected = false;
    }
}

pub(crate) fn display_ascii(text: &str) -> String {
    let mut result = String::new();
    for character in text.chars() {
        if character.is_ascii_graphic() || character == ' ' {
            result.push(character);
        } else {
            result.extend(character.escape_default());
        }
    }
    result
}

pub(crate) fn clipped(text: &str, cells: usize) -> String {
    let text = display_ascii(text);
    if text.len() <= cells {
        text
    } else if cells <= 3 {
        ".".repeat(cells)
    } else {
        format!("{}...", &text[..cells - 3])
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChromeFrame {
    pub(crate) layout: ChromeLayout,
    pub(crate) profile: ProfileId,
    pub(crate) generation: PresentationGeneration,
    pub(crate) tab: TabId,
    pub(crate) buttons: Vec<ChromeButton>,
    pub(crate) address_rect: ChromeRect,
    pub(crate) address: String,
    pub(crate) editing: bool,
    pub(crate) selected: bool,
    pub(crate) caret: Option<usize>,
    pub(crate) invalid: bool,
    pub(crate) loading: bool,
    pub(crate) failed: bool,
}

impl ChromeFrame {
    pub(crate) fn new(
        window: &BrowserWindow,
        layout: ChromeLayout,
        profile: ProfileId,
        generation: PresentationGeneration,
        cursor: Option<AddressCursor>,
        materialized_tabs: &BTreeSet<TabId>,
    ) -> Option<Self> {
        let snapshot = window.chrome_snapshot()?;
        let tab = snapshot.active_tab();
        let strip = window.tab_strip_snapshot();
        let width = layout.logical_width();
        let mut buttons = Vec::new();
        let mut add = |rect, action, label: &str, enabled, selected| {
            buttons.push(ChromeButton {
                rect,
                action,
                label: label.to_owned(),
                enabled,
                selected,
            });
        };

        let tabs = strip.items();
        let active = tabs.iter().position(|item| item.tab() == tab)?;
        let tab_space = width - 196;
        let capacity = (tab_space / 128).max(1) as usize;
        let count = capacity.min(tabs.len());
        let start = active
            .saturating_sub(count.saturating_sub(1))
            .min(tabs.len() - count);
        let slot_width = tab_space / count as u32;
        for (index, item) in tabs[start..start + count].iter().enumerate() {
            let location = item.display_location().unwrap_or("New tab");
            let label = location
                .strip_prefix("https://")
                .or_else(|| location.strip_prefix("http://"))
                .unwrap_or(location);
            let label = clipped(label, slot_width.saturating_sub(12) as usize / CELL_WIDTH);
            add(
                ChromeRect::new(66 + index as u32 * slot_width, 4, slot_width - 3, 26),
                ChromeAction::SelectTab(item.tab()),
                &label,
                materialized_tabs.contains(&item.tab()),
                item.committed_active(),
            );
        }
        let cycle_enabled = tabs.len() > 1
            && tabs
                .iter()
                .all(|item| materialized_tabs.contains(&item.tab()));
        for (offset, action, label, enabled) in [
            (124, ChromeAction::PreviousTab, "<", cycle_enabled),
            (94, ChromeAction::NextTab, ">", cycle_enabled),
            (
                64,
                ChromeAction::NewTab,
                "+",
                tabs.len() < crate::MAX_SESSION_TABS_PER_WINDOW,
            ),
            (34, ChromeAction::CloseTab, "x", true),
        ] {
            add(
                ChromeRect::new(width - offset, 4, 28, 26),
                action,
                label,
                enabled,
                false,
            );
        }

        let controls = snapshot.navigation_controls();
        add(
            ChromeRect::new(4, 34, 54, 28),
            ChromeAction::Back,
            "Back",
            controls.can_go_back(),
            false,
        );
        add(
            ChromeRect::new(62, 34, 44, 28),
            ChromeAction::Forward,
            "Fwd",
            controls.can_go_forward(),
            false,
        );
        let (action, label) = if snapshot.is_loading() {
            (ChromeAction::Stop, "Stop")
        } else {
            (ChromeAction::Reload, "Reload")
        };
        add(
            ChromeRect::new(110, 34, 74, 28),
            action,
            label,
            controls.reload() != ReloadControl::Unavailable,
            false,
        );

        let address_rect = ChromeRect::new(188, 34, width - 192, 28);
        let cursor = cursor.filter(|cursor| cursor.tab == tab && snapshot.address_bar_editing());
        let address = display_ascii(snapshot.address_text());
        let cells = address_rect.width.saturating_sub(12) as usize / CELL_WIDTH;
        let (address, caret) = if let Some(cursor) = cursor {
            let mut cursor = cursor;
            cursor.clamp(snapshot.address_text());
            let position = display_ascii(&snapshot.address_text()[..cursor.caret]).len();
            let start = position.saturating_sub(cells.saturating_sub(1));
            let end = (start + cells).min(address.len());
            (address[start..end].to_owned(), Some(position - start))
        } else {
            (clipped(&address, cells), None)
        };
        Some(Self {
            layout,
            profile,
            generation,
            tab,
            buttons,
            address_rect,
            address,
            editing: cursor.is_some(),
            selected: cursor.is_some_and(|cursor| cursor.selected),
            caret,
            invalid: cursor.is_some_and(|cursor| cursor.invalid),
            loading: snapshot.is_loading(),
            failed: window
                .active_tab()
                .is_some_and(|tab| tab.navigation().last_failure().is_some()),
        })
    }

    pub(crate) fn hit(&self, x: f64, y: f64) -> Option<ChromeAction> {
        let (x, y) = self.layout.point(x, y)?;
        if self.address_rect.contains(x, y) {
            return Some(ChromeAction::FocusAddress);
        }
        self.buttons
            .iter()
            .find(|button| button.enabled && button.rect.contains(x, y))
            .map(|button| button.action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BrowserApp;

    #[test]
    fn layout_keeps_web_pixels_outside_chrome_at_supported_scales() {
        for scale in [1.0, 1.5, 2.0, 3.0] {
            let layout = ChromeLayout::new(1200, 800, scale).unwrap();
            assert_eq!(layout.header_height() + layout.content_height(), 800);
            assert!(
                layout
                    .point(20.0, f64::from(layout.header_height() - 1))
                    .is_some()
            );
            assert!(
                layout
                    .point(20.0, f64::from(layout.header_height()))
                    .is_none()
            );
            assert!(layout.contains_content(20.0, f64::from(layout.header_height())));
            assert!(!layout.contains_content(20.0, f64::from(layout.header_height() - 1)));
            assert!(!layout.contains_content(20.0, f64::from(layout.height)));
            assert!(!layout.contains_content(f64::NAN, 200.0));
            assert!(layout.point(-1.0, 0.0).is_none());
            assert!(layout.point(f64::NAN, 0.0).is_none());
        }
        assert!(ChromeLayout::new(100, 800, 1.0).is_none());
        assert!(ChromeLayout::new(1200, 88, 1.0).is_none());
    }

    #[test]
    fn address_edit_is_bounded_and_never_splits_utf8() {
        let app = BrowserApp::bootstrap().unwrap();
        let tab = app.windows().next().unwrap().active_tab_id().unwrap();
        let mut text = "https://example.test/é".to_owned();
        let mut cursor = AddressCursor::new(tab, text.len());
        cursor.key(&mut text, AddressKey::End);
        cursor.key(&mut text, AddressKey::Backspace);
        assert_eq!(text, "https://example.test/");
        assert!(cursor.insert(&mut text, "hello"));
        assert!(!cursor.insert(&mut text, "\n"));
        assert!(!cursor.insert(&mut text, &"a".repeat(MAX_ADDRESS_BYTES)));
        cursor.key(&mut text, AddressKey::SelectAll);
        assert!(cursor.insert(&mut text, "https://other.test/"));
        assert_eq!(text, "https://other.test/");
        cursor.key(&mut text, AddressKey::Home);
        cursor.key(&mut text, AddressKey::Right);
        cursor.key(&mut text, AddressKey::Left);
        cursor.key(&mut text, AddressKey::Delete);
        assert_eq!(text, "ttps://other.test/");
        assert_eq!(cursor.tab, tab);
    }

    #[test]
    fn display_escapes_control_and_unicode_without_hiding_suffix() {
        assert_eq!(display_ascii("a\u{202e}b\n"), "a\\u{202e}b\\n");
        assert_eq!(clipped("https://example.test/", 11), "https://...");
    }
}
