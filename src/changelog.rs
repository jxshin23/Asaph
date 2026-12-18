//! Release notes that ship inside the app. `CHANGELOG.md` is embedded at build time, so the notes
//! for a version are there the first time that version runs: no network request, and nothing
//! has to be handed over by the older version that installed it.

const SOURCE: &str = include_str!("../CHANGELOG.md");

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Heading(String),
    Item(String),
    Text(String),
}

/// The notes written for `version`, if `CHANGELOG.md` has a section for it.
pub fn notes(version: &str) -> Option<Vec<Line>> {
    parse(SOURCE, version)
}

/// Whether `current` is a release the person has not seen notes for yet.
///
/// `seen` is the version recorded the last time they dismissed the window. It is missing for a
/// fresh install, which has nothing to announce, and for someone updating from a version that
/// predates this feature, who should get the window once. A settings file that already existed
/// when the app started tells those two apart.
pub fn is_upgrade(seen: Option<&str>, current: &str, first_run: bool) -> bool {
    match seen {
        None => !first_run,
        Some(seen) => match (crate::update::parse(seen), crate::update::parse(current)) {
            (Some(old), Some(new)) => new > old,
            _ => seen != current,
        },
    }
}

/// `## 2.4.3`, `## v2.4.3`, `## [2.4.3] - 2026-12-18` and `## 2.4.3 (2026-12-18)` all name 2.4.3.
fn version_of(heading: &str) -> &str {
    heading
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(['[', ']'])
        .trim_start_matches('v')
}

fn clean(text: &str) -> String {
    text.replace("**", "").replace('`', "")
}

fn parse(source: &str, version: &str) -> Option<Vec<Line>> {
    let mut lines = Vec::new();
    let mut inside = false;
    for raw in source.lines() {
        let line = raw.trim();
        if let Some(heading) = line.strip_prefix("## ") {
            if inside {
                break;
            }
            inside = version_of(heading) == version;
            continue;
        }
        if !inside || line.is_empty() {
            continue;
        }
        lines.push(if let Some(group) = line.strip_prefix("### ") {
            Line::Heading(clean(group))
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            Line::Item(clean(item))
        } else {
            Line::Text(clean(line))
        });
    }
    (!lines.is_empty()).then_some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Changelog\n\nIntro text.\n\n## Unreleased\n\n- Not yet.\n\n## [2.4.3] - 2026-12-18\n\n### New\n- **Fast** start `again`\n* Second item\n\nA closing note.\n\n## v2.4.2\n\n- Older.\n\n## 2.4.30\n\n- Not the same version.\n";

    #[test]
    fn reads_the_section_for_one_version() {
        assert_eq!(
            parse(SAMPLE, "2.4.3").unwrap(),
            vec![
                Line::Heading("New".into()),
                Line::Item("Fast start again".into()),
                Line::Item("Second item".into()),
                Line::Text("A closing note.".into()),
            ]
        );
    }

    #[test]
    fn accepts_a_v_prefix_and_stops_at_the_next_section() {
        assert_eq!(
            parse(SAMPLE, "2.4.2").unwrap(),
            vec![Line::Item("Older.".into())]
        );
    }

    #[test]
    fn does_not_confuse_similar_versions() {
        assert_eq!(
            parse(SAMPLE, "2.4.30").unwrap(),
            vec![Line::Item("Not the same version.".into())]
        );
        assert!(parse(SAMPLE, "2.4").is_none());
        assert!(parse(SAMPLE, "9.9.9").is_none());
    }

    #[test]
    fn an_empty_section_has_no_notes() {
        assert!(parse("## 1.0.0\n\n## 0.9.0\n- x\n", "1.0.0").is_none());
    }

    #[test]
    fn shows_notes_only_after_an_upgrade() {
        assert!(!is_upgrade(None, "2.4.3", true));
        assert!(is_upgrade(None, "2.4.3", false));
        assert!(is_upgrade(Some("2.4.2"), "2.4.3", false));
        assert!(is_upgrade(Some("2.4.9"), "2.5.0", false));
        assert!(!is_upgrade(Some("2.4.3"), "2.4.3", false));
        assert!(!is_upgrade(Some("2.5.0"), "2.4.3", false));
    }
}
