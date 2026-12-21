//! Winamp 2 classic skins (.wsz). A skin is a zip of BMP sprite sheets; this module reads the
//! sheets and cuts single sprites out of them for the mini player.

use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui::RenderImage;
use image::{Frame, RgbaImage};

/// The skin that ships with the app, used until the user picks another one.
const DEFAULT: &[u8] = include_bytes!("../assets/mini/default.wsz");
/// Winamp's classic skin, which fills in what a user's skin leaves out. It is not part of the
/// project: without assets/mini/base.wsz the built-in skin fills in instead (see build.rs).
#[cfg(classic_base)]
const BASE: &[u8] = include_bytes!("../assets/mini/base.wsz");
#[cfg(not(classic_base))]
const BASE: &[u8] = DEFAULT;
/// The folder every skin the user adds is kept in, one `<name>.wsz` file each.
const LIBRARY: &str = "mini-skins";
/// A small text file holding the name of the skin in use. No file means the built-in skin.
const ACTIVE: &str = "mini-skin-active.txt";
/// The single skin file older versions kept, and the file that held its name. They are moved
/// into the library the first time the new version runs.
const SAVED: &str = "mini-skin.wsz";
const SAVED_NAME: &str = "mini-skin.txt";
/// How much bigger than the real thing the big preview in the settings is cut, so it stays sharp.
const PREVIEW_SCALE: u32 = 3;
/// The same for the small pictures in the list of saved skins. Smaller, so many skins stay light.
const THUMB_SCALE: u32 = 2;
const FILE_LIMIT: u64 = 24 * 1024 * 1024;
const SHEET_LIMIT: u64 = 8 * 1024 * 1024;

/// The sprite sheets the mini player and its equalizer and playlist windows draw from.
const SHEETS: [&str; 14] = [
    "main", "titlebar", "cbuttons", "shufrep", "posbar", "volume", "numbers", "text", "playpaus",
    "eqmain", "pledit", "eq_ex", "balance", "nums_ex",
];
const EXTRA: [&str; 1] = ["monoster"];

/// Winamp's own analyser colors, used when a skin has no viscolor.txt: the background, its
/// dots, sixteen bar colors from the top down, five for the oscilloscope and the peaks.
const VIS: [[u8; 3]; 24] = [
    [0, 0, 0], [24, 33, 41], [239, 49, 16], [206, 41, 16], [214, 90, 0], [214, 102, 0],
    [214, 115, 0], [198, 123, 8], [222, 165, 24], [214, 181, 33], [189, 222, 41],
    [148, 222, 33], [41, 206, 16], [50, 190, 16], [57, 181, 16], [49, 156, 8], [41, 148, 0],
    [24, 132, 8], [255, 255, 255], [214, 214, 222], [181, 189, 189], [160, 170, 175],
    [148, 156, 165], [150, 150, 150],
];

type Key = (&'static str, u32, u32, u32, u32, u32);

/// The playlist colors from the skin's pledit.txt, as red, green and blue.
#[derive(Clone, Copy)]
pub struct PlaylistColors {
    pub normal: [u8; 3],
    pub current: [u8; 3],
    pub background: [u8; 3],
    pub selected: [u8; 3],
}

impl Default for PlaylistColors {
    fn default() -> Self {
        // Winamp's own defaults, used when a skin has no pledit.txt.
        Self {
            normal: [0x00, 0xFF, 0x00],
            current: [0xFF, 0xFF, 0xFF],
            background: [0x00, 0x00, 0x00],
            selected: [0x00, 0x00, 0xFF],
        }
    }
}

pub struct Skin {
    sheets: HashMap<&'static str, RgbaImage>,
    cut: Mutex<HashMap<Key, Arc<RenderImage>>>,
    pub playlist: PlaylistColors,
    /// The analyser's colors, from viscolor.txt.
    pub vis: [[u8; 3]; 24],
    /// The windows' shapes from the skin's region.txt, for skins that are not rectangles.
    pub regions: Regions,
}

/// A window's shape: which of its pixels are the window at all. Whatever a skin's `region.txt`
/// leaves out is see-through, and clicks there go nowhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    /// The visible spans of each row, as `start..end`.
    rows: Vec<Vec<(u32, u32)>>,
}

