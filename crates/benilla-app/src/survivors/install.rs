//! Native boot only. Keep all player data external to the program and its bundle.
//! Resolve the install before creating any worker threads or registering mpq://.
mod wizard;

use super::i18n::Locale;
use crate::local_state;
use bevy::app::AppExit;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const GUIDE: &str = "BENILLA_SURVIVORS_INSTALL_GUIDE";
const FILE: &str = "wow-data-path.txt";

/// A packaged executable lives in Foo.app/Contents/MacOS. Probe beside
/// Foo.app, never put mutable configuration inside the signed bundle.
fn beside(exe: &Path) -> Option<&Path> {
    let dir = exe.parent()?;
    if dir.ends_with("Contents/MacOS") {
        if let Some(bundle) = dir.parent().and_then(Path::parent).filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case("app"))
        }) {
            return bundle.parent();
        }
    }
    Some(dir)
}

fn config_root(beside: Option<&Path>) -> Option<PathBuf> {
    if env::var_os("BENILLA_HOME").is_some() || benilla_formats::project_folder().is_some() {
        return None;
    }
    // Retain an existing portable install and share the local checkout's save
    // between cargo run and the bundle made by make macos-app.
    if let Some(base) = beside.filter(|p| {
        p.join("benilla-config").is_dir()
            || (p.join(".git").exists() && p.join("crates/warcraft-survivors").is_dir())
    }) {
        return Some(base.join("benilla-config"));
    }
    #[cfg(target_os = "macos")]
    let base = env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"));
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA")
        .or_else(|| env::var_os("APPDATA"))
        .map(PathBuf::from);
    #[cfg(not(any(target_os = "macos", windows)))]
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    base.map(|p| p.join("Azeroth Survivors").join("benilla-config"))
}

fn remembered() -> Option<PathBuf> {
    let text = local_state::read_to_string(&local_state::home()?.join(FILE)).ok()?;
    let path = PathBuf::from(text.trim_end_matches(['\r', '\n']));
    path.is_absolute().then_some(path)
}
fn remember(data: &Path) -> Result<(), Issue> {
    let path = data
        .to_str()
        .filter(|s| !s.contains(['\r', '\n']))
        .ok_or(Issue::Path)?;
    let file = local_state::home().ok_or(Issue::Storage)?.join(FILE);
    local_state::write_atomic(&file, path).map_err(|_| Issue::Storage)
}

fn candidates(
    beside: Option<&Path>,
    overrides: [Option<PathBuf>; 2],
    saved: Option<PathBuf>,
) -> Vec<PathBuf> {
    // An explicit override (even an empty one) opts out of auto-discovery.
    if overrides.iter().any(Option::is_some) {
        return overrides
            .into_iter()
            .flatten()
            .filter(|p| !p.as_os_str().is_empty())
            .chain(saved)
            .collect();
    }
    // A portable copy can move between disks or share settings with a second
    // installation. Try the copy's own archives before a remembered path.
    let mut choices = Vec::new();
    if let Some(base) = beside {
        choices.extend(["Data", "wow-data/Data", "WoW/Data"].map(|p| base.join(p)));
    }
    choices.extend(saved);
    if let Some(base) = benilla_formats::project_folder() {
        choices.extend(["wow-data/Data", "Data", "WoW/Data"].map(|p| base.join(p)));
    }
    choices.extend(benilla_formats::candidates());
    let mut seen = std::collections::HashSet::new();
    choices.retain(|p| seen.insert(p.clone()));
    choices
}

fn first_verified(paths: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    for path in paths {
        if path.is_dir() {
            match verify(&path) {
                Ok(data) => return Some(data),
                Err(why) => eprintln!("survivors: {} ({})", path.display(), why.text(Locale::En)),
            }
        }
    }
    None
}

