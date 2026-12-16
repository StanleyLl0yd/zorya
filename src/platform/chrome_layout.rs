use crate::{
    BookmarkId, BookmarksSnapshot, BrowserWindow, BrowserWindowId, BrowsingHistorySnapshot,
    BrowsingHistoryVisitId, ColorSchemePreference, PresentationGeneration, ProfileCatalogEntry,
    ProfileId, ProfileStorageId, ReloadControl, TabCycleDirection, TabId,
};

pub(crate) const HEADER_HEIGHT: u32 = 152;
const LIBRARY_ROWS: usize = 3;
const LIBRARY_ROW_HEIGHT: u32 = 28;
const LIBRARY_HEIGHT: u32 = LIBRARY_ROWS as u32 * LIBRARY_ROW_HEIGHT;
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
    library_open: bool,
    pub(crate) profile_management: bool,
    pub(crate) library_filter: bool,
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
                library_open: false,
                profile_management: false,
                library_filter: false,
            })
    }

    pub(crate) fn with_library(mut self, open: bool, profiles: bool) -> Self {
        self.library_open = open && self.height > (HEADER_HEIGHT + LIBRARY_HEIGHT) * self.scale;
        let extra_row = self.library_open
            && self.height > (HEADER_HEIGHT + LIBRARY_HEIGHT + LIBRARY_ROW_HEIGHT) * self.scale;
        self.profile_management = extra_row && profiles;
        self.library_filter = extra_row && !profiles;
        self
    }

    pub(crate) const fn header_height(self) -> u32 {
        let library = if self.library_open { LIBRARY_HEIGHT } else { 0 };
        let management = if self.profile_management || self.library_filter {
            LIBRARY_ROW_HEIGHT
        } else {
            0
        };
        (HEADER_HEIGHT + library + management) * self.scale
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
pub(crate) enum LibraryKind {
    History,
    Bookmarks,
    Profiles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LibrarySelection {
    pub(crate) kind: LibraryKind,
    pub(crate) page: usize,
    pub(crate) filter_revision: u64,
}

impl LibrarySelection {
    pub(crate) const fn new(kind: LibraryKind) -> Self {
        Self {
            kind,
            page: 0,
            filter_revision: 0,
        }
    }
}

#[derive(Default)]
pub(crate) struct LibraryFilter {
    text: String,
    pub(crate) focused: bool,
    selected: bool,
    revision: u64,
}

impl LibraryFilter {
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn reset(&mut self) {
        self.text.clear();
        self.blur();
    }

    pub(crate) fn focus(&mut self) {
        self.focused = true;
        self.select_all();
    }

    pub(crate) fn blur(&mut self) {
        self.focused = false;
        self.selected = false;
    }

    pub(crate) fn select_all(&mut self) {
        self.selected = !self.text.is_empty();
    }

    pub(crate) fn backspace(&mut self) -> bool {
        if self.selected {
            self.selected = false;
            let changed = !self.text.is_empty();
            self.text.clear();
            changed
        } else {
            self.text.pop().is_some()
        }
    }

    pub(crate) fn insert(&mut self, input: &str) -> bool {
        let retained = if self.selected { 0 } else { self.text.len() };
        if input.is_empty()
            || !input.bytes().all(|byte| (b' '..=b'~').contains(&byte))
            || input.len() > 128usize.saturating_sub(retained)
        {
            return false;
        }
        if self.selected {
            self.text.clear();
            self.selected = false;
        }
        self.text.push_str(input);
        true
    }

    pub(crate) fn apply(&mut self, selection: &mut LibrarySelection) -> Result<(), String> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or_else(|| "library filter revision exhausted".to_string())?;
        selection.page = 0;
        selection.filter_revision = self.revision;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LibraryEntryId {
    Visit(BrowsingHistoryVisitId),
    Bookmark(BookmarkId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChromeAction {
    SelectTab(TabId),
    PreviousTab,
    NextTab,
    MoveTab(TabCycleDirection),
    NewTab,
    CloseTab,
    ReopenClosedTab,
    ConfirmWindowClose(u64),
    CancelWindowClose(u64),
    ToggleCloseConfirmation(bool),
    Back,
    Forward,
    Reload,
    Stop,
    Home,
    FocusAddress,
    SubmitAddress,
    ToggleLibrary(LibraryKind),
    FocusLibraryFilter(LibrarySelection),
    ClearLibraryFilter(LibrarySelection),
    RequestHistoryClear {
        selection: LibrarySelection,
        revision: u64,
    },
    ConfirmHistoryClear(u64),
    CancelHistoryClear(u64),
    LibraryPage {
        selection: LibrarySelection,
        forward: bool,
    },
    OpenLibraryItem {
        selection: LibrarySelection,
        id: LibraryEntryId,
        revision: u64,
    },
    RemoveLibraryItem {
        selection: LibrarySelection,
        id: LibraryEntryId,
        revision: u64,
    },
    ToggleBookmark(bool),
    SelectProfile {
        selection: LibrarySelection,
        storage_id: ProfileStorageId,
        revision: u64,
    },
    CycleColorScheme(ColorSchemePreference),
    EditLibraryName(LibraryNameTarget),
    SubmitLibraryName(LibraryNameTarget),
    CancelLibraryName(LibraryNameTarget),
}

impl ChromeAction {
    fn removal(self) -> Option<Self> {
        match self {
            Self::OpenLibraryItem {
                selection,
                id,
                revision,
            } => Some(Self::RemoveLibraryItem {
                selection,
                id,
                revision,
            }),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LibraryNameTarget {
    Create {
        revision: u64,
    },
    Rename {
        selection: LibrarySelection,
        storage_id: ProfileStorageId,
        revision: u64,
        generation: u64,
    },
    Bookmark {
        selection: LibrarySelection,
        id: BookmarkId,
        revision: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LibraryNameEditor {
    pub(crate) target: LibraryNameTarget,
    text: String,
    selected: bool,
}

impl LibraryNameEditor {
    pub(crate) fn new(target: LibraryNameTarget) -> Self {
        Self {
            target,
            text: String::new(),
            selected: false,
        }
    }

    pub(crate) fn for_bookmark(target: LibraryNameTarget, title: String) -> Self {
        Self {
            target,
            text: title,
            selected: true,
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    fn max_bytes(&self) -> usize {
        match self.target {
            LibraryNameTarget::Bookmark { .. } => crate::MAX_BOOKMARK_TITLE_BYTES,
            _ => crate::MAX_PROFILE_DISPLAY_NAME_BYTES,
        }
    }

    pub(crate) fn accepts(&self, action: ChromeAction) -> bool {
        matches!(
            action,
            ChromeAction::SubmitLibraryName(target) | ChromeAction::CancelLibraryName(target)
                if target == self.target
        )
    }

    pub(crate) fn select_all(&mut self) {
        self.selected = true;
    }

    pub(crate) fn backspace(&mut self) {
        if self.selected {
            self.text.clear();
            self.selected = false;
        } else {
            let _ = self.text.pop();
        }
    }

    pub(crate) fn insert(&mut self, input: &str) -> bool {
        let retained = if self.selected { 0 } else { self.text.len() };
        if input.is_empty()
            || !input.bytes().all(|byte| (b' '..=b'~').contains(&byte))
            || input.len() > self.max_bytes().saturating_sub(retained)
        {
            return false;
        }
        if self.selected {
            self.text.clear();
            self.selected = false;
        }
        self.text.push_str(input);
        true
    }

    pub(crate) fn is_valid(&self) -> bool {
        match self.target {
            LibraryNameTarget::Bookmark { .. } => {
                self.text.len() <= self.max_bytes()
                    && self.text.bytes().all(|byte| (b' '..=b'~').contains(&byte))
            }
            _ => crate::ProfileDisplayName::new(self.text.clone()).is_ok(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChromeButton {
    pub(crate) rect: ChromeRect,
    pub(crate) action: ChromeAction,
    pub(crate) label: String,
    pub(crate) enabled: bool,
    pub(crate) selected: bool,
}

pub(crate) struct WindowClosePrompt {
    pub(crate) id: u64,
    window: BrowserWindowId,
    tabs: Vec<TabId>,
}

impl WindowClosePrompt {
    pub(crate) fn new(id: u64, window: &BrowserWindow, enabled: bool) -> Option<Self> {
        (enabled && window.tabs().len() > 1).then(|| Self {
            id,
            window: window.id(),
            tabs: window.tabs().iter().map(|tab| tab.id()).collect(),
        })
    }

    pub(crate) fn matches(&self, window: &BrowserWindow) -> bool {
        self.window == window.id()
            && self
                .tabs
                .iter()
                .copied()
                .eq(window.tabs().iter().map(|tab| tab.id()))
    }

    fn buttons(&self, width: u32) -> [ChromeButton; 3] {
        let half = width / 2;
        [
            ChromeButton {
                rect: ChromeRect::new(4, 90, width - 8, 26),
                action: ChromeAction::CancelWindowClose(self.id),
                label: format!("Close window with {} tabs?", self.tabs.len()),
                enabled: false,
                selected: false,
            },
            ChromeButton {
                rect: ChromeRect::new(4, 122, half - 6, 26),
                action: ChromeAction::CancelWindowClose(self.id),
                label: "Cancel (Esc)".to_owned(),
                enabled: true,
                selected: false,
            },
            ChromeButton {
                rect: ChromeRect::new(half + 2, 122, width - half - 6, 26),
                action: ChromeAction::ConfirmWindowClose(self.id),
                label: "Close (Enter)".to_owned(),
                enabled: true,
                selected: false,
            },
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AddressCursor {
    pub(crate) tab: TabId,
    caret: usize,
    anchor: usize,
    pub(crate) invalid: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AddressKey {
    SelectAll,
    Left,
    Right,
    Home,
    End,
    SelectLeft,
    SelectRight,
    SelectHome,
    SelectEnd,
    Backspace,
    Delete,
}

impl AddressCursor {
    pub(crate) const fn new(tab: TabId, text_len: usize) -> Self {
        Self {
            tab,
            caret: text_len,
            anchor: 0,
            invalid: false,
        }
    }

    fn clamp(&mut self, text: &str) {
        for position in [&mut self.caret, &mut self.anchor] {
            *position = (*position).min(text.len());
            while !text.is_char_boundary(*position) {
                *position -= 1;
            }
        }
    }

    fn range(self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub(crate) fn insert(&mut self, text: &mut String, input: &str) -> bool {
        if input.is_empty() || !input.bytes().all(|byte| (b' '..=b'~').contains(&byte)) {
            return false;
        }
        self.clamp(text);
        let (start, end) = self.range();
        let retained = text.len() - (end - start);
        if input.len() > MAX_ADDRESS_BYTES.saturating_sub(retained) {
            return false;
        }
        text.replace_range(start..end, input);
        self.caret = start + input.len();
        self.anchor = self.caret;
        self.invalid = false;
        true
    }

    pub(crate) fn key(&mut self, text: &mut String, key: AddressKey) {
        self.clamp(text);
        let (start, end) = self.range();
        let previous = text[..self.caret]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index);
        let next = self.caret + text[self.caret..].chars().next().map_or(0, char::len_utf8);
        match key {
            AddressKey::SelectAll => {
                self.anchor = 0;
                self.caret = text.len();
                return;
            }
            AddressKey::SelectLeft
            | AddressKey::SelectRight
            | AddressKey::SelectHome
            | AddressKey::SelectEnd => {
                self.caret = match key {
                    AddressKey::SelectLeft => previous,
                    AddressKey::SelectRight => next,
                    AddressKey::SelectHome => 0,
                    AddressKey::SelectEnd => text.len(),
                    _ => unreachable!(),
                };
                return;
            }
            AddressKey::Left => self.caret = if start != end { start } else { previous },
            AddressKey::Right => self.caret = if start != end { end } else { next },
            AddressKey::Home => self.caret = 0,
            AddressKey::End => self.caret = text.len(),
            AddressKey::Backspace | AddressKey::Delete => {
                if start != end {
                    text.drain(start..end);
                    self.caret = start;
                } else if key == AddressKey::Backspace {
                    text.drain(previous..self.caret);
                    self.caret = previous;
                } else {
                    text.drain(self.caret..next);
                }
                self.invalid = false;
            }
        }
        self.anchor = self.caret;
    }

    fn viewport_start(position: usize, cells: usize) -> usize {
        position.saturating_sub(cells.saturating_sub(1))
    }

    fn place_at_cell(&mut self, text: &str, cells: usize, cell: usize, extend: bool) {
        self.clamp(text);
        let position = display_ascii(&text[..self.caret]).len();
        let target = Self::viewport_start(position, cells) + cell.min(cells);
        let mut offset = 0;
        self.caret = text.len();
        for (index, character) in text.char_indices() {
            let width = if character.is_ascii_graphic() || character == ' ' {
                1
            } else {
                character.escape_default().count()
            };
            let next = offset + width;
            if target < next {
                self.caret = if target - offset < next - target {
                    index
                } else {
                    index + character.len_utf8()
                };
                break;
            }
            offset = next;
        }
        if !extend {
            self.anchor = self.caret;
        }
    }

    fn visible(mut self, text: &str, cells: usize) -> (String, usize, Option<(usize, usize)>) {
        self.clamp(text);
        let address = display_ascii(text);
        let position = display_ascii(&text[..self.caret]).len();
        let anchor = display_ascii(&text[..self.anchor]).len();
        let start = Self::viewport_start(position, cells);
        let end = (start + cells).min(address.len());
        let left = position.min(anchor).max(start);
        let right = position.max(anchor).min(end);
        let selection = (left < right).then(|| (left - start, right - start));
        (address[start..end].to_owned(), position - start, selection)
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

struct LibraryEntry {
    action: ChromeAction,
    rename: Option<LibraryNameTarget>,
    text: String,
    bookmark_title: Option<String>,
    enabled: bool,
    selected: bool,
}

pub(crate) struct ProfileChrome<'a> {
    pub(crate) active: ProfileStorageId,
    pub(crate) name: &'a str,
    pub(crate) preference: ColorSchemePreference,
    pub(crate) confirm_close_multiple: bool,
    pub(crate) entries: &'a [ProfileCatalogEntry],
    pub(crate) revision: u64,
    pub(crate) unavailable: bool,
    pub(crate) editor: Option<&'a LibraryNameEditor>,
}

pub(crate) struct LibraryChrome {
    selection: Option<LibrarySelection>,
    entries: Vec<LibraryEntry>,
    pub(crate) can_previous: bool,
    pub(crate) can_next: bool,
    pub(crate) bookmarked: Option<bool>,
    profile_name: String,
    preference: ColorSchemePreference,
    confirm_close_multiple: bool,
    profile_unavailable: bool,
    profile_revision: u64,
    editor: Option<LibraryNameEditor>,
    filter_label: String,
    filter_focused: bool,
    filter_nonempty: bool,
    history_clear_revision: Option<u64>,
    pub(crate) history_clear_confirmation: Option<u64>,
}

impl LibraryChrome {
    pub(crate) fn new(
        window: &BrowserWindow,
        selection: Option<LibrarySelection>,
        history: (&BrowsingHistorySnapshot, u64),
        bookmarks: (&BookmarksSnapshot, u64),
        profile: ProfileChrome<'_>,
        filter: &LibraryFilter,
    ) -> Self {
        let bookmarked = window
            .active_tab()
            .filter(|tab| !tab.navigation().is_loading())
            .and_then(|_| window.active_committed_location())
            .filter(|location| crate::validate_startup_location(location).is_ok())
            .map(|location| {
                bookmarks
                    .0
                    .bookmarks()
                    .iter()
                    .any(|bookmark| bookmark.location() == location)
            });
        let mut result = Self {
            selection,
            entries: Vec::new(),
            can_previous: false,
            can_next: false,
            bookmarked,
            profile_name: profile.name.to_owned(),
            preference: profile.preference,
            confirm_close_multiple: profile.confirm_close_multiple,
            profile_unavailable: profile.unavailable,
            profile_revision: profile.revision,
            editor: profile.editor.cloned(),
            filter_label: if filter.selected {
                format!("All: {}", filter.text())
            } else {
                format!("Filter: {}", filter.text())
            },
            filter_focused: filter.focused,
            filter_nonempty: !filter.text().is_empty(),
            history_clear_revision: (!history.0.is_empty()).then_some(history.1),
            history_clear_confirmation: None,
        };
        let Some(selection) = selection else {
            return result;
        };
        let offset = selection.page.saturating_mul(LIBRARY_ROWS);
        let mut add = |id, revision, location: &str, title: Option<&str>| {
            result.entries.push(LibraryEntry {
                action: ChromeAction::OpenLibraryItem {
                    selection,
                    id,
                    revision,
                },
                rename: match id {
                    LibraryEntryId::Bookmark(id) => Some(LibraryNameTarget::Bookmark {
                        selection,
                        id,
                        revision,
                    }),
                    _ => None,
                },
                text: location.to_owned(),
                bookmark_title: title.map(str::to_owned),
                enabled: crate::validate_startup_location(location).is_ok(),
                selected: false,
            });
        };
        let count = match selection.kind {
            LibraryKind::History => {
                let mut count = 0;
                for visit in history.0.visits().iter().rev() {
                    if !visit.location().contains(filter.text()) {
                        continue;
                    }
                    if count >= offset && count - offset < LIBRARY_ROWS {
                        add(
                            LibraryEntryId::Visit(visit.id()),
                            history.1,
                            visit.location(),
                            None,
                        );
                    }
                    count += 1;
                    if count > offset.saturating_add(LIBRARY_ROWS) {
                        break;
                    }
                }
                count
            }
            LibraryKind::Bookmarks => {
                let mut count = 0;
                for bookmark in bookmarks.0.bookmarks().iter().rev() {
                    if !bookmark.location().contains(filter.text())
                        && !bookmark.title().contains(filter.text())
                    {
                        continue;
                    }
                    if count >= offset && count - offset < LIBRARY_ROWS {
                        add(
                            LibraryEntryId::Bookmark(bookmark.id()),
                            bookmarks.1,
                            bookmark.location(),
                            Some(bookmark.title()),
                        );
                    }
                    count += 1;
                    if count > offset.saturating_add(LIBRARY_ROWS) {
                        break;
                    }
                }
                count
            }
            LibraryKind::Profiles => {
                let complete = profile
                    .entries
                    .iter()
                    .filter_map(|entry| Some((entry.storage_id()?, entry.metadata()?)))
                    .collect::<Vec<_>>();
                for (index, (id, metadata)) in complete
                    .iter()
                    .copied()
                    .enumerate()
                    .skip(offset)
                    .take(LIBRARY_ROWS)
                {
                    result.entries.push(LibraryEntry {
                        action: ChromeAction::SelectProfile {
                            selection,
                            storage_id: id,
                            revision: profile.revision,
                        },
                        rename: Some(LibraryNameTarget::Rename {
                            selection,
                            storage_id: id,
                            revision: profile.revision,
                            generation: metadata.generation(),
                        }),
                        text: format!("{}. {}", index + 1, metadata.display_name()),
                        bookmark_title: None,
                        enabled: id != profile.active,
                        selected: id == profile.active,
                    });
                }
                complete.len()
            }
        };
        result.can_previous = selection.page > 0;
        result.can_next = offset.saturating_add(LIBRARY_ROWS) < count;
        result
    }

    pub(crate) fn resolve(&self, action: ChromeAction) -> Option<String> {
        let entry = self
            .entries
            .iter()
            .find(|entry| entry.enabled && entry.action == action)?;
        if !matches!(action, ChromeAction::OpenLibraryItem { .. }) {
            return None;
        }
        crate::validate_startup_location(&entry.text).ok()
    }

    pub(crate) fn history_clear_request(&self) -> Option<ChromeAction> {
        let selection = self.selection?;
        if selection.kind != LibraryKind::History || self.filter_nonempty {
            return None;
        }
        Some(ChromeAction::RequestHistoryClear {
            selection,
            revision: self.history_clear_revision?,
        })
    }

    pub(crate) fn allows_removal(&self, action: ChromeAction) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.action.removal() == Some(action))
    }

    pub(crate) fn has_entries(&self) -> bool {
        !self.entries.is_empty()
    }

    pub(crate) fn allows_profile_selection(&self, action: ChromeAction) -> bool {
        matches!(action, ChromeAction::SelectProfile { .. })
            && self
                .entries
                .iter()
                .any(|entry| entry.enabled && entry.action == action)
    }

    pub(crate) fn allows_library_name(&self, target: LibraryNameTarget) -> bool {
        if matches!(target, LibraryNameTarget::Bookmark { .. }) {
            return self
                .entries
                .iter()
                .any(|entry| entry.rename == Some(target));
        }
        if self.profile_unavailable
            || !self
                .selection
                .is_some_and(|selection| selection.kind == LibraryKind::Profiles)
        {
            return false;
        }
        match target {
            LibraryNameTarget::Create { revision } => revision == self.profile_revision,
            LibraryNameTarget::Rename { .. } => self
                .entries
                .iter()
                .any(|entry| entry.rename == Some(target)),
            LibraryNameTarget::Bookmark { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChromeFrame {
    pub(crate) layout: ChromeLayout,
    pub(crate) profile: ProfileId,
    pub(crate) generation: PresentationGeneration,
    pub(crate) tab: TabId,
    pub(crate) buttons: Vec<ChromeButton>,
    pub(crate) close_window_prompt: Option<u64>,
    pub(crate) address_rect: ChromeRect,
    pub(crate) address: String,
    pub(crate) editing: bool,
    pub(crate) selection: Option<(usize, usize)>,
    pub(crate) caret: Option<usize>,
    pub(crate) invalid: bool,
    pub(crate) loading: bool,
    pub(crate) failure_status: Option<&'static str>,
}

pub(crate) fn home_available(window: &BrowserWindow) -> bool {
    window.active_tab().is_some_and(|tab| {
        tab.navigation().is_loading()
            || tab.navigation().last_failure().is_some()
            || window.active_committed_location()
                != Some(crate::engine::EngineInternalPage::Start.display_location())
    })
}

impl ChromeFrame {
    pub(crate) fn new(
        window: &BrowserWindow,
        layout: ChromeLayout,
        profile: ProfileId,
        generation: PresentationGeneration,
        cursor: Option<AddressCursor>,
        library: &LibraryChrome,
        reopen_available: bool,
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
            let url_label = location
                .strip_prefix("https://")
                .or_else(|| location.strip_prefix("http://"))
                .unwrap_or(location);
            // The current chrome font is ASCII-only; retain a readable URL fallback.
            let label = item
                .display_title()
                .filter(|title| title.is_ascii())
                .unwrap_or(url_label);
            let label = clipped(label, slot_width.saturating_sub(12) as usize / CELL_WIDTH);
            add(
                ChromeRect::new(66 + index as u32 * slot_width, 4, slot_width - 3, 26),
                ChromeAction::SelectTab(item.tab()),
                &label,
                true,
                item.committed_active(),
            );
        }
        let cycle_enabled = tabs.len() > 1;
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

        add(
            ChromeRect::new(width - 58, 34, 54, 28),
            ChromeAction::Home,
            "Home",
            home_available(window),
            false,
        );

        for (x, button_width, kind, label) in [
            (4, 82, LibraryKind::History, "History"),
            (90, 104, LibraryKind::Bookmarks, "Bookmarks"),
        ] {
            add(
                ChromeRect::new(x, 90, button_width, 26),
                ChromeAction::ToggleLibrary(kind),
                label,
                true,
                library
                    .selection
                    .is_some_and(|selection| selection.kind == kind),
            );
        }
        let bookmarked = library.bookmarked.unwrap_or(false);
        add(
            ChromeRect::new(198, 90, 80, 26),
            ChromeAction::ToggleBookmark(bookmarked),
            if bookmarked { "Remove" } else { "Save" },
            library.bookmarked.is_some(),
            bookmarked,
        );
        if width >= 520 {
            add(
                ChromeRect::new(282, 90, 76, 26),
                ChromeAction::MoveTab(TabCycleDirection::Previous),
                "< Move",
                active > 0,
                false,
            );
            add(
                ChromeRect::new(362, 90, 76, 26),
                ChromeAction::MoveTab(TabCycleDirection::Next),
                "Move >",
                active + 1 < tabs.len(),
                false,
            );
        }
        if !layout.library_open {
            let x = if width >= 520 { 442 } else { 282 };
            add(
                ChromeRect::new(x, 90, 74, 26),
                ChromeAction::ReopenClosedTab,
                "Reopen",
                reopen_available,
                false,
            );
        }
        let profile_label = if library.profile_unavailable {
            "Profile unavailable".to_owned()
        } else {
            format!("Profiles: {}", library.profile_name)
        };
        let profile_label = clipped(
            &profile_label,
            width.saturating_sub(178) as usize / CELL_WIDTH,
        );
        add(
            ChromeRect::new(4, 122, width - 166, 26),
            ChromeAction::ToggleLibrary(LibraryKind::Profiles),
            &profile_label,
            true,
            library
                .selection
                .is_some_and(|selection| selection.kind == LibraryKind::Profiles),
        );
        let theme = match library.preference {
            ColorSchemePreference::System => "Theme: System",
            ColorSchemePreference::Light => "Theme: Light",
            ColorSchemePreference::Dark => "Theme: Dark",
        };
        add(
            ChromeRect::new(width - 158, 122, 154, 26),
            ChromeAction::CycleColorScheme(library.preference),
            theme,
            true,
            false,
        );
        if let Some(selection) = library.selection.filter(|_| layout.library_open) {
            add(
                ChromeRect::new(width - 76, 90, 34, 26),
                ChromeAction::LibraryPage {
                    selection,
                    forward: false,
                },
                "<",
                library.can_previous,
                false,
            );
            add(
                ChromeRect::new(width - 38, 90, 34, 26),
                ChromeAction::LibraryPage {
                    selection,
                    forward: true,
                },
                ">",
                library.can_next,
                false,
            );
            if library.entries.is_empty() {
                add(
                    ChromeRect::new(4, HEADER_HEIGHT, width - 8, 26),
                    ChromeAction::ToggleLibrary(selection.kind),
                    if selection.kind == LibraryKind::Profiles && library.profile_unavailable {
                        "Profiles unavailable"
                    } else {
                        "No entries"
                    },
                    false,
                    false,
                );
            }
            for (index, entry) in library.entries.iter().enumerate() {
                let y = HEADER_HEIGHT + index as u32 * LIBRARY_ROW_HEIGHT;
                let rename = entry.rename.filter(|target| match target {
                    LibraryNameTarget::Bookmark { .. } => layout.library_filter,
                    _ => layout.profile_management,
                });
                let removal = entry.action.removal();
                let controls = u32::from(rename.is_some()) + u32::from(removal.is_some());
                let row_width = width - 8 - controls * 88;
                let cells = row_width.saturating_sub(12) as usize / CELL_WIDTH;
                let label = if let Some(title) = entry
                    .bookmark_title
                    .as_deref()
                    .filter(|title| !title.is_empty() && cells >= 12)
                {
                    let title = clipped(title, cells / 3);
                    let location = clipped(&entry.text, cells - title.len() - 3);
                    format!("{title} | {location}")
                } else {
                    clipped(&entry.text, cells)
                };
                add(
                    ChromeRect::new(4, y, row_width, 26),
                    entry.action,
                    &label,
                    entry.enabled && library.editor.is_none(),
                    entry.selected,
                );
                if let Some(action) = removal {
                    add(
                        ChromeRect::new(width - 88, y, 84, 26),
                        action,
                        "Remove",
                        library.editor.is_none(),
                        false,
                    );
                }
                if let Some(target) = rename {
                    add(
                        ChromeRect::new(row_width + 8, y, 84, 26),
                        ChromeAction::EditLibraryName(target),
                        "Rename",
                        library.editor.is_none() && library.allows_library_name(target),
                        library
                            .editor
                            .as_ref()
                            .is_some_and(|editor| editor.target == target),
                    );
                }
            }
            if layout.library_filter
                && selection.kind != LibraryKind::Profiles
                && library.editor.is_none()
            {
                let y = HEADER_HEIGHT + LIBRARY_HEIGHT;
                let history = selection.kind == LibraryKind::History;
                if let Some(id) = library.history_clear_confirmation.filter(|_| history) {
                    let half = width / 2;
                    add(
                        ChromeRect::new(4, y, half - 6, 26),
                        ChromeAction::ConfirmHistoryClear(id),
                        "Clear all visits",
                        true,
                        false,
                    );
                    add(
                        ChromeRect::new(half + 2, y, width - half - 6, 26),
                        ChromeAction::CancelHistoryClear(id),
                        "Cancel",
                        true,
                        false,
                    );
                } else {
                    let field_width = if history { width - 196 } else { width - 88 };
                    let cells = field_width.saturating_sub(12) as usize / CELL_WIDTH;
                    let label = if library.filter_focused && library.filter_label.len() > cells {
                        format!(
                            "...{}",
                            &library.filter_label
                                [library.filter_label.len() - cells.saturating_sub(3)..]
                        )
                    } else {
                        clipped(&library.filter_label, cells)
                    };
                    add(
                        ChromeRect::new(4, y, field_width, 26),
                        ChromeAction::FocusLibraryFilter(selection),
                        &label,
                        true,
                        library.filter_focused,
                    );
                    add(
                        ChromeRect::new(field_width + 8, y, 76, 26),
                        ChromeAction::ClearLibraryFilter(selection),
                        "Clear",
                        library.filter_nonempty,
                        false,
                    );
                    if history {
                        let request = library.history_clear_request();
                        add(
                            ChromeRect::new(width - 108, y, 104, 26),
                            request.unwrap_or(ChromeAction::ToggleLibrary(selection.kind)),
                            "Clear all",
                            request.is_some(),
                            false,
                        );
                    }
                }
            }
            if (layout.profile_management && selection.kind == LibraryKind::Profiles)
                || (layout.library_filter
                    && selection.kind == LibraryKind::Bookmarks
                    && library.editor.is_some())
            {
                let y = HEADER_HEIGHT + LIBRARY_HEIGHT;
                if let Some(editor) = &library.editor {
                    let field_width = width - 168;
                    let cells = field_width.saturating_sub(12) as usize / CELL_WIDTH;
                    let prefix = if editor.selected { "All: " } else { "Name: " };
                    let label = display_ascii(&format!("{prefix}{}", editor.text()));
                    let label = if label.len() > cells {
                        format!("...{}", &label[label.len() - cells.saturating_sub(3)..])
                    } else {
                        label
                    };
                    add(
                        ChromeRect::new(4, y, field_width, 26),
                        ChromeAction::SubmitLibraryName(editor.target),
                        &label,
                        false,
                        true,
                    );
                    add(
                        ChromeRect::new(width - 160, y, 76, 26),
                        ChromeAction::SubmitLibraryName(editor.target),
                        match editor.target {
                            LibraryNameTarget::Create { .. } => "Create",
                            LibraryNameTarget::Rename { .. }
                            | LibraryNameTarget::Bookmark { .. } => "Save",
                        },
                        editor.is_valid() && library.allows_library_name(editor.target),
                        false,
                    );
                    add(
                        ChromeRect::new(width - 80, y, 76, 26),
                        ChromeAction::CancelLibraryName(editor.target),
                        "Cancel",
                        true,
                        false,
                    );
                } else {
                    let target = LibraryNameTarget::Create {
                        revision: library.profile_revision,
                    };
                    add(
                        ChromeRect::new(4, y, width - 210, 26),
                        ChromeAction::EditLibraryName(target),
                        "New profile",
                        library.allows_library_name(target),
                        false,
                    );
                    add(
                        ChromeRect::new(width - 202, y, 198, 26),
                        ChromeAction::ToggleCloseConfirmation(library.confirm_close_multiple),
                        if library.confirm_close_multiple {
                            "Confirm close: On"
                        } else {
                            "Confirm close: Off"
                        },
                        true,
                        false,
                    );
                }
            }
        }

        if let Some(editor) = &library.editor {
            for button in &mut buttons {
                if !editor.accepts(button.action) {
                    button.enabled = false;
                }
            }
        }

        let address_rect = ChromeRect::new(188, 34, width - 250, 28);
        let cursor = cursor.filter(|cursor| cursor.tab == tab && snapshot.address_bar_editing());
        let address = display_ascii(snapshot.address_text());
        let cells = address_rect.width.saturating_sub(12) as usize / CELL_WIDTH;
        let (address, caret, selection) = if let Some(cursor) = cursor {
            let (address, caret, selection) = cursor.visible(snapshot.address_text(), cells);
            (address, Some(caret), selection)
        } else {
            (clipped(&address, cells), None, None)
        };
        Some(Self {
            layout,
            profile,
            generation,
            tab,
            buttons,
            close_window_prompt: None,
            address_rect,
            address,
            editing: cursor.is_some(),
            selection,
            caret,
            invalid: cursor.is_some_and(|cursor| cursor.invalid),
            loading: snapshot.is_loading(),
            failure_status: window
                .active_tab()
                .and_then(|tab| tab.navigation().last_failure())
                .map(crate::NavigationFailure::chrome_status),
        })
    }

    pub(crate) fn show_window_close_prompt(&mut self, prompt: &WindowClosePrompt) {
        self.close_window_prompt = Some(prompt.id);
        self.buttons.retain(|button| button.rect.y < 90);
        for button in &mut self.buttons {
            button.enabled = false;
        }
        self.buttons
            .extend(prompt.buttons(self.layout.logical_width()));
    }

    pub(crate) fn place_address_caret(
        &self,
        cursor: &mut AddressCursor,
        text: &str,
        x: f64,
        y: f64,
        extend: bool,
    ) -> bool {
        if !self.editing || cursor.tab != self.tab || self.close_window_prompt.is_some() {
            return false;
        }
        let Some((x, y)) = self.layout.point(x, y) else {
            return false;
        };
        if !self.address_rect.contains(x, y) {
            return false;
        }
        let cells = self.address_rect.width.saturating_sub(12) as usize / CELL_WIDTH;
        let (address, caret, selection) = cursor.visible(text, cells);
        if self.address != address
            || self.caret != Some(caret)
            || self.selection != selection
            || self.invalid != cursor.invalid
        {
            return false;
        }
        let offset = x.saturating_sub(self.address_rect.x + 6) as usize;
        let cell = (offset + CELL_WIDTH / 2) / CELL_WIDTH;
        cursor.place_at_cell(text, cells, cell, extend);
        true
    }

    pub(crate) fn hit(&self, x: f64, y: f64) -> Option<ChromeAction> {
        let (x, y) = self.layout.point(x, y)?;
        if self.close_window_prompt.is_none() && self.address_rect.contains(x, y) {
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

    fn test_profile() -> ProfileChrome<'static> {
        ProfileChrome {
            active: ProfileStorageId::from_raw(1).unwrap(),
            name: "Default",
            preference: ColorSchemePreference::System,
            confirm_close_multiple: true,
            entries: &[],
            revision: 1,
            unavailable: false,
            editor: None,
        }
    }

    #[test]
    fn window_close_prompt_requires_exact_tab_identities_and_window() {
        let mut app = BrowserApp::bootstrap().unwrap();
        let id = app.windows().next().unwrap().id();
        let window = app.window(id).unwrap();
        assert!(WindowClosePrompt::new(1, window, true).is_none());
        let second = app.create_tab(id).unwrap();
        let window = app.window(id).unwrap();
        assert!(WindowClosePrompt::new(1, window, false).is_none());
        let prompt = WindowClosePrompt::new(1, window, true).unwrap();
        assert!(prompt.matches(window));
        let buttons = prompt.buttons(MIN_WIDTH);
        assert_eq!(buttons[0].label, "Close window with 2 tabs?");
        assert!(!buttons[0].enabled);
        assert_eq!(buttons[1].action, ChromeAction::CancelWindowClose(1));
        assert_eq!(buttons[2].action, ChromeAction::ConfirmWindowClose(1));
        assert!(buttons[1].enabled && buttons[2].enabled);
        assert!(buttons.iter().all(|button| {
            button.rect.x + button.rect.width <= MIN_WIDTH
                && button.rect.y + button.rect.height <= HEADER_HEIGHT
        }));
        let other = app.create_window().unwrap();
        assert!(!prompt.matches(app.window(other).unwrap()));
        app.close_tab(id, second).unwrap();
        app.create_tab(id).unwrap();
        assert!(!prompt.matches(app.window(id).unwrap()));
    }

    #[test]
    fn home_is_available_for_remote_pending_or_failed_navigation() {
        let mut app = BrowserApp::bootstrap().unwrap();
        let window = app.windows().next().unwrap().id();
        let tab = app.window(window).unwrap().active_tab_id().unwrap();
        let start = crate::engine::EngineInternalPage::Start.display_location();
        let navigation = app
            .begin_navigation(window, tab, start)
            .unwrap()
            .intent()
            .id();
        app.commit_navigation(window, tab, navigation, start)
            .unwrap();
        assert!(!home_available(app.window(window).unwrap()));

        let remote = "https://example.test/";
        let navigation = app
            .begin_navigation(window, tab, remote)
            .unwrap()
            .intent()
            .id();
        assert!(home_available(app.window(window).unwrap()));
        app.fail_navigation(window, tab, navigation, "fixture failure")
            .unwrap();
        assert!(home_available(app.window(window).unwrap()));
        let navigation = app
            .begin_navigation(window, tab, remote)
            .unwrap()
            .intent()
            .id();
        app.commit_navigation(window, tab, navigation, remote)
            .unwrap();
        assert!(home_available(app.window(window).unwrap()));
    }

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
        assert!(ChromeLayout::new(1200, HEADER_HEIGHT, 1.0).is_none());
    }

    #[test]
    fn library_pages_keep_stable_ids_and_revisions_and_stay_inside_chrome() {
        let app = BrowserApp::bootstrap().unwrap();
        let window = app.windows().next().unwrap();
        let mut history = BrowsingHistorySnapshot::default();
        for index in 0..5 {
            history
                .record_visit(index, format!("https://example.test/{index}"))
                .unwrap();
        }
        let bookmarks = BookmarksSnapshot::default();
        let selection = LibrarySelection::new(LibraryKind::History);
        let library = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 7),
            (&bookmarks, 9),
            test_profile(),
            &LibraryFilter::default(),
        );
        assert_eq!(library.entries.len(), LIBRARY_ROWS);
        assert!(library.can_next);
        assert!(!library.can_previous);
        assert_eq!(
            library.entries[0].action,
            ChromeAction::OpenLibraryItem {
                selection,
                id: LibraryEntryId::Visit(history.visits()[4].id()),
                revision: 7,
            }
        );
        let first = library.entries[0].action;
        assert_eq!(
            library.resolve(first).as_deref(),
            Some("https://example.test/4")
        );
        let stale = ChromeAction::OpenLibraryItem {
            selection,
            id: LibraryEntryId::Visit(history.visits()[4].id()),
            revision: 6,
        };
        assert_eq!(library.resolve(stale), None);
        assert!(library.allows_removal(first.removal().unwrap()));
        assert!(!library.allows_removal(stale.removal().unwrap()));
        assert!(!library.allows_removal(first));
        let selection = LibrarySelection {
            page: 1,
            ..selection
        };
        let library = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 7),
            (&bookmarks, 9),
            test_profile(),
            &LibraryFilter::default(),
        );
        assert_eq!(library.resolve(first), None);
        assert!(!library.allows_removal(first.removal().unwrap()));
        assert_eq!(library.entries.len(), 2);
        assert!(library.can_previous);
        assert!(!library.can_next);

        history.record_visit(5, "about:blank").unwrap();
        let selection = LibrarySelection {
            page: 0,
            ..selection
        };
        let library = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 8),
            (&bookmarks, 9),
            test_profile(),
            &LibraryFilter::default(),
        );
        assert!(!library.entries[0].enabled);
        assert_eq!(library.resolve(library.entries[0].action), None);
        assert!(library.allows_removal(library.entries[0].action.removal().unwrap()));
        assert!(!library.allows_removal(first.removal().unwrap()));
        assert_eq!(library.resolve(first), None);

        let layout = ChromeLayout::new(1100, 760, 1.0)
            .unwrap()
            .with_library(true, false);
        assert_eq!(
            layout.header_height(),
            HEADER_HEIGHT + LIBRARY_HEIGHT + LIBRARY_ROW_HEIGHT
        );
        assert!(!layout.contains_content(10.0, f64::from(HEADER_HEIGHT)));
        assert!(layout.contains_content(10.0, f64::from(layout.header_height())));
        let short = ChromeLayout::new(1100, HEADER_HEIGHT + 1, 1.0)
            .unwrap()
            .with_library(true, false);
        assert!(!short.library_open);
    }

    #[test]
    fn named_bookmark_filter_keeps_url_and_exact_edit_identity_separate() {
        let app = BrowserApp::bootstrap().unwrap();
        let window = app.windows().next().unwrap();
        let history = BrowsingHistorySnapshot::default();
        let mut bookmarks = BookmarksSnapshot::default();
        let id = bookmarks
            .add_bookmark("Work portal", "https://example.test/work")
            .unwrap();
        let selection = LibrarySelection::new(LibraryKind::Bookmarks);
        let mut filter = LibraryFilter::default();
        filter.focus();
        assert!(filter.insert("Work portal"));
        let library = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 1),
            (&bookmarks, 7),
            test_profile(),
            &filter,
        );
        let target = LibraryNameTarget::Bookmark {
            selection,
            id,
            revision: 7,
        };
        assert!(library.allows_library_name(target));
        assert_eq!(library.entries.len(), 1);
        assert_eq!(
            library.resolve(library.entries[0].action).as_deref(),
            Some("https://example.test/work")
        );
        assert!(!library.allows_library_name(LibraryNameTarget::Bookmark {
            selection,
            id,
            revision: 6,
        }));
        let mut editor = LibraryNameEditor::for_bookmark(target, "Work portal".into());
        assert!(editor.is_valid());
        assert!(!editor.insert("\n"));
        assert_eq!(editor.text(), "Work portal");
        assert!(editor.insert("Updated"));
        assert_eq!(editor.text(), "Updated");
        editor.select_all();
        editor.backspace();
        assert!(editor.is_valid());
        assert!(editor.text().is_empty());
        assert!(editor.insert(&"a".repeat(crate::MAX_BOOKMARK_TITLE_BYTES)));
        assert!(!editor.insert("a"));
    }

    #[test]
    fn history_clear_request_is_limited_to_nonempty_unfiltered_history() {
        let app = BrowserApp::bootstrap().unwrap();
        let window = app.windows().next().unwrap();
        let mut history = BrowsingHistorySnapshot::default();
        let bookmarks = BookmarksSnapshot::default();
        let selection = LibrarySelection::new(LibraryKind::History);
        let make = |history: &BrowsingHistorySnapshot, selection, filter: &LibraryFilter| {
            LibraryChrome::new(
                window,
                Some(selection),
                (history, 7),
                (&bookmarks, 9),
                test_profile(),
                filter,
            )
        };
        let mut filter = LibraryFilter::default();
        assert_eq!(
            make(&history, selection, &filter).history_clear_request(),
            None
        );
        history.record_visit(1, "https://example.test/").unwrap();
        assert_eq!(
            make(&history, selection, &filter).history_clear_request(),
            Some(ChromeAction::RequestHistoryClear {
                selection,
                revision: 7,
            })
        );
        assert_eq!(
            make(
                &history,
                LibrarySelection::new(LibraryKind::Bookmarks),
                &filter
            )
            .history_clear_request(),
            None
        );
        filter.focus();
        assert!(filter.insert("example"));
        assert_eq!(
            make(&history, selection, &filter).history_clear_request(),
            None
        );
    }

    #[test]
    fn profile_rows_are_bound_to_the_exact_catalog_revision_and_page() {
        let app = BrowserApp::bootstrap().unwrap();
        let window = app.windows().next().unwrap();
        let history = BrowsingHistorySnapshot::default();
        let bookmarks = BookmarksSnapshot::default();
        let root = std::env::temp_dir().join(format!(
            "zorya-chrome-profile-picker-{}",
            std::process::id()
        ));
        assert!(!root.exists());
        let entries = (0..5)
            .map(|index| {
                crate::ProfileCatalogCreateIntent::new(&root, format!("Profile {index}"))
                    .unwrap()
                    .execute()
                    .unwrap()
            })
            .collect::<Vec<_>>();
        let active = entries[0].storage_id().unwrap();
        let make_profile = |revision| ProfileChrome {
            active,
            name: "Profile 0",
            preference: ColorSchemePreference::System,
            confirm_close_multiple: true,
            entries: &entries,
            revision,
            unavailable: false,
            editor: None,
        };
        let selection = LibrarySelection::new(LibraryKind::Profiles);
        let library = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 0),
            (&bookmarks, 0),
            make_profile(1),
            &LibraryFilter::default(),
        );
        assert_eq!(library.entries.len(), 3);
        assert!(library.entries[0].selected);
        assert!(!library.allows_profile_selection(library.entries[0].action));
        assert!(library.allows_library_name(library.entries[0].rename.unwrap()));
        let rename = library.entries[1].rename.unwrap();
        assert!(library.allows_library_name(rename));
        let LibraryNameTarget::Rename {
            selection,
            storage_id,
            revision,
            generation,
        } = rename
        else {
            panic!("expected rename target");
        };
        assert!(!library.allows_library_name(LibraryNameTarget::Rename {
            selection,
            storage_id,
            revision,
            generation: generation + 1,
        }));
        assert!(library.allows_library_name(LibraryNameTarget::Create { revision: 1 }));
        let action = library.entries[1].action;
        assert!(library.allows_profile_selection(action));
        assert_eq!(library.resolve(action), None);
        let refreshed = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 0),
            (&bookmarks, 0),
            make_profile(2),
            &LibraryFilter::default(),
        );
        assert!(!refreshed.allows_profile_selection(action));
        assert!(!refreshed.allows_library_name(rename));
        assert!(!refreshed.allows_library_name(LibraryNameTarget::Create { revision: 1 }));
        let next = LibraryChrome::new(
            window,
            Some(LibrarySelection {
                page: 1,
                ..selection
            }),
            (&history, 0),
            (&bookmarks, 0),
            make_profile(1),
            &LibraryFilter::default(),
        );
        assert_eq!(next.entries.len(), 2);
        assert!(!next.allows_profile_selection(action));
        assert!(!next.allows_library_name(rename));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn profile_name_editor_is_bounded_and_rejects_invalid_names() {
        let mut editor = LibraryNameEditor::new(LibraryNameTarget::Create { revision: 1 });
        assert!(!editor.is_valid());
        assert!(!editor.insert("\n"));
        assert!(!editor.insert("é"));
        assert!(editor.insert(" Work"));
        assert!(!editor.is_valid());
        editor.select_all();
        assert_eq!(editor.text(), " Work");
        assert!(editor.insert("Work"));
        assert!(editor.is_valid());
        assert!(editor.insert(&"x".repeat(crate::MAX_PROFILE_DISPLAY_NAME_BYTES - 4)));
        assert!(!editor.insert("x"));
        assert!(editor.is_valid());
        editor.select_all();
        assert!(!editor.insert("\n"));
        assert_eq!(editor.text().len(), crate::MAX_PROFILE_DISPLAY_NAME_BYTES);
        editor.backspace();
        assert!(editor.text().is_empty());
        assert!(editor.accepts(ChromeAction::SubmitLibraryName(editor.target)));
        assert!(
            !editor.accepts(ChromeAction::SubmitLibraryName(LibraryNameTarget::Create {
                revision: 2
            }))
        );
        assert!(
            !editor.accepts(ChromeAction::CancelLibraryName(LibraryNameTarget::Create {
                revision: 2
            }))
        );
    }

    #[test]
    fn profile_management_row_does_not_overlap_web_content() {
        let layout = ChromeLayout::new(640, 480, 1.0)
            .unwrap()
            .with_library(true, true);
        assert!(layout.profile_management);
        assert_eq!(
            layout.header_height(),
            HEADER_HEIGHT + LIBRARY_HEIGHT + LIBRARY_ROW_HEIGHT
        );
        assert!(!layout.contains_content(10.0, f64::from(layout.header_height() - 1)));
        assert!(layout.contains_content(10.0, f64::from(layout.header_height())));
        let short = ChromeLayout::new(640, HEADER_HEIGHT + LIBRARY_HEIGHT + 1, 1.0)
            .unwrap()
            .with_library(true, true);
        assert!(short.library_open);
        assert!(!short.profile_management);
        assert_eq!(short.header_height(), HEADER_HEIGHT + LIBRARY_HEIGHT);
    }

    #[test]
    fn library_filter_pages_and_revalidates_exact_visible_entries() {
        let app = BrowserApp::bootstrap().unwrap();
        let window = app.windows().next().unwrap();
        let mut history = BrowsingHistorySnapshot::default();
        for index in 0u64..8 {
            let host = if index.is_multiple_of(2) {
                "match"
            } else {
                "other"
            };
            history
                .record_visit(index, format!("https://{host}.test/{index}"))
                .unwrap();
        }
        let mut bookmarks = BookmarksSnapshot::default();
        bookmarks.add_bookmark("", "https://match.test/").unwrap();
        bookmarks.add_bookmark("", "https://other.test/").unwrap();
        let mut selection = LibrarySelection::new(LibraryKind::History);
        let mut filter = LibraryFilter::default();
        let unfiltered = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 1),
            (&bookmarks, 1),
            test_profile(),
            &filter,
        );
        let stale = unfiltered.entries[1].action;
        filter.focus();
        assert!(filter.insert("match"));
        filter.apply(&mut selection).unwrap();
        let filtered = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 1),
            (&bookmarks, 1),
            test_profile(),
            &filter,
        );
        assert_eq!(filtered.entries.len(), 3);
        assert!(filtered.can_next);
        assert!(filtered.resolve(stale).is_none());
        assert!(!filtered.allows_removal(stale.removal().unwrap()));
        assert_eq!(
            filtered.resolve(filtered.entries[0].action).as_deref(),
            Some("https://match.test/6")
        );
        selection.page = 1;
        let last = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 1),
            (&bookmarks, 1),
            test_profile(),
            &filter,
        );
        assert_eq!(last.entries.len(), 1);
        assert!(!last.can_next);
        selection = LibrarySelection::new(LibraryKind::Bookmarks);
        filter.apply(&mut selection).unwrap();
        let filtered = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 1),
            (&bookmarks, 1),
            test_profile(),
            &filter,
        );
        assert_eq!(filtered.entries.len(), 1);
        assert_eq!(
            filtered.resolve(filtered.entries[0].action).as_deref(),
            Some("https://match.test/")
        );
        filter.select_all();
        assert!(!filter.insert(&"a".repeat(129)));
        assert_eq!(filter.text(), "match");
        assert!(filter.insert("missing"));
        filter.apply(&mut selection).unwrap();
        let empty = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 1),
            (&bookmarks, 1),
            test_profile(),
            &filter,
        );
        assert!(!empty.has_entries());
        assert!(!empty.can_next);
        filter.reset();
        assert!(filter.text().is_empty());
        assert!(!filter.focused);
        filter.apply(&mut selection).unwrap();
        let cleared = LibraryChrome::new(
            window,
            Some(selection),
            (&history, 1),
            (&bookmarks, 1),
            test_profile(),
            &filter,
        );
        assert_eq!(cleared.entries.len(), 2);
        assert!(cleared.resolve(filtered.entries[0].action).is_none());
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
    fn address_range_editing_preserves_utf8_and_replaces_only_the_selection() {
        let app = BrowserApp::bootstrap().unwrap();
        let tab = app.windows().next().unwrap().active_tab_id().unwrap();
        let mut text = "aébc".to_owned();
        let mut cursor = AddressCursor::new(tab, text.len());
        cursor.key(&mut text, AddressKey::Home);
        cursor.key(&mut text, AddressKey::Right);
        cursor.key(&mut text, AddressKey::SelectRight);
        assert_eq!(cursor.range(), (1, 3));
        assert_eq!(cursor.visible(&text, 20).2, Some((1, 7)));
        cursor.key(&mut text, AddressKey::SelectLeft);
        assert_eq!(cursor.range(), (1, 1));
        cursor.key(&mut text, AddressKey::SelectHome);
        assert_eq!(cursor.range(), (0, 1));
        assert!(cursor.insert(&mut text, "z"));
        assert_eq!(text, "zébc");
        cursor.key(&mut text, AddressKey::SelectEnd);
        cursor.key(&mut text, AddressKey::Backspace);
        assert_eq!(text, "z");
        cursor.key(&mut text, AddressKey::SelectAll);
        assert!(cursor.insert(&mut text, &"a".repeat(MAX_ADDRESS_BYTES)));
        cursor.key(&mut text, AddressKey::SelectLeft);
        cursor.key(&mut text, AddressKey::End);
        cursor.key(&mut text, AddressKey::SelectLeft);
        assert!(!cursor.insert(&mut text, "xx"));
        assert_eq!(cursor.range(), (MAX_ADDRESS_BYTES - 1, MAX_ADDRESS_BYTES));
        assert!(cursor.insert(&mut text, "z"));
        assert!(text.ends_with('z'));
    }

    #[test]
    fn address_selection_projects_only_visible_cells() {
        let app = BrowserApp::bootstrap().unwrap();
        let tab = app.windows().next().unwrap().active_tab_id().unwrap();
        let mut text = "0123456789".to_owned();
        let mut cursor = AddressCursor::new(tab, text.len());
        assert_eq!(cursor.visible(&text, 5), ("6789".into(), 4, Some((0, 4))));
        cursor.key(&mut text, AddressKey::Home);
        cursor.key(&mut text, AddressKey::SelectEnd);
        cursor.key(&mut text, AddressKey::SelectLeft);
        assert_eq!(cursor.visible(&text, 5), ("56789".into(), 4, Some((0, 4))));
        cursor.key(&mut text, AddressKey::Left);
        assert_eq!(cursor.visible(&text, 5), ("01234".into(), 0, None));
    }

    #[test]
    fn address_pointer_placement_uses_visible_cells_and_utf8_boundaries() {
        let app = BrowserApp::bootstrap().unwrap();
        let tab = app.windows().next().unwrap().active_tab_id().unwrap();
        let mut text = "0123456789".to_owned();
        let mut cursor = AddressCursor::new(tab, text.len());
        cursor.place_at_cell(&text, 5, 1, false);
        assert_eq!(cursor.range(), (7, 7));
        cursor.place_at_cell(&text, 5, 0, true);
        assert_eq!(cursor.range(), (3, 7));
        assert!(cursor.insert(&mut text, "x"));
        assert_eq!(text, "012x789");

        let mut text = "aébc".to_owned();
        let mut cursor = AddressCursor::new(tab, text.len());
        cursor.key(&mut text, AddressKey::Home);
        cursor.place_at_cell(&text, 20, 3, false);
        assert_eq!(cursor.range(), (1, 1));
        cursor.place_at_cell(&text, 20, 6, true);
        assert_eq!(cursor.range(), (1, 3));
        assert!(cursor.insert(&mut text, "z"));
        assert_eq!(text, "azbc");
        cursor.place_at_cell(&text, 20, 20, false);
        assert_eq!(cursor.range(), (text.len(), text.len()));
    }

    #[test]
    fn display_escapes_control_and_unicode_without_hiding_suffix() {
        assert_eq!(display_ascii("a\u{202e}b\n"), "a\\u{202e}b\\n");
        assert_eq!(clipped("https://example.test/", 11), "https://...");
    }
}
