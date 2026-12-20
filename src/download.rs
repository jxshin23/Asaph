//! Helpers for saving a track as an MP3 file: the suggested file name, the folder the
//! save dialog opens in, and an ID3v2.3 tag (title, artist, genre, year, link, cover art).

use std::path::{Path, PathBuf};

/// "Artist - Title.mp3", safe to use as a file name on Windows, macOS and Linux.
pub fn file_name(artist: &str, title: &str) -> String {
    let artist = artist.trim();
    let title = title.trim();
    let base = match (artist.is_empty(), title.is_empty()) {
        (true, true) => String::from("track"),
        (true, false) => title.to_owned(),
        (false, true) => artist.to_owned(),
        (false, false) => format!("{artist} - {title}"),
    };
    let mut clean: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => ' ',
            c => c,
        })
        .take(150)
        .collect();
    clean = clean.trim_matches(|c: char| c == '.' || c == '-' || c.is_whitespace()).to_owned();
    if clean.is_empty() {
        clean.push_str("track");
    }
    // Names Windows refuses (CON, NUL, ...) get a harmless prefix.
    let stem = clean.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        clean.insert(0, '_');
    }
    format!("{clean}.mp3")
}

/// "Artist - Title.png", the suggested name for a saved cover.
pub fn cover_file_name(artist: &str, title: &str) -> String {
    let name = file_name(artist, title);
    let stem = name.strip_suffix(".mp3").unwrap_or(&name);
    format!("{stem}.png")
}

/// Makes sure the chosen path ends in `.png`, whatever the save dialog returned.
pub fn with_png_extension(path: PathBuf) -> PathBuf {
    let has = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"));
    if has {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".png");
    PathBuf::from(name)
}

/// Makes sure the chosen path ends in `.mp3`, whatever the save dialog returned.
pub fn with_mp3_extension(path: PathBuf) -> PathBuf {
    let has = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp3"));
    if has {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".mp3");
    PathBuf::from(name)
}

/// The folder the save dialog opens in: Downloads, else the home folder, else here.
pub fn start_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    if let Some(home) = home {
        let downloads = home.join("Downloads");
        if Path::new(&downloads).is_dir() {
            return downloads;
        }
        if home.is_dir() {
            return home;
        }
    }
    PathBuf::from(".")
}

/// The type of picture an MP3 can carry, from its first bytes.
pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else {
        None
    }
}

fn frame(id: &[u8; 4], body: Vec<u8>, out: &mut Vec<u8>) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&body);
}

/// A text frame in UTF-16 with a byte order mark, so Cyrillic and other scripts survive.
fn text_frame(id: &[u8; 4], text: &str, out: &mut Vec<u8>) {
    if text.is_empty() {
        return;
    }
    let mut body = vec![1u8, 0xFF, 0xFE];
    for unit in text.encode_utf16() {
        body.extend_from_slice(&unit.to_le_bytes());
    }
    body.extend_from_slice(&[0, 0]);
    frame(id, body, out);
}

/// An ID3v2.3 tag to put in front of the audio. `year` and `link` may be empty.
pub fn id3_tag(
    title: &str,
    artist: &str,
    genre: &str,
    year: &str,
    link: &str,
    cover: Option<&[u8]>,
) -> Vec<u8> {
    let mut frames = Vec::new();
    text_frame(b"TIT2", title, &mut frames);
    text_frame(b"TPE1", artist, &mut frames);
    text_frame(b"TCON", genre, &mut frames);
    if year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()) {
        let mut body = vec![0u8];
        body.extend_from_slice(year.as_bytes());
        body.push(0);
        frame(b"TYER", body, &mut frames);
    }
    if link.is_ascii() && !link.is_empty() {
        frame(b"WOAS", link.as_bytes().to_vec(), &mut frames);
    }
    if let Some((cover, mime)) = cover.and_then(|cover| Some((cover, image_mime(cover)?))) {
        let mut body = vec![0u8];
        body.extend_from_slice(mime.as_bytes());
        body.push(0);
        body.push(3); // front cover
        body.push(0); // empty description
        body.extend_from_slice(cover);
        frame(b"APIC", body, &mut frames);
    }
    let size = frames.len() as u32;
    let mut tag = Vec::with_capacity(frames.len() + 10);
    tag.extend_from_slice(b"ID3");
    tag.extend_from_slice(&[3, 0, 0]);
    // The tag size is "synchsafe": 7 bits per byte.
    tag.extend_from_slice(&[
        ((size >> 21) & 0x7F) as u8,
        ((size >> 14) & 0x7F) as u8,
        ((size >> 7) & 0x7F) as u8,
        (size & 0x7F) as u8,
    ]);
    tag.extend_from_slice(&frames);
    tag
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_everywhere() {
        assert_eq!(file_name("ШИПЫ", "Bro ++ [prod. ketämiine]"), "ШИПЫ - Bro ++ [prod. ketämiine].mp3");
        assert_eq!(file_name("a/b", "c:d?"), "a_b - c_d_.mp3");
        assert_eq!(file_name("", ""), "track.mp3");
        assert_eq!(file_name("", "CON"), "_CON.mp3");
        assert_eq!(file_name("x", "..."), "x.mp3");
    }

    #[test]
    fn extension_is_added_once() {
        assert_eq!(with_mp3_extension("a/b".into()), PathBuf::from("a/b.mp3"));
        assert_eq!(with_mp3_extension("a/b.MP3".into()), PathBuf::from("a/b.MP3"));
        assert_eq!(with_mp3_extension("a/b.v2".into()), PathBuf::from("a/b.v2.mp3"));
    }

    #[test]
    fn tag_has_valid_header_and_cover() {
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];
        let tag = id3_tag("Привет", "ШИПЫ", "Hip-hop", "2024", "https://soundcloud.com/a/b", Some(&jpeg));
        assert_eq!(&tag[..5], b"ID3\x03\x00");
        let size = ((tag[6] as usize) << 21)
            | ((tag[7] as usize) << 14)
            | ((tag[8] as usize) << 7)
            | tag[9] as usize;
        assert_eq!(size, tag.len() - 10);
        assert!(tag[6..10].iter().all(|b| *b < 0x80));
        let find = |needle: &[u8]| tag.windows(needle.len()).any(|w| w == needle);
        assert!(find(b"TIT2") && find(b"TPE1") && find(b"TCON") && find(b"TYER") && find(b"WOAS"));
        assert!(find(b"APIC") && find(b"image/jpeg"));
        // Walk the frames: sizes must add up exactly.
        let mut at = 10;
        while at < tag.len() {
            let len = u32::from_be_bytes(tag[at + 4..at + 8].try_into().unwrap()) as usize;
            at += 10 + len;
        }
        assert_eq!(at, tag.len());
    }

    #[test]
    fn unknown_image_is_left_out() {
        let tag = id3_tag("t", "a", "", "", "", Some(b"GIF89a"));
        assert!(!tag.windows(4).any(|w| w == b"APIC"));
    }
}
