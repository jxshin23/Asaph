use std::sync::mpsc::Receiver;

use gpui::{Bounds, Pixels};

use crate::web::{self, Content, Control, Event};

use super::sign_in::spec;

const UPLOAD_URL: &str = "https://soundcloud.com/upload";

/// Plants the saved sign-in in the window before the page loads, so the upload page opens signed in,
/// and trims the page so only the upload form shows.
const SCRIPT: &str = r#"(()=>{const T=__TOKEN__;if(location.hostname.endsWith("soundcloud.com")&&T){document.cookie="oauth_token="+T+"; domain=.soundcloud.com; path=/; max-age=31536000; secure; samesite=lax"}const css="html,body{background:#121212!important}";const add=()=>{if(!document.documentElement||document.getElementById("sc-gpui-upload"))return;const s=document.createElement("style");s.id="sc-gpui-upload";s.textContent=css;(document.head||document.documentElement).appendChild(s)};add();document.addEventListener("DOMContentLoaded",add)})()"#;

fn script(token: Option<&str>) -> String {
    let value = match token {
        Some(token) if crate::api::valid_token(token) => format!("\"{token}\""),
        _ => "null".to_owned(),
    };
    SCRIPT.replace("__TOKEN__", &value)
}

fn nothing(_: &str) -> Option<String> {
    None
}

/// Opens SoundCloud's own upload page in an app window, signed in as the current account.
pub fn open(
    token: Option<&str>,
    parent: Bounds<Pixels>,
    scale: f32,
) -> (Control, Receiver<Event>) {
    web::open(spec(
        crate::i18n::tr("Upload to SoundCloud").into(),
        Content::Script {
            url: UPLOAD_URL,
            script: script(token),
            accept: nothing,
            keep: true,
        },
        parent,
        scale,
        (1000., 760.),
    ))
}

#[cfg(test)]
mod tests {
    use super::script;

    #[test]
    fn token_is_only_planted_when_valid() {
        assert!(script(Some("abc-DEF_123.xyz")).contains("\"abc-DEF_123.xyz\""));
        assert!(script(Some("bad token\"; alert(1)")).contains("const T=null;"));
        assert!(script(None).contains("const T=null;"));
    }
}