impl Mask {
    /// The pixels inside any of the polygons, filled the even-odd way at the pixels' centres.
    pub fn from_polygons(width: u32, height: u32, polygons: &[Vec<(i32, i32)>]) -> Self {
        let mut rows = Vec::with_capacity(height as usize);
        for y in 0..height {
            let mut inside = vec![false; width as usize];
            let centre_y = y as f64 + 0.5;
            for polygon in polygons.iter().filter(|polygon| polygon.len() >= 3) {
                let mut crossings = Vec::new();
                for (index, &(x0, y0)) in polygon.iter().enumerate() {
                    let (x1, y1) = polygon[(index + 1) % polygon.len()];
                    let (x0, y0, x1, y1) =
                        (f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1));
                    if y0 == y1 || centre_y < y0.min(y1) || centre_y >= y0.max(y1) {
                        continue;
                    }
                    crossings.push(x0 + (centre_y - y0) * (x1 - x0) / (y1 - y0));
                }
                crossings.sort_by(|a, b| a.total_cmp(b));
                for pair in crossings.as_chunks::<2>().0 {
                    let start = ((pair[0] - 0.5).ceil().max(0.0)) as usize;
                    let end = ((pair[1] - 0.5).ceil().max(0.0) as usize).min(width as usize);
                    for pixel in &mut inside[start.min(end)..end] {
                        *pixel = true;
                    }
                }
            }
            let mut spans = Vec::new();
            let mut start = None;
            for (x, visible) in inside.iter().enumerate() {
                match (start, visible) {
                    (None, true) => start = Some(x as u32),
                    (Some(from), false) => {
                        spans.push((from, x as u32));
                        start = None;
                    }
                    _ => {}
                }
            }
            if let Some(from) = start {
                spans.push((from, width));
            }
            rows.push(spans);
        }
        Self { width, height, rows }
    }

    /// The visible stretches of one row, as `start..end` in skin pixels.
    pub fn spans(&self, y: u32) -> &[(u32, u32)] {
        self.rows.get(y as usize).map_or(&[], Vec::as_slice)
    }

    /// Whether the shape is the whole rectangle, so cutting it out is pointless.
    pub fn is_everything(&self) -> bool {
        self.rows.iter().all(|spans| spans == &[(0, self.width)])
    }
}

/// The shapes a skin gives its windows, by window. `None` is the whole rectangle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Regions {
    pub normal: Option<Mask>,
    pub shade: Option<Mask>,
    pub equalizer: Option<Mask>,
    pub equalizer_shade: Option<Mask>,
}

/// Reads `region.txt`: sections named for the windows, each with a `NumPoints` list of polygon
/// sizes and a `PointList` of coordinates. Skin tools were loose with it, so a polygon short of
/// points is dropped and a section that covers everything is treated as absent.
fn parse_regions(text: &str) -> Regions {
    let mut regions = Regions::default();
    let mut section = String::new();
    let mut num_points: Vec<usize> = Vec::new();
    let mut points: Vec<i32> = Vec::new();
    let mut finish = |section: &str, num_points: &[usize], points: &[i32]| {
        if num_points.is_empty() || points.is_empty() {
            return;
        }
        let (width, height, slot) = match section {
            "normal" => (275, 116, &mut regions.normal),
            "windowshade" => (275, 14, &mut regions.shade),
            "equalizer" => (275, 116, &mut regions.equalizer),
            "equalizerws" => (275, 14, &mut regions.equalizer_shade),
            _ => return,
        };
        let pairs: Vec<(i32, i32)> = points
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| (pair[0], pair[1]))
            .collect();
        let mut polygons = Vec::new();
        let mut at = 0;
        for count in num_points {
            let polygon: Vec<(i32, i32)> = pairs.iter().skip(at).take(*count).copied().collect();
            at += count;
            if polygon.len() == *count && *count >= 3 {
                polygons.push(polygon);
            }
        }
        let mask = Mask::from_polygons(width, height, &polygons);
        if !mask.is_everything() {
            *slot = Some(mask);
        }
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[') {
            finish(&section, &num_points, &points);
            section = name.trim_end_matches(']').trim().to_ascii_lowercase();
            num_points.clear();
            points.clear();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let numbers = value
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter_map(|field| field.trim().parse::<i32>().ok());
        match key.trim().to_ascii_lowercase().as_str() {
            "numpoints" => num_points.extend(numbers.map(|n| n.max(0) as usize)),
            "pointlist" => points.extend(numbers),
            _ => {}
        }
    }
    finish(&section, &num_points, &points);
    regions
}


