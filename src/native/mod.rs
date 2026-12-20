use crate::settings::AppIcon;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod shortcuts;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(target_os = "windows")]
pub use windows::*;

const CUSTOM_ICON: &str = "custom-icon.png";
const CUSTOM_ICON_SIZE: u32 = 256;
const CUSTOM_ICON_LIMIT: u64 = 30 * 1024 * 1024;

/// The picture the user added as the app icon, as a square PNG.
pub fn custom_icon_bytes() -> Option<Vec<u8>> {
    std::fs::read(crate::storage::path(CUSTOM_ICON).ok()?).ok()
}

/// Reads a picture the user chose, cuts it to a centered square and stores it as the custom app
/// icon. Returns false when the file is not a usable picture.
pub fn save_custom_icon(source: &std::path::Path) -> bool {
    (|| -> Option<()> {
        if std::fs::metadata(source).ok()?.len() > CUSTOM_ICON_LIMIT {
            return None;
        }
        let image = image::load_from_memory(&std::fs::read(source).ok()?)
            .ok()?
            .to_rgba8();
        let (width, height) = image.dimensions();
        let side = width.min(height);
        if side == 0 {
            return None;
        }
        let square = image::imageops::crop_imm(&image, (width - side) / 2, (height - side) / 2, side, side)
            .to_image();
        let resized = image::imageops::resize(
            &square,
            CUSTOM_ICON_SIZE,
            CUSTOM_ICON_SIZE,
            image::imageops::FilterType::Lanczos3,
        );
        let mut png = std::io::Cursor::new(Vec::new());
        resized.write_to(&mut png, image::ImageFormat::Png).ok()?;
        let path = crate::storage::path(CUSTOM_ICON).ok()?;
        std::fs::create_dir_all(path.parent()?).ok()?;
        let tmp = path.with_extension("png.tmp");
        std::fs::write(&tmp, png.into_inner()).ok()?;
        std::fs::rename(&tmp, &path).ok()?;
        Some(())
    })()
    .is_some()
}

const BACKGROUND: &str = "background.png";
const BACKGROUND_LIMIT: u64 = 60 * 1024 * 1024;
/// Longest side kept of a background picture: it is stretched over the window anyway.
const BACKGROUND_SIDE: u32 = 1920;

/// The picture the user chose as the app background, as a PNG.
pub fn background_bytes() -> Option<Vec<u8>> {
    std::fs::read(crate::storage::path(BACKGROUND).ok()?).ok()
}

/// Reads a picture the user chose (PNG, JPEG or WebP), shrinks it when it is very large and
/// stores it as the app background. Returns false when the file is not a usable picture.
pub fn save_background(source: &std::path::Path) -> bool {
    (|| -> Option<()> {
        if std::fs::metadata(source).ok()?.len() > BACKGROUND_LIMIT {
            return None;
        }
        let mut image = image::load_from_memory(&std::fs::read(source).ok()?).ok()?;
        if image.width() == 0 || image.height() == 0 {
            return None;
        }
        if image.width().max(image.height()) > BACKGROUND_SIDE {
            image = image.resize(
                BACKGROUND_SIDE,
                BACKGROUND_SIDE,
                image::imageops::FilterType::Triangle,
            );
        }
        let mut png = std::io::Cursor::new(Vec::new());
        image.to_rgba8().write_to(&mut png, image::ImageFormat::Png).ok()?;
        let path = crate::storage::path(BACKGROUND).ok()?;
        std::fs::create_dir_all(path.parent()?).ok()?;
        let tmp = path.with_extension("png.tmp");
        std::fs::write(&tmp, png.into_inner()).ok()?;
        std::fs::rename(&tmp, &path).ok()?;
        Some(())
    })()
    .is_some()
}

pub fn rgba(icon: AppIcon, size: u32) -> Option<(Vec<u8>, u32, u32)> {
    let custom: Vec<u8>;
    let bytes: &[u8] = match icon {
        AppIcon::Custom => match custom_icon_bytes() {
            Some(bytes) => {
                custom = bytes;
                &custom[..]
            }
            None => &include_bytes!("../../assets/appicons/3.png")[..],
        },
        AppIcon::One => include_bytes!("../../assets/appicons/1.png"),
        AppIcon::Two => include_bytes!("../../assets/appicons/2.png"),
        AppIcon::Three => include_bytes!("../../assets/appicons/3.png"),
        AppIcon::Four => include_bytes!("../../assets/appicons/4.png"),
        AppIcon::Five => include_bytes!("../../assets/appicons/5.png"),
        AppIcon::Six => include_bytes!("../../assets/appicons/6.png"),
        AppIcon::Seven => include_bytes!("../../assets/appicons/7.png"),
        AppIcon::Eight => include_bytes!("../../assets/appicons/8.png"),
    };
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let image = image::imageops::resize(&image, size, size, image::imageops::FilterType::Lanczos3);
    let (width, height) = image.dimensions();
    Some((image.into_raw(), width, height))
}

pub fn change_streamer(
    current: &mut bool,
    previous: bool,
    apply: impl FnOnce(bool) -> bool,
) -> bool {
    if *current == previous || apply(*current) {
        true
    } else {
        *current = previous;
        false
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn failed_streamer_change_restores_confirmed_state() {
        for previous in [false, true] {
            let mut current = !previous;
            assert!(!super::change_streamer(&mut current, previous, |_| false));
            assert_eq!(current, previous);
            current = !previous;
            assert!(super::change_streamer(&mut current, previous, |_| true));
            assert_ne!(current, previous);
        }
    }
}
