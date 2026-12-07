use std::process::Command;

#[test]
fn rejects_unsupported_or_sensitive_startup_locations_before_native_startup() {
    for input in [
        "file:///C:/Windows",
        "javascript:alert(1)",
        "https://user:secret@example.test/",
        "example.test",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_zorya"))
            .args(["--open", input])
            .output()
            .expect("run Zorya with invalid startup location");
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("startup URL must be"));
        assert!(!stderr.contains(input));
    }
}

#[test]
fn rejects_extra_startup_arguments() {
    let output = Command::new(env!("CARGO_BIN_EXE_zorya"))
        .args(["--open", "https://example.test/", "--version"])
        .output()
        .expect("run Zorya with extra arguments");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unsupported command-line arguments"));
}

#[test]
fn rejects_unlisted_public_document_smoke_cases_before_native_startup() {
    for case in ["https://example.com/", "unknown"] {
        let output = Command::new(env!("CARGO_BIN_EXE_zorya"))
            .args(["--native-public-document-smoke", case])
            .output()
            .expect("run Zorya with invalid public document case");
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("unsupported public document smoke case"));
        assert!(!stderr.contains(case));
    }
}