fn parse_color(value: &str) -> Option<[u8; 3]> {
    let value = value.trim().trim_matches('"').trim_start_matches('#');
    let number = u32::from_str_radix(value.get(..6)?, 16).ok()?;
    Some([(number >> 16) as u8, (number >> 8) as u8, number as u8])
}

fn parse_playlist(text: &str) -> PlaylistColors {
    let mut colors = PlaylistColors::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(color) = parse_color(value) else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "normal" => colors.normal = color,
            "current" => colors.current = color,
            "normalbg" => colors.background = color,
            "selectedbg" => colors.selected = color,
            _ => {}
        }
    }
    colors
}

/// Each line of viscolor.txt is `r,g,b`, usually with a comment after it.
fn parse_vis(text: &str) -> [[u8; 3]; 24] {
    let mut colors = VIS;
    let lines = text.lines().filter_map(|line| {
        let mut numbers = line
            .split("//")
            .next()?
            .split(|c: char| !c.is_ascii_digit())
            .filter(|field| !field.is_empty())
            .map(|field| field.parse::<u8>().unwrap_or(u8::MAX));
        Some([numbers.next()?, numbers.next()?, numbers.next()?])
    });
    for (slot, color) in colors.iter_mut().zip(lines) {
        *slot = color;
    }
    colors
}

/// A rectangle of a sheet. Many skins ship sheets a few pixels short (a 4 pixel high position
/// bar, say), and Winamp draws what there is, so the part outside is left see-through. `None`
/// only when nothing of the rectangle is on the sheet.
fn crop(source: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> Option<RgbaImage> {
    if w == 0 || h == 0 || x >= source.width() || y >= source.height() {
        return None;
    }
    let (have_w, have_h) = (w.min(source.width() - x), h.min(source.height() - y));
    let part = image::imageops::crop_imm(source, x, y, have_w, have_h).to_image();
    if (have_w, have_h) == (w, h) {
        return Some(part);
    }
    let mut whole = RgbaImage::new(w, h);
    image::imageops::replace(&mut whole, &part, 0, 0);
    Some(whole)
}

/// How many bytes a BMP is short of what its header promises.
fn missing_bytes(data: &[u8]) -> Option<usize> {
    let word = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let (offset, width, height) = (word(10)?, word(18)?, (word(22)? as i32).unsigned_abs());
    let bits = u64::from(word(28)? & 0xFFFF);
    let row = (u64::from(width) * bits).div_ceil(32) * 4;
    let need = u64::from(offset).checked_add(row.checked_mul(u64::from(height))?)?;
    if need > SHEET_LIMIT {
        return None;
    }
    (need as usize).checked_sub(data.len()).filter(|n| *n > 0)
}

/// Decodes a sheet as forgivingly as Winamp does.
fn decode_sheet(mut data: Vec<u8>) -> Option<RgbaImage> {
    let bmp = |data: &[u8]| image::load_from_memory_with_format(data, image::ImageFormat::Bmp).ok();
    let decoded = bmp(&data)
        .or_else(|| {
            // Some skin tools cut the end off their BMPs.
            let missing = missing_bytes(&data)?;
            data.resize(data.len() + missing, 0);
            bmp(&data)
        })
        // Others saved a PNG or a JPEG and called it .bmp.
        .or_else(|| image::load_from_memory(&data).ok())?;
    let mut sheet = decoded.to_rgba8();
    // Winamp has no transparency inside a sheet.
    for pixel in sheet.pixels_mut() {
        pixel.0[3] = u8::MAX;
    }
    Some(sheet)
}

impl Skin {
    pub fn has(&self, sheet: &str) -> bool {
        self.sheets.contains_key(sheet)
    }

    /// The clock's digits. A skin may give them as nums_ex.bmp instead of numbers.bmp.
    pub fn digits(&self) -> &'static str {
        if self.has("nums_ex") { "nums_ex" } else { "numbers" }
    }

    /// One rectangle of a sheet as an image, or `None` when the skin lacks that sheet or the
    /// rectangle is wholly outside it.
    pub fn sprite(&self, sheet: &'static str, x: u32, y: u32, w: u32, h: u32) -> Option<Arc<RenderImage>> {
        self.sprite_at(sheet, x, y, w, h, 1)
    }

    /// Like `sprite`, but blown up by a whole number with nearest-neighbour sampling, so pixel
    /// art stays sharp when the mini player is drawn bigger.
    pub fn sprite_at(
        &self,
        sheet: &'static str,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        scale: u32,
    ) -> Option<Arc<RenderImage>> {
        let scale = scale.max(1);
        let key = (sheet, x, y, w, h, scale);
        if let Ok(cut) = self.cut.lock()
            && let Some(found) = cut.get(&key)
        {
            return Some(found.clone());
        }
        let source = self.sheets.get(sheet)?;
        let mut piece = crop(source, x, y, w, h)?;
        if scale > 1 {
            piece = image::imageops::resize(
                &piece,
                w * scale,
                h * scale,
                image::imageops::FilterType::Nearest,
            );
        }
        // GPUI wants BGRA.
        for pixel in piece.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let render = Arc::new(RenderImage::new(vec![Frame::new(piece)]));
        if let Ok(mut cut) = self.cut.lock() {
            cut.insert(key, render.clone());
        }
        Some(render)
    }
}

