//! Consume a single screenshot request per click. No readback in the game loop.
//! A failed crop must never fall through to saving the entire desktop or window.
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};

type Outcome = Result<String, String>;

pub(super) struct Pending {
    rx: crossbeam_channel::Receiver<Outcome>,
    deadline: f64,
}
impl Pending {
    pub fn outcome(&self, at: f64) -> Option<Outcome> {
        match self.rx.try_recv() {
            Ok(result) => Some(result),
            Err(crossbeam_channel::TryRecvError::Empty) if at < self.deadline => None,
            Err(_) => Some(Err("capture did not complete".into())),
        }
    }
}

#[derive(Clone, Copy)]
struct Crop {
    origin: UVec2,
    extent: UVec2,
    window: UVec2,
}
impl Crop {
    fn new(size: Vec2, center: Vec2, window: UVec2) -> Option<Self> {
        // UiGlobalTransform and ComputedNode are already physical pixels.
        let start = (center - size * 0.5).round();
        let end = (center + size * 0.5).round();
        if !size.is_finite()
            || !center.is_finite()
            || size.min_element() < 1.
            || start.min_element() < 0.
            || end.cmpgt(window.as_vec2()).any()
        {
            return None;
        }
        Some(Self {
            origin: start.as_uvec2(),
            extent: (end - start).as_uvec2(),
            window,
        })
    }
    fn write(self, frame: Image) -> Outcome {
        if frame.size() != self.window {
            return Err("window resized".into());
        }
        let img = frame.try_into_dynamic().map_err(|e| e.to_string())?;
        let clipped = img.crop_imm(self.origin.x, self.origin.y, self.extent.x, self.extent.y);
        let mut png = std::io::Cursor::new(Vec::new());
        // Drop the window's alpha channel, which can encode scene brightness.
        image::DynamicImage::ImageRgb8(clipped.to_rgb8())
            .write_to(&mut png, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        let stem = format!(
            "Survivors-{}-{}",
            super::daily::today(),
            benilla_ui::civil::unix_seconds()
        );
        save(&stem, png.into_inner())
    }
}

pub(super) fn capture(
    commands: &mut Commands,
    size: Vec2,
    center: Vec2,
    window: UVec2,
    now: f64,
) -> Option<Pending> {
    let crop = Crop::new(size, center, window)?;
    let (tx, rx) = crossbeam_channel::bounded(1);
    commands
        .spawn(Screenshot::primary_window())
        .observe(move |event: On<ScreenshotCaptured>| {
            let tx = tx.clone();
            let frame = event.image.clone();
            #[cfg(not(target_arch = "wasm32"))]
            bevy::tasks::IoTaskPool::get()
                .spawn(async move {
                    let _ = tx.send(crop.write(frame));
                })
                .detach();
            #[cfg(target_arch = "wasm32")]
            let _ = tx.send(crop.write(frame));
        });
    Some(Pending {
        rx,
        deadline: now + 20.,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn save(stem: &str, png: Vec<u8>) -> Outcome {
    use std::{fs, io::Write};
    let dir = crate::local_state::screenshots_dir().ok_or("no local folder")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for i in 0..1000 {
        let name = if i == 0 {
            format!("{stem}.png")
        } else {
            format!("{stem}-{i}.png")
        };
        let path = dir.join(&name);
        let mut file = match fs::File::create_new(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        };
        if let Err(e) = file.write_all(&png).and_then(|_| file.flush()) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(e.to_string());
        }
        info!("survivors: battle record {}", path.display());
        return Ok(format!("benilla-config/Screenshots/{name}"));
    }
    Err("too many files with this name".into())
}

#[cfg(target_arch = "wasm32")]
fn save(stem: &str, png: Vec<u8>) -> Outcome {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen(inline_js = r#"
        export function saveBattleCard(name, bytes) {
            const a=document.createElement('a');
            a.download=name;
            const url=URL.createObjectURL(new Blob([bytes.slice()], {type:'image/png'}));
            try {
                a.href=url;
                document.body.appendChild(a);
                a.click();
            } finally {
                a.remove();
                setTimeout(()=>URL.revokeObjectURL(url),30000);
            }
        }
    "#)]
    extern "C" {
        #[wasm_bindgen(catch, js_name=saveBattleCard)]
        fn download(name: &str, bytes: &[u8]) -> Result<(), JsValue>;
    }
    let file = format!("{stem}.png");
    download(&file, &png).map_err(|e| format!("{e:?}"))?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retina_crop_rejects_partial_or_hidden_cards() {
        let screen = UVec2::new(2560, 1600);
        let c = Crop::new(Vec2::new(1816., 1188.), Vec2::new(1280., 706.), screen).unwrap();
        assert_eq!(c.origin, UVec2::new(372, 112));
        assert_eq!(c.extent, UVec2::new(1816, 1188));
        assert!(Crop::new(Vec2::splat(100.), Vec2::ZERO, screen).is_none());
        assert!(Crop::new(Vec2::ZERO, Vec2::splat(20.), screen).is_none());
    }
}
