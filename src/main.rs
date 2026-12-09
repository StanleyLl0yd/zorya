#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut arguments = std::env::args_os();
    let _program = arguments.next();

    match (arguments.next(), arguments.next()) {
        (Some(argument), None) if argument == "--version" => {
            println!("Zorya {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        (Some(argument), None) if argument == "--native-smoke" => finish(zorya::run_native_smoke()),
        (Some(argument), None) if argument == "--native-tab-activation-smoke" => {
            finish(zorya::run_native_tab_activation_smoke())
        }
        (Some(argument), None) if argument == "--native-tab-close-smoke" => {
            finish(zorya::run_native_tab_close_smoke())
        }
        (Some(argument), None) if argument == "--native-tab-supersession-smoke" => {
            finish(zorya::run_native_tab_supersession_smoke())
        }
        (Some(argument), None) if argument == "--native-http-navigation-smoke" => {
            finish(zorya::run_native_http_navigation_smoke())
        }
        (Some(argument), None) if argument == "--native-address-navigation-smoke" => {
            finish(zorya::run_native_address_navigation_smoke())
        }
        (Some(argument), None) if argument == "--native-profile-cycle-smoke" => {
            finish(zorya::run_native_profile_cycle_smoke())
        }
        (Some(argument), None) if argument == "--native-color-scheme-smoke" => {
            finish(zorya::run_native_color_scheme_smoke())
        }
        (Some(argument), None) if argument == "--native-bookmarks-persistence-smoke" => {
            finish(zorya::run_native_bookmarks_persistence_smoke())
        }
        (Some(argument), None) if argument == "--native-session-restore-persistence-smoke" => {
            finish(zorya::run_native_session_restore_persistence_smoke())
        }
        (Some(argument), None) if argument == "--native-bookmark-toggle-add-smoke" => {
            finish(zorya::run_native_bookmark_toggle_add_smoke())
        }
        (Some(argument), None) if argument == "--native-bookmark-toggle-remove-smoke" => {
            finish(zorya::run_native_bookmark_toggle_remove_smoke())
        }
        (Some(argument), Some(case))
            if argument == "--native-public-document-smoke" && arguments.next().is_none() =>
        {
            match case.to_str() {
                Some(case) => finish(zorya::run_native_public_document_smoke(case)),
                None => {
                    eprintln!("zorya: unsupported public document smoke case");
                    ExitCode::FAILURE
                }
            }
        }
        (Some(argument), Some(location)) if argument == "--open" && arguments.next().is_none() => {
            match location.into_string() {
                Ok(location) => finish_interactive(zorya::run_open(&location)),
                Err(_) => {
                    eprintln!("zorya: the startup URL must be valid Unicode");
                    ExitCode::FAILURE
                }
            }
        }
        (None, None) => finish_interactive(zorya::run()),
        _ => {
            eprintln!("zorya: unsupported command-line arguments; use --open <http(s) URL>");
            ExitCode::FAILURE
        }
    }
}

fn finish(result: Result<(), Box<dyn std::error::Error>>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("zorya: {error}");
            ExitCode::FAILURE
        }
    }
}

fn finish_interactive(result: Result<(), Box<dyn std::error::Error>>) -> ExitCode {
    #[cfg(target_os = "windows")]
    if result.is_err() {
        let marker = std::env::temp_dir().join("Zorya-launch-failure.txt");
        if let Err(error) = write_launch_failure_marker(&marker) {
            if error.kind() != std::io::ErrorKind::AlreadyExists {
                eprintln!("zorya: could not record launch failure: {}", error.kind());
            }
        }
    }
    finish(result)
}

#[cfg(target_os = "windows")]
fn write_launch_failure_marker(path: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;

    // Do not overwrite an existing file or retain browsing locations or raw errors.
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?
        .write_all(
            b"Zorya interactive launch failed. For details, run .\\zorya.exe 2>&1 | Out-String in PowerShell.\r\n",
        )
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::write_launch_failure_marker;

    #[test]
    fn launch_failure_marker_does_not_overwrite_existing_file() {
        let directory = std::env::temp_dir().join(format!(
            "zorya-launch-marker-test-{}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).unwrap();
        let marker = directory.join("failure.txt");

        write_launch_failure_marker(&marker).unwrap();
        let first = std::fs::read(&marker).unwrap();
        assert!(first.starts_with(b"Zorya interactive launch failed."));
        assert_eq!(
            write_launch_failure_marker(&marker).unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );
        assert_eq!(std::fs::read(&marker).unwrap(), first);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
