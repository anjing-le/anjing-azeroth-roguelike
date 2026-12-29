//! Stamps the commit this binary was built from, and embeds the Windows app icon.

fn main() {
    benilla_buildstamp::emit();
    embed_windows_icon();
}

#[cfg(not(target_os = "windows"))]
fn embed_windows_icon() {}

#[cfg(target_os = "windows")]
fn embed_windows_icon() {
    use std::path::PathBuf;
    use std::process::Command;

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("../../assets/icon/AppIcon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    if !icon.is_file() {
        return;
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_file = out_dir.join("app_icon.rc");
    let res_file = out_dir.join("app_icon.res");
    let icon_escaped = icon.to_string_lossy().replace('\\', "\\\\");
    let _ = std::fs::write(&rc_file, format!("1 ICON \"{icon_escaped}\"\n"));

    let rc = find_windows_rc();
    let Some(rc_bin) = rc else {
        println!("cargo:warning=rc.exe not found; skipping Windows icon embedding");
        return;
    };
    let status = Command::new(rc_bin)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .status();
    if status.is_ok_and(|s| s.success()) && res_file.is_file() {
        println!("cargo:rustc-link-arg-bin=warcraft-survivors={}", res_file.display());
    }
}

#[cfg(target_os = "windows")]
fn find_windows_rc() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if std::process::Command::new("rc.exe")
        .arg("/?")
        .output()
        .is_ok()
    {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&kits)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join(r"x64\rc.exe").is_file())
        .collect();
    versions.sort();
    versions.pop().map(|p| p.join(r"x64\rc.exe"))
}
