//! Sound categories: the color of each sound's group, and the two-letter badge
//! of each sound in the Visualizer. Both are data,
//! `assets/categories/categories.json`, read once when the application starts.
//! See the README in that folder for the format and the matching rules.
use std::sync::OnceLock;

use serde::Deserialize;

/// The runtime data folder of the categories.
pub const FOLDER: &str = "categories";
/// The categories file in that folder.
pub const FILE: &str = "categories.json";
const SCHEMA: u32 = 1;
/// The color of every group when the file is missing or does not load.
const NEUTRAL: [u8; 3] = [187, 179, 159];
/// The badge of a sound without any letters when the file does not load.
const TRACK_BADGE: [char; 2] = ['T', 'R'];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub color: [u8; 3],
    pub words: Vec<String>,
}

/// A Visualizer badge and the words that select it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    pub code: [char; 2],
    pub words: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badges {
    /// In order of preference.
    pub codes: Vec<Badge>,
    /// Broad groups, lowercase, with their badge: used when neither the group
    /// nor the sound's name selects a badge.
    pub groups: Vec<(String, [char; 2])>,
    /// The badge of a sound with no letters in its group or name.
    pub other: [char; 2],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categories {
    /// The color of a group without a category.
    pub other: [u8; 3],
    /// In order of preference.
    pub categories: Vec<Category>,
    pub badges: Badges,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileCategory {
    name: String,
    color: String,
    words: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileBadge {
    code: String,
    words: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileGroupBadge {
    group: String,
    code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileBadges {
    other: String,
    codes: Vec<FileBadge>,
    groups: Vec<FileGroupBadge>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema: u32,
    other: String,
    categories: Vec<FileCategory>,
    badges: FileBadges,
}

fn parse_color(text: &str) -> Result<[u8; 3], String> {
    let Some(digits) = text.strip_prefix('#') else {
        return Err(format!("The color {text} is not #RRGGBB."));
    };
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("The color {text} is not #RRGGBB."));
    }
    let rgb = u32::from_str_radix(digits, 16).unwrap_or(0);
    Ok([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8])
}

fn parse_code(text: &str) -> Result<[char; 2], String> {
    match text.chars().collect::<Vec<_>>()[..] {
        [first, second]
            if [first, second]
                .iter()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) =>
        {
            Ok([first, second])
        }
        _ => Err(format!(
            "The badge \"{text}\" is not two capital letters or digits."
        )),
    }
}

fn check_words(owner: &str, words: &[String]) -> Result<(), String> {
    if words.is_empty() {
        return Err(format!("{owner} has no words."));
    }
    match words
        .iter()
        .find(|word| word.is_empty() || !word.bytes().all(|b| b.is_ascii_lowercase()))
    {
        Some(word) => Err(format!(
            "The word \"{word}\" of {owner} is not small letters a to z."
        )),
        None => Ok(()),
    }
}

impl Default for Badges {
    /// No badge words: every sound shows the first letters of its group.
    fn default() -> Self {
        Self {
            codes: Vec::new(),
            groups: Vec::new(),
            other: TRACK_BADGE,
        }
    }
}

impl Default for Categories {
    /// No categories: every group has the neutral color.
    fn default() -> Self {
        Self {
            other: NEUTRAL,
            categories: Vec::new(),
            badges: Badges::default(),
        }
    }
}

impl Badge {
    fn parse(entry: FileBadge) -> Result<Self, String> {
        let code = parse_code(&entry.code)?;
        check_words(&format!("The badge {}", entry.code), &entry.words)?;
        Ok(Self {
            code,
            words: entry.words,
        })
    }
}

fn parse_group_badge(entry: FileGroupBadge) -> Result<(String, [char; 2]), String> {
    let group = entry.group.trim().to_ascii_lowercase();
    if group.is_empty() {
        return Err("A badge group is empty.".into());
    }
    Ok((group, parse_code(&entry.code)?))
}

fn parse_badge_codes(entries: Vec<FileBadge>) -> Result<Vec<Badge>, String> {
    let mut codes: Vec<Badge> = Vec::with_capacity(entries.len());
    for entry in entries {
        let label = entry.code.clone();
        let badge = Badge::parse(entry)?;
        if codes.iter().any(|known| known.code == badge.code) {
            return Err(format!("The badge {label} occurs more than once."));
        }
        codes.push(badge);
    }
    Ok(codes)
}

fn parse_badge_groups(entries: Vec<FileGroupBadge>) -> Result<Vec<(String, [char; 2])>, String> {
    let mut groups: Vec<(String, [char; 2])> = Vec::with_capacity(entries.len());
    for entry in entries {
        let label = entry.group.clone();
        let (group, code) = parse_group_badge(entry)?;
        if groups.iter().any(|(known, _)| *known == group) {
            return Err(format!("The badge group {label} occurs more than once."));
        }
        groups.push((group, code));
    }
    Ok(groups)
}

impl Badges {
    fn parse(file: FileBadges) -> Result<Self, String> {
        Ok(Self {
            codes: parse_badge_codes(file.codes)?,
            groups: parse_badge_groups(file.groups)?,
            other: parse_code(&file.other)?,
        })
    }

    fn code_of(&self, text: &str) -> Option<[char; 2]> {
        let words = text_words(text);
        self.codes
            .iter()
            .find(|badge| selects(&badge.words, &words))
            .map(|badge| badge.code)
    }

    /// The badge of a sound: the first badge whose word starts a word of its
    /// group, else of its name; else the badge of its broad group; else the
    /// first two letters or digits of its group or name.
    pub fn badge(&self, group: &str, name: &str) -> [char; 2] {
        let lower = group.trim().to_ascii_lowercase();
        self.code_of(group)
            .or_else(|| self.code_of(name))
            .or_else(|| {
                self.groups
                    .iter()
                    .find(|(known, _)| *known == lower)
                    .map(|&(_, code)| code)
            })
            .or_else(|| first_two(group))
            .or_else(|| first_two(name))
            .unwrap_or(self.other)
    }
}

impl Category {
    fn parse(entry: FileCategory) -> Result<Self, String> {
        let name = entry.name.trim();
        if name.is_empty() || name.chars().count() > 32 {
            return Err(format!(
                "The category name \"{name}\" is not 1 to 32 characters."
            ));
        }
        check_words(&format!("The category {name}"), &entry.words)?;
        let color = parse_color(&entry.color).map_err(|error| format!("{name}: {error}"))?;
        Ok(Self {
            name: name.to_owned(),
            color,
            words: entry.words,
        })
    }
}

fn parse_categories(entries: Vec<FileCategory>) -> Result<Vec<Category>, String> {
    let mut categories: Vec<Category> = Vec::with_capacity(entries.len());
    for entry in entries {
        let category = Category::parse(entry)?;
        if categories
            .iter()
            .any(|known| known.name.eq_ignore_ascii_case(&category.name))
        {
            return Err(format!(
                "The category {} occurs more than once.",
                category.name
            ));
        }
        categories.push(category);
    }
    Ok(categories)
}

impl Categories {
    /// Read a categories file's text. Any error rejects the whole file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if file.schema != SCHEMA {
            return Err(format!("The schema {} is not {SCHEMA}.", file.schema));
        }
        Ok(Self {
            other: parse_color(&file.other)?,
            categories: parse_categories(file.categories)?,
            badges: Badges::parse(file.badges)?,
        })
    }

    /// The categories of the application's own file, or none with the error.
    pub fn open_default() -> Result<Self, String> {
        let folder = crate::runtime_data::find(FOLDER).ok_or_else(|| {
            format!("Missing runtime folder assets/{FOLDER} beside the application.")
        })?;
        let path = folder.join(FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("Cannot read {}. {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("Cannot load {}. {e}", path.display()))
    }

    /// The first category with a word that starts a word of `group`.
    pub fn category(&self, group: &str) -> Option<&Category> {
        let words = text_words(group);
        self.categories
            .iter()
            .find(|category| selects(&category.words, &words))
    }

    /// The color of `group`: its category's, else the `other` color.
    pub fn color(&self, group: &str) -> [u8; 3] {
        self.category(group)
            .map_or(self.other, |category| category.color)
    }
}

/// The application's categories, read once. A file that does not load gives
/// none, and its error goes to the error output.
pub fn categories() -> &'static Categories {
    static LOADED: OnceLock<Categories> = OnceLock::new();
    LOADED.get_or_init(|| {
        Categories::open_default().unwrap_or_else(|error| {
            eprintln!("{error}");
            Categories::default()
        })
    })
}

/// Whether one of `keys` starts one of `words`, so "rim" selects "Rimshot"
/// and not "Primal".
fn selects(keys: &[String], words: &[String]) -> bool {
    keys.iter()
        .any(|key| words.iter().any(|word| word.starts_with(key.as_str())))
}

/// The words of a group or sound name, lowercase: split at every non-letter
/// and where a capital follows a small letter, so "GrandPiano" has "grand" and
/// "piano".
fn text_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut after_lower = false;
    for c in text.chars() {
        if !c.is_alphabetic() {
            words.extend((!word.is_empty()).then(|| std::mem::take(&mut word)));
            after_lower = false;
            continue;
        }
        if c.is_uppercase() && after_lower {
            words.push(std::mem::take(&mut word));
        }
        after_lower = c.is_lowercase();
        word.extend(c.to_lowercase());
    }
    words.extend((!word.is_empty()).then_some(word));
    words
}

