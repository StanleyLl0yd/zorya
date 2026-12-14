#[cfg(windows)]
#[path = "src/branding.rs"]
mod branding;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/branding.rs");
    println!("cargo:rerun-if-changed=assets/branding/zorya-icon.png");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    #[cfg(windows)]
    windows_resources();
    #[cfg(not(windows))]
    panic!("Windows executable resources require a native Windows SDK build");
}

#[cfg(windows)]
fn windows_resources() {
    use std::{env, fs, path::PathBuf};

    let target = env::var("TARGET").expect("Cargo target");
    assert!(
        target.ends_with("-windows-msvc"),
        "Windows resources require the MSVC toolchain"
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let icon = branding::application_icon().expect("decode canonical Zorya icon");
    fs::write(out.join("zorya.ico"), windows_icon(&icon)).expect("write derived Windows icon");

    let version = env!("CARGO_PKG_VERSION");
    let major: u16 = env!("CARGO_PKG_VERSION_MAJOR").parse().expect("major");
    let minor: u16 = env!("CARGO_PKG_VERSION_MINOR").parse().expect("minor");
    let patch: u16 = env!("CARGO_PKG_VERSION_PATCH").parse().expect("patch");
    assert!(
        env!("CARGO_PKG_VERSION_PRE").is_empty(),
        "numeric versions only"
    );
    let script = format!(
        r#"LANGUAGE 0x09, 0x01
1 ICON "zorya.ico"
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0
FILEOS 0x40004L
FILETYPE 1
FILESUBTYPE 0
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "Zorya Project\0"
            VALUE "FileDescription", "Zorya Web Browser\0"
            VALUE "FileVersion", "{version}.0\0"
            VALUE "InternalName", "zorya\0"
            VALUE "LegalCopyright", "Copyright (c) 2026 Stanley Lloyd and Zorya Project Contributors\0"
            VALUE "OriginalFilename", "zorya.exe\0"
            VALUE "ProductName", "Zorya\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );
    fs::write(out.join("zorya.rc"), script).expect("write Windows resource script");

    let mut compiler = resource_compiler(&target);
    let status = compiler
        .current_dir(&out)
        .args(["/nologo", "/fo", "zorya.res", "zorya.rc"])
        .status()
        .expect("run Windows SDK resource compiler");
    assert!(
        status.success(),
        "Windows resource compilation failed: {status}"
    );
    println!(
        "cargo:rustc-link-arg-bin=zorya={}",
        out.join("zorya.res").display()
    );
}

#[cfg(windows)]
fn resource_compiler(target: &str) -> std::process::Command {
    use std::{env, process::Command};

    if let Some(command) = find_msvc_tools::find(target, "rc.exe") {
        return command;
    }

    let linker = find_msvc_tools::find(target, "link.exe").expect("find MSVC SDK environment");
    let path = linker
        .get_envs()
        .find(|(key, _)| key.to_string_lossy().eq_ignore_ascii_case("PATH"))
        .and_then(|(_, value)| value)
        .map(|value| value.to_os_string())
        .or_else(|| env::var_os("PATH"))
        .expect("MSVC SDK PATH");
    let executable = env::split_paths(&path)
        .map(|directory| directory.join("rc.exe"))
        .find(|candidate| candidate.is_file())
        .expect("Windows SDK rc.exe is required");
    let mut command = Command::new(executable);
    for (key, value) in linker.get_envs() {
        if let Some(value) = value {
            command.env(key, value);
        } else {
            command.env_remove(key);
        }
    }
    command
}

#[cfg(windows)]
fn windows_icon(icon: &branding::ApplicationIcon) -> Vec<u8> {
    let sizes = [16_u32, 24, 32, 48, 64, 128, 256];
    let images: Vec<_> = sizes
        .iter()
        .map(|&size| {
            let rgba = downsample(icon, size);
            let mut bytes = Vec::new();
            {
                let mut encoder = png::Encoder::new(&mut bytes, size, size);
                encoder.set_color(png::ColorType::Rgba);
                encoder.set_depth(png::BitDepth::Eight);
                let mut writer = encoder.write_header().expect("icon PNG header");
                writer.write_image_data(&rgba).expect("icon PNG pixels");
            }
            bytes
        })
        .collect();
    let mut ico = vec![0, 0, 1, 0];
    ico.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6_u32 + 16 * sizes.len() as u32;
    for (&size, image) in sizes.iter().zip(&images) {
        let dimension = if size == 256 { 0 } else { size as u8 };
        ico.extend_from_slice(&[dimension, dimension, 0, 0]);
        ico.extend_from_slice(&1_u16.to_le_bytes());
        ico.extend_from_slice(&32_u16.to_le_bytes());
        let length = u32::try_from(image.len()).expect("bounded icon image");
        ico.extend_from_slice(&length.to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset = offset.checked_add(length).expect("bounded ICO size");
    }
    for image in images {
        ico.extend_from_slice(&image);
    }
    ico
}

#[cfg(windows)]
fn downsample(icon: &branding::ApplicationIcon, size: u32) -> Vec<u8> {
    assert!(icon.width >= size && icon.height >= size);
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut sums = [0_u64; 3];
            let mut alpha = 0_u64;
            let mut count = 0_u64;
            for sy in y * icon.height / size..(y + 1) * icon.height / size {
                for sx in x * icon.width / size..(x + 1) * icon.width / size {
                    let i = ((sy * icon.width + sx) * 4) as usize;
                    let a = u64::from(icon.rgba[i + 3]);
                    for (channel, sum) in sums.iter_mut().enumerate() {
                        *sum += u64::from(icon.rgba[i + channel]) * a;
                    }
                    alpha += a;
                    count += 1;
                }
            }
            for sum in sums {
                rgba.push(sum.checked_div(alpha).unwrap_or(0) as u8);
            }
            rgba.push((alpha / count) as u8);
        }
    }
    rgba
}