impl Skin {
    /// A picture of the mini player in this skin for the settings: the main window with its
    /// title bar, buttons, sliders and a clock, cut at `scale` times the skin's size.
    fn render_preview(&self, scale: u32) -> Option<Arc<RenderImage>> {
        let main = self.sheets.get("main")?;
        let mut canvas = image::imageops::crop_imm(main, 0, 0, 275, 116).to_image();
        let mut put = |sheet: &str, (x, y, w, h): (u32, u32, u32, u32), (at_x, at_y): (i64, i64)| {
            let Some(source) = self.sheets.get(sheet) else {
                return;
            };
            let Some(piece) = crop(source, x, y, w, h) else {
                return;
            };
            image::imageops::overlay(&mut canvas, &piece, at_x, at_y);
        };
        put("titlebar", (27, 0, 275, 14), (0, 0));
        put("posbar", (0, 0, 248, 10), (16, 72));
        put("posbar", (248, 0, 29, 10), (16, 72));
        put("volume", (0, 14 * 15, 68, 13), (107, 57));
        put("volume", (15, 422, 14, 11), (107 + 40, 58));
        for (x, source_x, width) in [(16, 0, 23), (39, 23, 23), (62, 46, 23), (85, 69, 23), (108, 92, 22)] {
            put("cbuttons", (source_x, 0, width, 18), (x, 88));
        }
        put("cbuttons", (114, 0, 22, 16), (136, 89));
        put("shufrep", (28, 0, 47, 15), (164, 89));
        put("shufrep", (0, 0, 28, 15), (210, 89));
        put("shufrep", (0, 61, 23, 12), (219, 58));
        put("shufrep", (23, 61, 23, 12), (242, 58));
        put("titlebar", (304, 0, 8, 43), (10, 22));
        put("monoster", (29, 12, 27, 12), (212, 41));
        put("monoster", (0, 0, 29, 12), (239, 41));
        let balance = if self.has("balance") { "balance" } else { "volume" };
        put(balance, (9, 0, 38, 13), (177, 57));
        put(balance, (15, 422, 14, 11), (189, 58));
        // The clock, showing 03:21.
        for (digit, x) in [(0, 48), (3, 60), (2, 78), (1, 90)] {
            put(self.digits(), (digit * 9, 0, 9, 13), (x, 26));
        }
        let mut piece = image::imageops::resize(
            &canvas,
            275 * scale,
            116 * scale,
            image::imageops::FilterType::Nearest,
        );
        // GPUI wants BGRA.
        for pixel in piece.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        Some(Arc::new(RenderImage::new(vec![Frame::new(piece)])))
    }
}

