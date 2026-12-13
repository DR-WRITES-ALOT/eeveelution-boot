use std::{env, fs, path::PathBuf};

fn paths(name: &str, defaults: &str) -> String {
    let value = env::var(name).unwrap_or_else(|_| defaults.to_owned());
    value
        .split(';')
        .map(|path| {
            assert!(
                path.starts_with('\\')
                    && path.ends_with(".efi")
                    && path
                        .bytes()
                        .all(|byte| byte.is_ascii_graphic() || byte == b' ')
                    && !path.eq_ignore_ascii_case("\\EFI\\BOOT\\BOOTX64.EFI"),
                "Invalid {name} loader path: {path}"
            );
            format!("cstr16!({path:?}),")
        })
        .collect()
}

fn main() {
    for name in [
        "EEVEELUTION_BOOT_LINUX_PATHS",
        "EEVEELUTION_BOOT_WINDOWS_PATHS",
        "EEVEELUTION_BOOT_ESP_GUID",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let linux = paths(
        "EEVEELUTION_BOOT_LINUX_PATHS",
        r"\EFI\systemd\systemd-bootx64.efi;\EFI\arch\grubx64.efi;\EFI\Linux\arch-linux.efi",
    );
    let windows = paths(
        "EEVEELUTION_BOOT_WINDOWS_PATHS",
        r"\EFI\Microsoft\Boot\bootmgfw.efi",
    );
    let esp = env::var("EEVEELUTION_BOOT_ESP_GUID")
        .ok()
        .map_or("None".to_owned(), |guid| {
            format!("Some(uefi::guid!({guid:?}))")
        });
    let source = format!(
        "const ARCH_PATHS: &[&CStr16] = &[{linux}];\nconst WINDOWS_PATHS: &[&CStr16] = &[{windows}];\nconst ESP: Option<uefi::Guid> = {esp};\n"
    );
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("boot_config.rs"),
        source,
    )
    .unwrap();
}
