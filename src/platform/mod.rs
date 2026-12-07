#[cfg(not(target_os = "windows"))]
use std::error::Error;
#[cfg(not(target_os = "windows"))]
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunMode {
    Interactive,
    ExitAfterFirstPresentation,
    ExitAfterTabActivation,
    ExitAfterTabClose,
    ExitAfterRapidTabActivation,
    ExitAfterRealHttpNavigation,
    ExitAfterPublicDocument,
    ExitAfterAddressNavigation,
    ExitAfterProfileCycle,
    ExitAfterColorSchemeCycle,
    ExitAfterBookmarksPersistence,
    ExitAfterSessionRestorePersistence,
    ExitAfterBookmarkToggleAdd,
    ExitAfterBookmarkToggleRemove,
}

#[cfg(target_os = "windows")]
mod chrome_layout;
#[cfg(target_os = "windows")]
mod chrome_renderer;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "windows")]
pub(crate) use windows::run_with_location;

pub(crate) fn run(mode: RunMode) -> Result<(), Box<dyn std::error::Error>> {
    run_with_location(mode, None)
}

#[cfg(not(target_os = "windows"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UnsupportedPlatform;

#[cfg(not(target_os = "windows"))]
impl fmt::Display for UnsupportedPlatform {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .write_str("the Zorya native developer shell is currently available only on Windows")
    }
}

#[cfg(not(target_os = "windows"))]
impl Error for UnsupportedPlatform {}

#[cfg(not(target_os = "windows"))]
pub(crate) fn run_with_location(
    _mode: RunMode,
    _location: Option<String>,
) -> Result<(), Box<dyn Error>> {
    Err(Box::new(UnsupportedPlatform))
}
