//! Survivors' font loader accepts one face via WOW_CJK_FONT. Mobile systems
//! normally ship CJK collections. Materialize only the selected face locally
//! in the OS cache, never in Data, the shared save folder, or the app bundle.
use std::fs;
use std::path::{Path, PathBuf};
use ttf_parser::Face;
#[path = "../../benilla-app/src/survivors/font_face.rs"]
mod font_face;
use font_face::standalone;

struct OutlineProbe;
impl ttf_parser::OutlineBuilder for OutlineProbe {
    fn move_to(&mut self, _: f32, _: f32) {}
    fn line_to(&mut self, _: f32, _: f32) {}
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
    fn curve_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) {}
    fn close(&mut self) {}
}

// A successfully parsed face can still fail in swash after extraction.
fn static_face(face: &Face<'_>) -> bool {
    !face.is_variable()
        && !face
            .raw_face()
            .table_records
            .into_iter()
            .any(|t| &t.tag.to_bytes() == b"CFF2")
}

fn supports_zh(face: &Face<'_>) -> bool {
    if !static_face(face) {
        return false;
    }
    "A0简体中文领主宝箱技能".chars().all(|c| {
        let Some(gid) = face.glyph_index(c) else {
            return false;
        };
        face.outline_glyph(gid, &mut OutlineProbe).is_some()
    })
}

fn user_font(dir: &Path) -> Option<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ttf"))
        })
        .collect();
    paths.sort();
    paths.into_iter().find(|p| {
        if !p
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 64 * 1024 * 1024)
        {
            return false;
        }
        let Ok(bytes) = fs::read(p) else { return false };
        !bytes.starts_with(b"ttcf") && Face::parse(&bytes, 0).is_ok_and(|f| supports_zh(&f))
    })
}

pub(super) fn discover(documents: &Path, data: &Path) -> Option<PathBuf> {
    let system = [
        "/system/fonts/NotoSansSC-Regular.ttf",
        "/system/fonts/NotoSansCJK-Regular.ttc",
        "/system/fonts/DroidSansFallback.ttf",
        "/System/Library/Fonts/LanguageSupport/PingFang.ttc",
        "/System/Library/Fonts/Core/PingFang.ttc",
        "/System/Library/Fonts/Cache/STHeiti-Light.ttc",
    ];
    let candidates = std::env::var_os("AZS_SYSTEM_FONT")
        .map(PathBuf::from)
        .into_iter()
        .chain(system.map(PathBuf::from));
    find_font(documents, data, candidates)
}

fn find_font(
    documents: &Path,
    data: &Path,
    system: impl IntoIterator<Item = PathBuf>,
) -> Option<PathBuf> {
    user_font(documents)
        .or_else(|| user_font(data))
        .or_else(|| system.into_iter().find_map(|path| system_font(&path)))
}

fn system_font(path: &Path) -> Option<PathBuf> {
    let bytes = fs::read(path).ok()?;
    let count = ttf_parser::fonts_in_collection(&bytes);
    if count.is_none()
        && path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("ttf"))
    {
        return supports_zh(&Face::parse(&bytes, 0).ok()?).then(|| path.to_owned());
    }
    let face = (0..count.unwrap_or(1))
        .filter_map(|i| Face::parse(&bytes, i).ok())
        .filter(supports_zh)
        .max_by_key(|face| {
            let sc = face
                .names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
                .filter_map(|n| n.to_string())
                .any(|name| name.contains("SC"));
            (
                sc,
                std::cmp::Reverse(face.weight().to_number().abs_diff(400)),
            )
        })?;
    let dir = PathBuf::from(std::env::var_os("AZS_CACHE_DIR")?);
    fs::create_dir_all(&dir).ok()?;
    let file = dir.join("survivors-cjk.ttf");
    let single = standalone(&face)?;
    if !supports_zh(&Face::parse(&single, 0).ok()?) {
        return None;
    }
    fs::write(&file, single).ok()?;
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_or_malformed_font_falls_back() {
        let tmp = std::env::temp_dir().join(format!("azs-font-test-{}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let file = tmp.join("font.TTF");
        let lookup = || find_font(&tmp, &tmp.join("Data"), [file.clone()]);
        assert!(lookup().is_none());
        fs::write(&file, b"ttcf\0\0").unwrap();
        assert!(lookup().is_none());
        fs::remove_file(file).unwrap();
        fs::remove_dir(tmp).unwrap();
    }

    #[test]
    fn variable_and_cff2_system_faces_are_skipped_before_extraction() {
        for (key, tag) in [("AZS_TEST_VARIABLE", b"fvar"), ("AZS_TEST_CFF2", b"CFF2")] {
            let Some(path) = std::env::var_os(key) else {
                continue;
            };
            let bytes = fs::read(path).unwrap();
            let face = Face::parse(&bytes, 0).unwrap();
            assert!(face
                .raw_face()
                .table(ttf_parser::Tag::from_bytes(tag))
                .is_some());
            assert!(!static_face(&face));
            assert!(!supports_zh(&face));
        }
    }

    #[test]
    fn custom_font_beside_data_wins() {
        let Some(source) = std::env::var_os("AZS_TEST_TTF") else {
            return;
        };
        let tmp = std::env::temp_dir().join(format!("azs-font-override-{}", std::process::id()));
        let data = tmp.join("Data");
        fs::create_dir_all(&data).unwrap();
        let file = tmp.join("User.TTF");
        fs::copy(source, &file).unwrap();
        assert_eq!(discover(&tmp, &data), Some(file.clone()));
        let imported = data.join("cjk.ttf");
        fs::rename(file, &imported).unwrap();
        assert_eq!(discover(&tmp, &data), Some(imported.clone()));
        fs::remove_file(imported).unwrap();
        fs::remove_dir(data).unwrap();
        fs::remove_dir(tmp).unwrap();
    }

    #[test]
    fn local_collection_roundtrip() {
        let Some(path) = std::env::var_os("AZS_TEST_TTC") else {
            return;
        };
        let bytes = fs::read(path).unwrap();
        let face = Face::parse(&bytes, 0).unwrap();
        assert!(supports_zh(&face));
        let single = standalone(&face).unwrap();
        assert!(!single.starts_with(b"ttcf"));
        let extracted = Face::parse(&single, 0).unwrap();
        assert!(supports_zh(&extracted));
        assert_eq!(extracted.glyph_index('领'), face.glyph_index('领'));
    }
}