/// The first two ASCII letters or digits of `text`, in capitals; one doubles.
fn first_two(text: &str) -> Option<[char; 2]> {
    let mut chars = text
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase());
    let first = chars.next()?;
    Some([first, chars.next().unwrap_or(first)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Categories {
        Categories::open_default().expect("The repository ships its categories.")
    }

    #[test]
    fn the_shipped_file_loads() {
        let categories = shipped();
        assert!(categories.categories.len() >= 8);
        assert!(categories.badges.codes.len() >= 10);
        assert_eq!(*super::categories(), categories);
    }

    #[test]
    fn sound_library_folders_find_their_category() {
        let categories = shipped();
        let name = |group| categories.category(group).map(|c| c.name.as_str());
        for (group, category) in [
            ("Drums", "Drum"),
            ("VEC3 Breakbeat Kicks", "Drum"),
            ("HiHat", "Drum"),
            ("Cymb", "Drum"),
            ("Drum Loops", "Drum"),
            ("Synth Bass", "Bass"),
            ("RC Chilled Electronica Basses", "Bass"),
            ("Sequences", "Sequence"),
            ("Step synth", "Sequence"),
            ("1 - Pads", "Sphere"),
            ("Atmospheres", "Sphere"),
            ("Wave", "Sphere"),
            ("Special Fx", "Effect"),
            ("5 - Rhythmic Foley", "Effect"),
            ("Xtra", "Effect"),
            ("Vocals", "Voice"),
            ("rap", "Voice"),
            ("GrandPiano", "Keys"),
            ("Guitar Solo", "Keys"),
            ("Woodwinds", "Orchestra"),
            ("Bassoon", "Orchestra"),
            ("Tonal Loops", "Loop"),
            ("Groove", "Loop"),
        ] {
            assert_eq!(name(group), Some(category), "{group}");
        }
        for group in ["Imported", "Drifting - 85 BPM A Min", "", "Primal"] {
            assert_eq!(name(group), None, "{group}");
            assert_eq!(categories.color(group), categories.other);
        }
    }

    #[test]
    fn badges_come_from_the_group_then_the_name_then_the_letters() {
        let badges = shipped().badges;
        for (group, name, code) in [
            ("Bass", "Sub", "BA"),
            ("Loop", "Rolling Bassline 1", "BA"),
            ("Wave", "Dream Lead.wav", "LD"),
            ("Sphere", "Nebula", "SP"),
            ("Sequence", "Arp", "SQ"),
            ("Loop", "Groove 01", "LP"),
            ("Wave", "Untitled", "WV"),
            ("Loop", "SubBass 4", "BA"),
            ("Loop", "Padded cell", "PD"),
            ("Strings", "Cello 3", "ST"),
            ("", "", "TR"),
        ] {
            let code: Vec<char> = code.chars().collect();
            assert_eq!(badges.badge(group, name)[..], code[..], "{group} {name}");
        }
        for drum in ["Rimshot 2", "hihat_03", "OpenHat", "Dry-Claps"] {
            assert_eq!(badges.badge("Loop", drum), ['D', 'R'], "{drum}");
        }
        // A badge word inside another word does not select it.
        for other in ["What a night", "Primal", "Sharp"] {
            assert_eq!(badges.badge("Loop", other), ['L', 'P'], "{other}");
        }
    }

    const NO_BADGES: &str = r#""badges": {"other": "TR", "codes": [], "groups": []}"#;

    #[test]
    fn categories_are_data_in_order_of_preference() {
        let text = r##"{"schema": 1, "other": "#000000", "categories": [
            {"name": "Tape", "color": "#102030", "words": ["tape"]},
            {"name": "Loop", "color": "#FFFFFF", "words": ["loop"]}],
            "badges": {"other": "ZZ", "codes": [
            {"code": "T1", "words": ["tape"]}, {"code": "LO", "words": ["loop"]}],
            "groups": [{"group": "Misc", "code": "MX"}]}}"##;
        let categories = Categories::parse(text).unwrap();
        assert_eq!(categories.color("Tape Loops"), [0x10, 0x20, 0x30]);
        assert_eq!(categories.color("Loops"), [255, 255, 255]);
        assert_eq!(categories.color("Drums"), [0, 0, 0]);
        let badges = &categories.badges;
        assert_eq!(badges.badge("Tape Loops", ""), ['T', '1']);
        assert_eq!(badges.badge("Drums", "Loop 4"), ['L', 'O']);
        assert_eq!(badges.badge(" misc ", "Hit"), ['M', 'X']);
        assert_eq!(badges.badge("Drums", ""), ['D', 'R']);
        assert_eq!(badges.badge("-", "!"), ['Z', 'Z']);
        let empty = Categories::parse(&format!(
            r##"{{"schema": 1, "other": "#000000", "categories": [], {NO_BADGES}}}"##
        ))
        .unwrap();
        assert_eq!(empty.badges.badge("Loop", "Kick"), ['L', 'O']);
        let fallback = Categories::default();
        assert_eq!(fallback.color("Drums"), NEUTRAL);
        assert_eq!(fallback.badges.badge("Drums", "Kick"), ['D', 'R']);
        assert_eq!(fallback.badges.badge("", "Kick"), ['K', 'I']);
        assert_eq!(fallback.badges.badge("", "---"), ['T', 'R']);
    }

    #[test]
    fn a_file_with_an_error_does_not_load() {
        let valid = |categories: &str, badges: &str| {
            format!(
                r##"{{"schema": 1, "other": "#000000", "categories": [{categories}], {badges}}}"##
            )
        };
        let category = |entry: &str| valid(entry, NO_BADGES);
        let badges = |codes: &str, groups: &str| {
            valid(
                "",
                &format!(
                    r#""badges": {{"other": "TR", "codes": [{codes}], "groups": [{groups}]}}"#
                ),
            )
        };
        for text in [
            category(r##"{"name": "A", "color": "#00000", "words": ["a"]}"##),
            category(r##"{"name": "A", "color": "#00000G", "words": ["a"]}"##),
            category(r##"{"name": "A", "color": "#000000", "words": []}"##),
            category(r##"{"name": "A", "color": "#000000", "words": ["Drum"]}"##),
            category(r##"{"name": " ", "color": "#000000", "words": ["a"]}"##),
            category(r##"{"name": "A", "color": "#000000", "words": ["a"], "icon": 1}"##),
            category(
                r##"{"name": "A", "color": "#000000", "words": ["a"]},
                {"name": "a", "color": "#000000", "words": ["b"]}"##,
            ),
            badges(r#"{"code": "D", "words": ["drum"]}"#, ""),
            badges(r#"{"code": "Dr", "words": ["drum"]}"#, ""),
            badges(r#"{"code": "DR", "words": []}"#, ""),
            badges(
                r#"{"code": "DR", "words": ["drum"]}, {"code": "DR", "words": ["kick"]}"#,
                "",
            ),
            badges(
                "",
                r#"{"group": "Loop", "code": "LP"}, {"group": "loop", "code": "LO"}"#,
            ),
            badges("", r#"{"group": " ", "code": "LP"}"#),
            badges("", r#"{"group": "Loop", "code": "LPX"}"#),
            valid("", r#""badges": {"other": "T", "codes": [], "groups": []}"#),
            valid("", r#""badges": {"codes": [], "groups": []}"#),
            r##"{"schema": 1, "other": "#000000", "categories": []}"##.into(),
            r##"{"schema": 2, "other": "#000000", "categories": []}"##.into(),
            r##"{"schema": 1, "other": "black", "categories": []}"##.into(),
        ] {
            assert!(Categories::parse(&text).is_err(), "{text}");
        }
        assert!(Categories::parse(&valid("", NO_BADGES)).is_ok());
    }
}
