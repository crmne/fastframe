//! The bundled themes, unchanged from their theme files: Ayu, Catppuccin,
//! Gruvbox, Solarized, Tokyo Night and the rest, each in its light and dark
//! forms.

use std::sync::OnceLock;

use crate::Theme;

/// Every bundled theme file, by file name.
pub const FILES: &[(&str, &str)] = &[
    ("adventure.json", include_str!("../themes/adventure.json")),
    ("alduin.json", include_str!("../themes/alduin.json")),
    ("asciinema.json", include_str!("../themes/asciinema.json")),
    ("aurora.json", include_str!("../themes/aurora.json")),
    ("ayu.json", include_str!("../themes/ayu.json")),
    ("catppuccin.json", include_str!("../themes/catppuccin.json")),
    ("everforest.json", include_str!("../themes/everforest.json")),
    ("fahrenheit.json", include_str!("../themes/fahrenheit.json")),
    ("flexoki.json", include_str!("../themes/flexoki.json")),
    ("gruvbox.json", include_str!("../themes/gruvbox.json")),
    ("harper.json", include_str!("../themes/harper.json")),
    ("hybrid.json", include_str!("../themes/hybrid.json")),
    ("jellybeans.json", include_str!("../themes/jellybeans.json")),
    ("kibble.json", include_str!("../themes/kibble.json")),
    (
        "macos-classic.json",
        include_str!("../themes/macos-classic.json"),
    ),
    (
        "mellifluous.json",
        include_str!("../themes/mellifluous.json"),
    ),
    ("molokai.json", include_str!("../themes/molokai.json")),
    ("solarized.json", include_str!("../themes/solarized.json")),
    ("spaceduck.json", include_str!("../themes/spaceduck.json")),
    ("tokyonight.json", include_str!("../themes/tokyonight.json")),
    ("twilight.json", include_str!("../themes/twilight.json")),
];

/// The bundled theme file called `name` (`"catppuccin.json"`), for
/// reading its themes one by one with
/// [`Colors::from_json`](crate::Colors::from_json).
#[must_use]
pub fn file(name: &str) -> Option<&'static str> {
    FILES
        .iter()
        .find(|(file, _)| *file == name)
        .map(|(_, json)| *json)
}

/// Every bundled theme, one per file, in file order: each file's first
/// light and first dark theme ([`Theme::from_json`]). Parsed once, on the
/// first call.
#[must_use]
pub fn themes() -> &'static [Theme] {
    static THEMES: OnceLock<Vec<Theme>> = OnceLock::new();
    THEMES.get_or_init(|| {
        FILES
            .iter()
            .filter_map(|(file, json)| match Theme::from_json(json) {
                Ok(theme) => Some(theme),
                Err(error) => {
                    log::warn!("bundled theme {file} does not parse: {error}");
                    None
                }
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Colors;

    #[test]
    fn every_bundled_theme_parses() {
        for (name, json) in FILES {
            let colors = Colors::from_json(json).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(!colors.is_empty(), "{name} has themes");
        }
        assert_eq!(themes().len(), FILES.len());
    }

    #[test]
    fn a_theme_takes_its_files_light_and_dark() {
        let catppuccin = themes()
            .iter()
            .find(|theme| theme.name == "Catppuccin")
            .expect("bundled");
        assert_eq!(catppuccin.light.name, "Catppuccin Latte");
        assert_eq!(catppuccin.dark.name, "Catppuccin Frappe");
        assert!(file("catppuccin.json").is_some());
    }
}