impl Skin {
    /// One pixel of a sheet (red, green, blue, alpha), for the equalizer graph colors.
    pub fn pixel(&self, sheet: &'static str, x: u32, y: u32) -> Option<[u8; 4]> {
        self.sheets.get(sheet)?.get_pixel_checked(x, y).map(|pixel| pixel.0)
    }
}

/// Reads a skin from the bytes of a .wsz file and gives it the base skin's sheets for the
/// ones it does not have, as Winamp does. Many skins only redraw the main
/// window, and without this their equalizer and playlist come up black.
pub fn load(bytes: &[u8]) -> Option<Skin> {
    let (mut skin, has_colors) = parse_archive(bytes)?;
    let missing: Vec<&'static str> = SHEETS
        .into_iter()
        .chain(EXTRA)
        .filter(|&sheet| {
            !skin.has(sheet)
                && match sheet {
                    // Optional: without them the volume and numbers sheets do the job.
                    "balance" | "nums_ex" => false,
                    // The rolled-up bar goes with the equalizer it was drawn for.
                    "eq_ex" => !skin.has("eqmain"),
                    _ => true,
                }
        })
        .collect();
    if !missing.is_empty() {
        let (mut base, _) = parse_archive(BASE).or_else(|| parse_archive(DEFAULT))?;
        // A borrowed playlist window wants its own colors, unless the skin names some.
        if !has_colors && missing.contains(&"pledit") {
            skin.playlist = base.playlist;
        }
        for sheet in missing {
            if let Some(image) = base.sheets.remove(sheet) {
                skin.sheets.insert(sheet, image);
            }
        }
    }
    Some(skin)
}

/// Reads only what the .wsz file itself holds, and whether it has a pledit.txt. Returns `None`
/// when it is not a usable classic skin (the main window sheet has to be there at the usual
/// size).
fn parse_archive(bytes: &[u8]) -> Option<(Skin, bool)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut sheets: HashMap<&'static str, RgbaImage> = HashMap::new();
    let mut playlist = PlaylistColors::default();
    let mut has_colors = false;
    let mut regions = Regions::default();
    let mut vis = VIS;
    for index in 0..zip.len() {
        let Ok(file) = zip.by_index(index) else {
            continue;
        };
        if file.is_dir() || file.size() > SHEET_LIMIT {
            continue;
        }
        // Skins keep their files in a folder or not, in any letter case.
        let name = file
            .name()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name == "pledit.txt" {
            let mut data = Vec::new();
            if file.take(SHEET_LIMIT).read_to_end(&mut data).is_ok() {
                playlist = parse_playlist(&String::from_utf8_lossy(&data));
                has_colors = true;
            }
            continue;
        }
        if name == "region.txt" {
            let mut data = Vec::new();
            if file.take(SHEET_LIMIT).read_to_end(&mut data).is_ok() {
                let text = String::from_utf8_lossy(&data);
                regions = parse_regions(text.strip_prefix('\u{feff}').unwrap_or(&text));
            }
            continue;
        }
        if name == "viscolor.txt" {
            let mut data = Vec::new();
            if file.take(SHEET_LIMIT).read_to_end(&mut data).is_ok() {
                vis = parse_vis(&String::from_utf8_lossy(&data));
            }
            continue;
        }
        let Some(stem) = name.strip_suffix(".bmp") else {
            continue;
        };
        let Some(sheet) = SHEETS.iter().chain(EXTRA.iter()).find(|wanted| **wanted == stem) else {
            continue;
        };
        if sheets.contains_key(sheet) {
            continue;
        }
        let mut data = Vec::new();
        if file.take(SHEET_LIMIT).read_to_end(&mut data).is_err() {
            continue;
        }
        if let Some(decoded) = decode_sheet(data) {
            sheets.insert(sheet, decoded);
        }
    }
    let main = sheets.get("main")?;
    if main.width() < 275 || main.height() < 116 {
        return None;
    }
    let skin = Skin {
        sheets,
        cut: Mutex::new(HashMap::new()),
        playlist,
        vis,
        regions,
    };
    Some((skin, has_colors))
}