/// Only the picker runs in the helper process. Winit permits one event loop
/// per process. The original process has not started winit yet and enters
/// the game as soon as the picker saves and closes.
pub(crate) fn prepare() -> Option<AppExit> {
    let exe = env::current_exe().ok();
    let base = exe.as_deref().and_then(beside);
    if let Some(root) = config_root(base) {
        env::set_var("BENILLA_HOME", root);
    }
    if env::var_os(GUIDE).is_some() {
        return Some(wizard::open());
    }
    let overrides = ["WOW_DATA", "WOW_DATA_DIR"].map(|name| env::var_os(name).map(PathBuf::from));
    if let Some(data) = first_verified(candidates(base, overrides, remembered())) {
        env::set_var("WOW_DATA", data);
        return None;
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return Some(wizard::open());
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    run_picker(exe)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn run_picker(exe: Option<PathBuf>) -> Option<AppExit> {
    let picker = exe
        .ok_or_else(|| std::io::Error::other("missing program path"))
        .and_then(|exe| std::process::Command::new(exe).env(GUIDE, "1").status());
    if !matches!(picker, Ok(status) if status.success()) {
        // A native GPU-independent fallback also covers a failed wizard startup.
        return fallback();
    }
    // Closing the guide without picking a valid client is an explicit cancel.
    let Some(data) = remembered().and_then(|p| verify(&p).ok()) else {
        return Some(AppExit::Success);
    };
    env::set_var("WOW_DATA", data);
    None
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn fallback() -> Option<AppExit> {
    loop {
        let Some(dir) = rfd::FileDialog::new()
            .set_title("Azeroth Survivors · Select a local WoW 1.12.1 client or Data folder")
            .pick_folder()
        else {
            return Some(AppExit::Success);
        };
        match select(&dir) {
            Ok(data) => {
                env::set_var("WOW_DATA", data);
                return None;
            }
            Err(error) => {
                rfd::MessageDialog::new()
                    .set_title("Azeroth Survivors")
                    .set_level(rfd::MessageLevel::Warning)
                    .set_description(error.text(Locale::load()))
                    .show();
            }
        }
    }
}

fn select(dir: &Path) -> Result<PathBuf, Issue> {
    let data = verify(dir)?;
    remember(&data)?;
    Ok(data)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Issue {
    Folder,
    Missing(&'static str),
    Corrupt,
    Version(&'static str),
    Asset(&'static str),
    Storage,
    Path,
}
impl Issue {
    fn text(self, l: Locale) -> String {
        match self {
            Self::Folder => l
                .text(
                    "Choose a client folder containing Data, or Data itself.",
                    "请选择包含 Data 的客户端目录，或直接选择 Data 目录。",
                )
                .into(),
            Self::Missing(file) => format!("{}  {file}", l.text("Missing archive", "缺少归档")),
            Self::Corrupt => l
                .text(
                    "An MPQ could not be opened. Check the files and permissions.",
                    "无法打开 MPQ，请检查文件是否完整、目录是否可读。",
                )
                .into(),
            Self::Version(table) => format!(
                "{}   {table}.dbc",
                l.text(
                    "Expected WoW 1.12.1 build 5875. Incompatible table",
                    "需要 WoW 1.12.1（5875），数据表不兼容"
                )
            ),
            Self::Asset(name) => format!(
                "{}  {name}",
                l.text("Missing or unreadable data", "缺失或无法读取")
            ),
            Self::Storage => l
                .text(
                    "Cannot save wow-data-path.txt. Check write access to benilla-config.",
                    "无法保存 wow-data-path.txt，请检查 benilla-config 的写入权限。",
                )
                .into(),
            Self::Path => l
                .text(
                    "Choose a folder with a UTF-8 path and no line breaks.",
                    "请使用不含换行的 UTF-8 目录名。",
                )
                .into(),
        }
    }
}

fn directory(root: &Path) -> Result<PathBuf, Issue> {
    let children = fs::read_dir(root).map_err(|_| Issue::Folder)?;
    let mut data = None;
    for entry in children.flatten() {
        let filename = entry.file_name();
        let name = filename.to_string_lossy();
        if name.eq_ignore_ascii_case("terrain.MPQ") || name.eq_ignore_ascii_case("patch.MPQ") {
            return Ok(root.to_owned());
        }
        if name.eq_ignore_ascii_case("Data") && entry.path().is_dir() {
            data = Some(entry.path());
        }
    }
    data.ok_or(Issue::Folder)
}

/// Check the same ordered base/patch chain as the runtime. Sound and speech
/// archives are optional. No bytes are extracted to disk or sent elsewhere.
fn verify(root: &Path) -> Result<PathBuf, Issue> {
    let data = directory(root)?.canonicalize().map_err(|_| Issue::Folder)?;
    let files = fs::read_dir(&data)
        .map_err(|_| Issue::Folder)?
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_ascii_lowercase())
        .collect::<std::collections::HashSet<_>>();
    for file in [
        "terrain.MPQ",
        "patch.MPQ",
        "model.MPQ",
        "texture.MPQ",
        "wmo.MPQ",
        "interface.MPQ",
        "fonts.MPQ",
        "dbc.MPQ",
    ] {
        if !files.contains(std::ffi::OsStr::new(&file.to_ascii_lowercase())) {
            return Err(Issue::Missing(file));
        }
    }
    let chain = benilla_formats::open_chain(&data).map_err(|_| Issue::Corrupt)?;
    for (table, fields, rows, ids) in [
        ("Map", 42, Some(44), &[0, 1, 209, 329][..]),
        ("TalentTab", 15, Some(27), &[][..]),
        ("Talent", 21, Some(432), &[][..]),
        ("GameObjectDisplayInfo", 12, None, &[259][..]),
        ("CreatureDisplayInfo", 12, None, &[1934, 913, 2703, 720][..]),
        ("ItemDisplayInfo", 23, None, &[][..]),
        ("Spell", 173, None, &[642, 15473][..]),
    ] {
        let bytes = chain
            .read(&format!(r"DBFilesClient\{table}.dbc"))
            .map_err(|_| Issue::Version(table))?;
        if !table_matches(&bytes, fields, rows, ids) {
            return Err(Issue::Version(table));
        }
    }
    for (name, magic) in [
        (r"World\Maps\Azeroth\Azeroth.wdt", b"REVM"),
        (r"World\Maps\Kalimdor\Kalimdor.wdt", b"REVM"),
        (r"World\Maps\Stratholme\Stratholme.wdt", b"REVM"),
        (r"World\wmo\dungeon\ld_stratholme\stratholme_b.wmo", b"REVM"),
        (
            r"World\SkillActivated\Containers\TreasureChest01.m2",
            b"MD20",
        ),
        (
            r"Interface\Glues\CharacterCreate\UI-CharacterCreate-Classes.blp",
            b"BLP2",
        ),
        (r"Character\Human\Male\HumanMaleSkin00_00.blp", b"BLP2"),
        (r"Fonts\FRIZQT__.ttf", b"\0\x01\0\0"),
    ] {
        if !chain
            .read(name)
            .is_ok_and(|b| b.len() > 20 && b.starts_with(magic))
        {
            return Err(Issue::Asset(name));
        }
    }
    Ok(data)
}

// WDBC headers are untrusted. Compare lengths in u64 before slicing the rows.
// Locale string block sizes differ and are deliberately not fingerprinted.
fn table_matches(b: &[u8], fields: u32, rows: Option<u32>, ids: &[u32]) -> bool {
    if b.len() < 20 || !b.starts_with(b"WDBC") || fields == 0 {
        return false;
    }
    let read = |i| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let (count, width, step, strings) = (read(4), read(8), read(12), read(16));
    if count == 0
        || rows.is_some_and(|n| count != n)
        || width != fields
        || fields.checked_mul(4) != Some(step)
        || 20 + u64::from(count) * u64::from(step) + u64::from(strings) != b.len() as u64
    {
        return false;
    }
    let end = b.len() - strings as usize;
    ids.iter().all(|id| {
        b[20..end]
            .chunks_exact(step as usize)
            .any(|row| row[..4] == id.to_le_bytes())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_is_looked_up_beside_the_bundle_not_in_the_code_signature() {
        assert_eq!(
            beside(Path::new(
                "/Games/Azeroth Survivors.app/Contents/MacOS/warcraft-survivors"
            )),
            Some(Path::new("/Games"))
        );
        assert_eq!(
            beside(Path::new("/Games/client")),
            Some(Path::new("/Games"))
        );
    }

    #[test]
    fn explicitly_empty_install_never_autodiscovers_the_developers_client() {
        let base = Some(Path::new("portable"));
        let empty = PathBuf::from("empty");
        let chosen = PathBuf::from("selected/Data");
        assert_eq!(
            candidates(base, [Some(empty.clone()), None], None),
            [empty.clone()]
        );
        assert!(candidates(base, [Some(PathBuf::new()), None], None).is_empty());
        assert_eq!(
            candidates(base, [None, Some(empty.clone())], Some(chosen.clone())),
            [empty, chosen.clone()]
        );
        let normal = candidates(base, [None, None], Some(chosen.clone()));
        assert_eq!(
            &normal[..4],
            [
                PathBuf::from("portable/Data"),
                PathBuf::from("portable/wow-data/Data"),
                PathBuf::from("portable/WoW/Data"),
                chosen,
            ]
        );
    }

    #[test]
    fn portable_layouts_take_precedence_and_deduplicate_a_saved_path() {
        let root = Path::new("完整包");
        for exe in [
            "Azeroth Survivors.app/Contents/MacOS/warcraft-survivors",
            "Azeroth-Survivors.exe",
        ] {
            let path = root.join(exe);
            let data = root.join("Data");
            let paths = candidates(beside(&path), [None, None], Some(data.clone()));
            assert_eq!(paths[0], data);
            assert_eq!(paths[1], root.join("wow-data/Data"));
            assert_eq!(paths.iter().filter(|p| **p == data).count(), 1);
        }
    }

    #[cfg(unix)]
    #[test]
    fn verified_portable_data_skips_the_picker_even_after_a_move() {
        let data = benilla_formats::wow_data_or_skip!().canonicalize().unwrap();
        let root = env::temp_dir().join(format!("portable-{}", rand::random::<u64>()));
        fs::create_dir_all(root.join("wow-data")).unwrap();
        for (exe, sub) in [
            (
                "Azeroth Survivors.app/Contents/MacOS/warcraft-survivors",
                "Data",
            ),
            ("Azeroth-Survivors.exe", "wow-data/Data"),
        ] {
            let link = root.join(sub);
            std::os::unix::fs::symlink(&data, &link).unwrap();
            let path = root.join(exe);
            let paths = candidates(beside(&path), [None, None], Some(root.join("old/Data")));
            // Only allow the two portable locations, never a developer fallback.
            assert_eq!(
                first_verified(paths.into_iter().take(2)).as_ref(),
                Some(&data)
            );
            fs::remove_file(&link).unwrap();
            if sub == "Data" {
                // An incomplete first candidate must not mask wow-data/Data.
                fs::create_dir(link).unwrap();
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_valid_header_alone_is_not_a_client() {
        let mut bytes = b"WDBC".to_vec();
        for word in [1u32, 1, 4, 1, 259] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        bytes.push(0);
        assert!(table_matches(&bytes, 1, Some(1), &[259]));
        assert!(!table_matches(&bytes, 1, Some(2), &[259]));
        assert!(!table_matches(&bytes, 1, None, &[1]));
        assert!(!table_matches(&bytes[..20], 1, None, &[259]));
        bytes[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!table_matches(&bytes, 1, None, &[]));
    }
}
