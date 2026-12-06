//! Named column layouts.

/// A named set of columns, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use = "give it to `ColumnPresets`"]
pub struct ColumnPreset {
    /// The preset's name.
    pub name: String,
    /// The keys of the columns it shows, in order.
    pub columns: Vec<String>,
}

impl ColumnPreset {
    /// A preset showing `columns` in that order.
    pub fn new(
        name: impl Into<String>,
        columns: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            name: name.into(),
            columns: columns.into_iter().map(Into::into).collect(),
        }
    }
}

/// Why a preset name was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetNameProblem {
    /// The name is blank.
    Empty,
    /// The name is longer than 32 characters.
    TooLong,
    /// Another preset has the name.
    Taken,
}

impl PresetNameProblem {
    /// A sentence saying what is wrong, to show under the name field.
    #[must_use]
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => "Name the preset first.",
            Self::TooLong => "Use 32 characters or fewer.",
            Self::Taken => "A preset already has this name.",
        }
    }
}

/// Named column layouts, as Solco's library offers: built-in presets
/// that ship with the app and ones the user saved, and which of them the
/// columns shown match.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColumnPresets {
    /// The presets the app ships.
    pub builtin: Vec<ColumnPreset>,
    /// The presets the user saved.
    pub saved: Vec<ColumnPreset>,
    /// The name of the preset chosen last.
    pub chosen: Option<String>,
}

impl ColumnPresets {
    /// The app's built-in presets.
    #[must_use]
    pub fn new(builtin: Vec<ColumnPreset>) -> Self {
        Self {
            builtin,
            ..Self::default()
        }
    }

    /// Every preset, built-in ones first.
    pub fn all(&self) -> impl Iterator<Item = &ColumnPreset> {
        self.builtin.iter().chain(&self.saved)
    }

    /// The preset named `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ColumnPreset> {
        self.all().find(|preset| preset.name == name)
    }

    /// The preset the columns shown match, preferring the one chosen last.
    #[must_use]
    pub fn matching(&self, shown: &[impl AsRef<str>]) -> Option<&ColumnPreset> {
        let matches = |preset: &&ColumnPreset| {
            preset.columns.len() == shown.len()
                && preset
                    .columns
                    .iter()
                    .zip(shown)
                    .all(|(a, b)| a == b.as_ref())
        };
        self.chosen
            .as_deref()
            .and_then(|name| self.get(name))
            .filter(matches)
            .or_else(|| self.all().find(matches))
    }

    /// Chooses the preset `name`, returning its columns to show.
    pub fn choose(&mut self, name: &str) -> Option<Vec<String>> {
        let columns = self.get(name)?.columns.clone();
        self.chosen = Some(name.to_owned());
        Some(columns)
    }

    /// What is wrong with `name` for a new preset, if anything.
    #[must_use]
    pub fn name_problem(&self, name: &str) -> Option<PresetNameProblem> {
        let name = name.trim();
        if name.is_empty() {
            Some(PresetNameProblem::Empty)
        } else if name.chars().count() > 32 {
            Some(PresetNameProblem::TooLong)
        } else if self
            .all()
            .any(|preset| preset.name.eq_ignore_ascii_case(name))
        {
            Some(PresetNameProblem::Taken)
        } else {
            None
        }
    }

    /// Saves `columns` as a new preset called `name` and chooses it.
    ///
    /// # Errors
    ///
    /// The problem with the name, if it is blank, too long or taken.
    pub fn save(
        &mut self,
        name: &str,
        columns: impl IntoIterator<Item = impl Into<String>>,
    ) -> Result<(), PresetNameProblem> {
        if let Some(problem) = self.name_problem(name) {
            return Err(problem);
        }
        let name = name.trim().to_owned();
        self.saved.push(ColumnPreset::new(name.clone(), columns));
        self.chosen = Some(name);
        Ok(())
    }

    /// Removes the saved preset `name`. Built-in presets stay.
    pub fn remove(&mut self, name: &str) {
        self.saved.retain(|preset| preset.name != name);
        if self.chosen.as_deref() == Some(name) {
            self.chosen = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_match_the_columns_shown() {
        let mut presets = ColumnPresets::new(vec![
            ColumnPreset::new("Basic", ["title", "artist"]),
            ColumnPreset::new("Details", ["title", "artist", "album"]),
        ]);
        assert_eq!(
            presets
                .matching(&["title", "artist"])
                .map(|p| p.name.as_str()),
            Some("Basic")
        );
        assert_eq!(presets.matching(&["artist", "title"]), None);
        assert_eq!(presets.name_problem("  "), Some(PresetNameProblem::Empty));
        assert_eq!(
            presets.name_problem("basic"),
            Some(PresetNameProblem::Taken)
        );
        assert_eq!(
            presets.name_problem(&"x".repeat(33)),
            Some(PresetNameProblem::TooLong)
        );
        assert!(presets.save("Mine", ["title"]).is_ok());
        assert_eq!(presets.chosen.as_deref(), Some("Mine"));
        assert_eq!(
            presets.choose("Basic"),
            Some(vec!["title".to_owned(), "artist".to_owned()])
        );
        presets.remove("Mine");
        assert!(presets.get("Mine").is_none());
    }
}