/// The skins the user has added and which one is in use. Read from disk once and then kept
/// here, because the settings are drawn many times a second.
struct Library {
    /// Names of the saved skins (the file names without `.wsz`), in alphabetical order.
    names: Vec<String>,
    /// The skin in use. `None` is the built-in one.
    active: Option<String>,
}

static LIBRARY_STATE: Mutex<Option<Library>> = Mutex::new(None);

fn with_library<R>(f: impl FnOnce(&mut Library) -> R) -> R {
    let mut guard = LIBRARY_STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    f(guard.get_or_insert_with(scan))
}

fn library_dir() -> Option<PathBuf> {
    crate::storage::path(LIBRARY).ok()
}

fn skin_file(name: &str) -> Option<PathBuf> {
    Some(library_dir()?.join(format!("{name}.wsz")))
}

/// A file name made from what the user's skin file was called: no characters Windows refuses.
fn clean_name(label: &str) -> String {
    let name: String = label
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let name = name.trim().trim_end_matches('.').trim();
    if name.is_empty() { "Skin".to_string() } else { name.to_string() }
}

fn write_active(name: Option<&str>) {
    let Ok(path) = crate::storage::path(ACTIVE) else {
        return;
    };
    match name {
        Some(name) => {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, name);
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Moves the one skin older versions kept into the library, and makes it the one in use.
fn migrate_legacy() {
    let Ok(old) = crate::storage::path(SAVED) else {
        return;
    };
    if !old.exists() {
        return;
    }
    let label = crate::storage::path(SAVED_NAME)
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let base = if label.trim().is_empty() { "Custom skin".to_string() } else { clean_name(&label) };
    let Some(dir) = library_dir() else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut name = base.clone();
    let mut n = 1;
    while dir.join(format!("{name}.wsz")).exists() {
        n += 1;
        name = format!("{base} ({n})");
    }
    let target = dir.join(format!("{name}.wsz"));
    let moved = std::fs::rename(&old, &target).is_ok()
        || (std::fs::copy(&old, &target).is_ok() && std::fs::remove_file(&old).is_ok());
    if moved {
        write_active(Some(&name));
        if let Ok(path) = crate::storage::path(SAVED_NAME) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn scan() -> Library {
    migrate_legacy();
    let mut names = Vec::new();
    if let Some(dir) = library_dir()
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("wsz"))
                && let Some(stem) = path.file_stem()
            {
                names.push(stem.to_string_lossy().into_owned());
            }
        }
    }
    names.sort_by_key(|name| name.to_lowercase());
    let active = crate::storage::path(ACTIVE)
        .ok()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| text.trim().to_string())
        .filter(|name| names.contains(name));
    Library { names, active }
}

/// Loads one saved skin by name.
fn load_named(name: &str) -> Option<Arc<Skin>> {
    let path = skin_file(name)?;
    if std::fs::metadata(&path).ok()?.len() > FILE_LIMIT {
        return None;
    }
    load(&std::fs::read(path).ok()?).map(Arc::new)
}

/// The skin the user chose in the settings, or the built-in one.
pub fn current() -> Arc<Skin> {
    let active = with_library(|library| library.active.clone());
    active.and_then(|name| load_named(&name)).unwrap_or_else(default)
}

pub fn default() -> Arc<Skin> {
    Arc::new(load(DEFAULT).expect("the built-in skin is valid"))
}

/// The names of all the skins the user has added.
pub fn list() -> Vec<String> {
    with_library(|library| library.names.clone())
}

