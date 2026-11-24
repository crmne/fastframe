//! The themes gpui-kit bundles, as it ships them: Ayu, Catppuccin, Gruvbox,
//! Solarized, Tokyo Night and the rest, each in its light and dark forms.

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

/// The themes of one theme file: a family such as Catppuccin, with its
/// light and dark (or several dark) themes.
#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    /// The family's name, as its file gives it (`Catppuccin`, `Tokyo Night`).
    pub name: String,
    /// Its themes, in the file's order.
    pub themes: Vec<Theme>,
}

impl Family {
    /// The family's theme for a dark (`true`) or light appearance, or its
    /// first theme when it has none in that appearance.
    #[must_use]
    pub fn for_dark(&self, dark: bool) -> Option<&Theme> {
        self.themes
            .iter()
            .find(|theme| theme.dark == dark)
            .or_else(|| self.themes.first())
    }
}

#[derive(serde::Deserialize)]
struct FileName {
    name: String,
}

/// The default family, then every bundled family, in file order.
#[must_use]
pub fn families() -> Vec<Family> {
    let mut families = vec![Family {
        name: "Default".to_owned(),
        themes: vec![Theme::light(), Theme::dark()],
    }];
    for (file, json) in FILES {
        let name = serde_json::from_str::<FileName>(json).map(|file| file.name);
        match (name, Theme::parse_file(json)) {
            (Ok(name), Ok(themes)) => families.push(Family { name, themes }),
            (Err(error), _) => log::warn!("bundled theme {file} does not parse: {error}"),
            (_, Err(error)) => log::warn!("bundled theme {file} does not parse: {error}"),
        }
    }
    families
}

/// The default light and dark themes, then every bundled theme, in file
/// order.
#[must_use]
pub fn themes() -> Vec<Theme> {
    families()
        .into_iter()
        .flat_map(|family| family.themes)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_theme_parses() {
        for (name, json) in FILES {
            let themes = Theme::parse_file(json).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(!themes.is_empty(), "{name} has themes");
        }
        assert!(themes().len() > 30);
        assert_eq!(families().len(), FILES.len() + 1);
    }

    #[test]
    fn a_family_picks_its_theme_by_appearance() {
        let families = families();
        let catppuccin = families
            .iter()
            .find(|family| family.name == "Catppuccin")
            .expect("bundled");
        assert!(catppuccin.for_dark(true).is_some_and(|theme| theme.dark));
        assert!(catppuccin.for_dark(false).is_some_and(|theme| !theme.dark));
    }

    #[test]
    fn theme_names_are_unique() {
        let themes = themes();
        let mut names: Vec<_> = themes.iter().map(|theme| theme.name.as_str()).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