/// Checks a skin the user picked and, when it is usable, keeps a copy of it in the library so
/// it survives the original being moved, and starts using it. Skins already added stay.
/// Returns the name it is saved under and the loaded skin.
pub fn import(source: &Path) -> Option<(String, Arc<Skin>)> {
    if std::fs::metadata(source).ok()?.len() > FILE_LIMIT {
        return None;
    }
    let bytes = std::fs::read(source).ok()?;
    let skin = load(&bytes)?;
    let dir = library_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let base = clean_name(
        &source
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let name = with_library(|library| {
        let mut name = base.clone();
        let mut n = 1;
        loop {
            let path = dir.join(format!("{name}.wsz"));
            match std::fs::read(&path) {
                // The very same skin is already saved: use that one, do not save it twice.
                Ok(existing) if existing == bytes => break,
                // Another skin with the same file name: keep both.
                Ok(_) => {
                    n += 1;
                    if n > 999 {
                        return None;
                    }
                    name = format!("{base} ({n})");
                }
                Err(_) => {
                    let tmp = path.with_extension("wsz.tmp");
                    std::fs::write(&tmp, &bytes).ok()?;
                    std::fs::rename(&tmp, &path).ok()?;
                    break;
                }
            }
        }
        if !library.names.contains(&name) {
            library.names.push(name.clone());
            library.names.sort_by_key(|name| name.to_lowercase());
        }
        library.active = Some(name.clone());
        write_active(Some(&name));
        Some(name)
    })?;
    Some((name, Arc::new(skin)))
}

/// Starts using a skin that was added before. `None` when its file is gone or not usable.
pub fn select(name: &str) -> Option<Arc<Skin>> {
    let skin = load_named(name)?;
    with_library(|library| {
        if library.names.iter().any(|saved| saved == name) {
            library.active = Some(name.to_string());
            write_active(Some(name));
        }
    });
    Some(skin)
}

/// Goes back to the built-in skin. The skins the user added stay saved.
pub fn reset() {
    with_library(|library| {
        library.active = None;
        write_active(None);
    });
}

/// Deletes a saved skin. Returns whether it was the one in use, in which case the built-in skin
/// is in use now.
pub fn remove(name: &str) -> bool {
    if let Some(path) = skin_file(name) {
        let _ = std::fs::remove_file(path);
    }
    if let Ok(mut thumbs) = THUMBS.lock()
        && let Some(thumbs) = thumbs.as_mut()
    {
        thumbs.remove(name);
    }
    with_library(|library| {
        library.names.retain(|saved| saved != name);
        let was_active = library.active.as_deref() == Some(name);
        if was_active {
            library.active = None;
            write_active(None);
        }
        was_active
    })
}

pub fn has_custom() -> bool {
    with_library(|library| library.active.is_some())
}

/// The name of the skin the user chose (the file's name without `.wsz`), if there is one.
pub fn name() -> Option<String> {
    with_library(|library| library.active.clone())
}

/// What tells a changed skin file from the one before it.
type Stamp = Option<(u64, std::time::SystemTime)>;

fn stamp(name: Option<&str>) -> Stamp {
    let meta = std::fs::metadata(skin_file(name?)?).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// A picture of the skin in use, for the settings. It is cut once and kept until the chosen
/// skin changes, because the settings are drawn many times a second.
pub fn preview() -> Option<Arc<RenderImage>> {
    static CACHE: Mutex<Option<(Option<String>, Stamp, Arc<RenderImage>)>> = Mutex::new(None);
    let active = name();
    let key = stamp(active.as_deref());
    if let Ok(cache) = CACHE.lock()
        && let Some((seen_name, seen, image)) = cache.as_ref()
        && *seen_name == active
        && *seen == key
    {
        return Some(image.clone());
    }
    let image = current().render_preview(PREVIEW_SCALE)?;
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some((active, key, image.clone()));
    }
    Some(image)
}

type Thumbs = HashMap<String, (Stamp, Option<Arc<RenderImage>>)>;
static THUMBS: Mutex<Option<Thumbs>> = Mutex::new(None);

/// A small picture of a saved skin (or of the built-in one, for `None`) for the list in the
/// settings. Each is cut once and kept until its file changes. A skin that cannot be read is
/// remembered too, so it is not tried again every frame.
pub fn thumbnail(name: Option<&str>) -> Option<Arc<RenderImage>> {
    let key = name.unwrap_or_default().to_string();
    let seen = stamp(name);
    if let Ok(thumbs) = THUMBS.lock()
        && let Some(thumbs) = thumbs.as_ref()
        && let Some((cached, image)) = thumbs.get(&key)
        && *cached == seen
    {
        return image.clone();
    }
    let skin = match name {
        Some(name) => load_named(name),
        None => Some(default()),
    };
    let image = skin.and_then(|skin| skin.render_preview(THUMB_SCALE));
    if let Ok(mut thumbs) = THUMBS.lock() {
        thumbs
            .get_or_insert_with(HashMap::new)
            .insert(key, (seen, image.clone()));
    }
    image
}
