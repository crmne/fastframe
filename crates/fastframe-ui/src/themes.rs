//! Themes: an app's colours, light and dark, apart from its look. See
//! [`Theme`].

use std::sync::OnceLock;

use egui::Color32;

use crate::Colors;
use crate::theme::Fill;

/// Why a theme file's text gave no theme.
#[derive(Debug)]
#[non_exhaustive]
pub enum ThemeError {
    /// The text is not a theme file in the bundled themes' JSON format.
    Json(serde_json::Error),
    /// The file holds no light or dark theme.
    Empty {
        /// The name the file gives itself.
        name: String,
    },
}

impl std::fmt::Display for ThemeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(error) => write!(f, "not a theme file: {error}"),
            Self::Empty { name } => write!(f, "{name} holds no theme"),
        }
    }
}

impl std::error::Error for ThemeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::Empty { .. } => None,
        }
    }
}

impl From<serde_json::Error> for ThemeError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// An app's colours, in a light and a dark appearance: what a look is
/// drawn in.
///
/// A [`Look`](crate::Look) decides shape (its styles, corners, sizes, type
/// scale, motion and depth) and a [`Theme`] decides colour, so any look
/// takes any theme. Every look comes with a theme of its own, which it
/// draws in until another is set:
///
/// ```
/// use fastframe_ui::{Look, Theme};
///
/// # let ctx = egui::Context::default();
/// // fastframe's look in its own theme...
/// fastframe_ui::set_look(&ctx, Look::fastframe());
/// assert_eq!(fastframe_ui::look(&ctx).theme().name, "fastframe");
///
/// // ...in Catppuccin, chosen with the look...
/// fastframe_ui::set_look(&ctx, Look::fastframe().with_theme(Theme::named("Catppuccin").unwrap()));
///
/// // ...or later, keeping the look.
/// fastframe_ui::set_theme(&ctx, Theme::blue());
/// assert_eq!(fastframe_ui::look(&ctx).name(), "fastframe");
/// assert_eq!(fastframe_ui::look(&ctx).theme().name, "Blue");
/// ```
///
/// A theme is resolved into the [`Tokens`](crate::Tokens) components read
/// once, when it is set, so it costs nothing per frame.
///
/// The built-in themes ([`built_in`](Self::built_in)) are each look's own
/// ([`fastframe`](Self::fastframe), [`neutral`](Self::neutral) for shadcn,
/// [`signal`](Self::signal), [`studio`](Self::studio)), then shadcn/ui's
/// colour themes on its neutral greys ([`orange`](Self::orange),
/// [`blue`](Self::blue), [`green`](Self::green), [`violet`](Self::violet),
/// [`rose`](Self::rose), [`cyan`](Self::cyan)), then the colours Signal had
/// before its default turned neutral
/// ([`signal_orange`](Self::signal_orange)). The bundled themes in
/// [`presets`](crate::presets) (see NOTICE) come after them in a switcher,
/// and any theme file in their JSON format loads with
/// [`from_json`](Self::from_json).
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// The theme's name, as a switcher shows it.
    pub name: String,
    /// The colours in a light appearance.
    pub light: Colors,
    /// The colours in a dark appearance.
    pub dark: Colors,
}

impl Theme {
    /// A theme of these colours.
    ///
    /// ```
    /// use fastframe_ui::{Colors, Theme};
    ///
    /// // Catppuccin with Mocha, not the file's first dark theme, Frappé.
    /// let json = fastframe_ui::presets::file("catppuccin.json").unwrap();
    /// let colors = Colors::from_json(json).unwrap();
    /// let named = |name: &str| colors.iter().find(|c| c.name == name).unwrap().clone();
    /// let mocha = Theme::new(
    ///     "Catppuccin Mocha",
    ///     named("Catppuccin Latte"),
    ///     named("Catppuccin Mocha"),
    /// );
    /// assert!(mocha.dark.dark);
    /// ```
    #[must_use]
    pub fn new(name: impl Into<String>, light: Colors, dark: Colors) -> Self {
        Self {
            name: name.into(),
            light,
            dark,
        }
    }

    /// A theme drawn in `colors` in both appearances, for an app whose
    /// palette is a setting of its own rather than the system's light or
    /// dark, as a theme file with one appearance is.
    ///
    /// ```
    /// use fastframe_ui::Theme;
    ///
    /// // The app's dark palette, whichever appearance the system is in.
    /// let colors = Theme::neutral().dark;
    /// let theme = Theme::uniform("Midnight", colors.clone());
    /// assert_eq!(theme.colors(false), &colors);
    /// assert_eq!(theme.colors(true), &colors);
    /// ```
    #[must_use]
    pub fn uniform(name: impl Into<String>, colors: Colors) -> Self {
        Self {
            name: name.into(),
            light: colors.clone(),
            dark: colors,
        }
    }

    /// The colours for a dark (`true`) or light appearance.
    #[must_use]
    pub fn colors(&self, dark: bool) -> &Colors {
        if dark { &self.dark } else { &self.light }
    }

    /// The theme in the text of a theme file in the bundled themes' JSON
    /// format, named as the file names itself: its first light and first
    /// dark theme. A file with only one appearance uses it for both.
    ///
    /// # Errors
    ///
    /// [`ThemeError::Json`] when the text is not a theme file, and
    /// [`ThemeError::Empty`] when it holds no theme.
    pub fn from_json(json: &str) -> Result<Self, ThemeError> {
        #[derive(serde::Deserialize)]
        struct Named {
            name: String,
        }
        let name = serde_json::from_str::<Named>(json)?.name;
        let colors = Colors::from_json(json)?;
        let first = |dark: bool| colors.iter().find(|colors| colors.dark == dark);
        let (light, dark) = match (first(false), first(true)) {
            (Some(light), Some(dark)) => (light.clone(), dark.clone()),
            (Some(only), None) | (None, Some(only)) => (only.clone(), only.clone()),
            (None, None) => return Err(ThemeError::Empty { name }),
        };
        Ok(Self::new(name, light, dark))
    }

    /// The built-in theme or bundled preset called `name`, ignoring case,
    /// spaces and dashes (`"signal-orange"` finds "Signal orange"), as the
    /// gallery's `?theme=` names one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let wanted = slug(name);
        // Studio's colours were once a second theme of this name; a choice
        // saved then still finds them.
        if wanted == "studio-cyan" {
            return Some(Self::studio());
        }
        Self::built_in()
            .into_iter()
            .chain(crate::presets::themes().iter().cloned())
            .find(|theme| slug(&theme.name) == wanted)
    }

    /// Every built-in theme, as a switcher lists them: each look's own,
    /// shadcn/ui's colour themes, then Signal's and Studio's colours. A
    /// switcher lists the bundled [`presets::themes`](crate::presets::themes)
    /// after them.
    #[must_use]
    pub fn built_in() -> [Self; 11] {
        [
            Self::fastframe(),
            Self::neutral(),
            Self::signal(),
            Self::studio(),
            Self::orange(),
            Self::blue(),
            Self::green(),
            Self::violet(),
            Self::rose(),
            Self::cyan(),
            Self::signal_orange(),
        ]
    }

    /// fastframe, the fastframe look's own: stone greys in light and
    /// graphite in dark, ink as the primary, and the logo's orange only on
    /// the focus ring, the caret and selected text, where someone is
    /// working.
    #[must_use]
    pub fn fastframe() -> Self {
        cached(&FASTFRAME, || {
            let file = load(include_str!("../themes/fastframe.json"));
            let orange = Self::orange();
            let mut theme = file.with_accent_of(&Self::neutral()).named_as("fastframe");
            for (colors, theirs) in [
                (&mut theme.light, &orange.light),
                (&mut theme.dark, &orange.dark),
            ] {
                colors.ring = theirs.ring;
                colors.caret = theirs.caret;
                colors.selection = theirs.selection;
            }
            theme
        })
    }

    /// Neutral, the shadcn look's own: shadcn/ui's neutral theme as the
    /// bundled theme file has it, ink as the primary (near-black in light,
    /// near-white in dark) and blue selections, with a focus ring dark
    /// enough to stand 3:1 off the page.
    #[must_use]
    pub fn neutral() -> Self {
        cached(&NEUTRAL, || {
            let file = load(crate::theme::NEUTRAL_THEMES);
            // Its own accent again: the file's dark sidebar primary is a
            // shade off its primary, which no component draws.
            let own = file.clone();
            file.with_accent_of(&own)
        })
    }

    /// Signal, the Signal look's own: its warm greys with ink as the
    /// primary, so its lit keys glow in ink.
    #[must_use]
    pub fn signal() -> Self {
        cached(&SIGNAL, || {
            Self::signal_orange()
                .with_accent_of(&Self::neutral())
                .named_as("Signal")
        })
    }

    /// Signal orange: Signal's greys with its hot orange (`#ff5f1a`) as the
    /// primary, the Signal look's colours until its default turned neutral.
    /// Its light focus ring stands only 2.7:1 off the page.
    #[must_use]
    pub fn signal_orange() -> Self {
        cached(&SIGNAL_ORANGE, || {
            load(include_str!("../themes/signal.json")).named_as("Signal orange")
        })
    }

    /// Studio, the Studio look's own: its cool greys with its signal cyan
    /// as the primary, so what is on, chosen or focused shows in colour.
    #[must_use]
    pub fn studio() -> Self {
        cached(&STUDIO, || {
            load(include_str!("../themes/studio.json")).named_as("Studio")
        })
    }

    /// Studio's colours under the name of the second theme they once were.
    #[deprecated(note = "the same colours as `Theme::studio`; use that")]
    #[must_use]
    pub fn studio_cyan() -> Self {
        Self::studio()
    }

    /// Orange: fastframe's logo, the two ends of its tile's gradient, on
    /// the neutral greys. The light fill is a shade under the logo's
    /// `#d9412b`, so white on it reads at 4.8:1.
    #[must_use]
    pub fn orange() -> Self {
        Self::accent(
            "Orange",
            Accent {
                fill: [0xcf3e28, 0xc93a24, 0xb8361f],
                on: 0xffffff,
                link: [0xc93a24, 0xb8361f, 0xb8361f],
                highlight: 0xc93a24,
                chart: [0xf8b49a, 0xf4683a, 0xd9412b, 0xb8361f, 0x7f2416],
            },
            Accent {
                fill: [0xf4683a, 0xf7835c, 0xe85a30],
                on: 0x2a1006,
                link: [0xf4683a, 0xf7835c, 0xd9412b],
                highlight: 0xf7835c,
                chart: [0xffd0bd, 0xf7835c, 0xf4683a, 0xd9412b, 0xa8321e],
            },
        )
    }

    /// Blue: Tailwind's blue, 600 in light and 400 in dark, on the
    /// neutral greys.
    #[must_use]
    pub fn blue() -> Self {
        Self::accent(
            "Blue",
            Accent {
                fill: [0x2563eb, 0x1d4ed8, 0x1e40af],
                on: 0xffffff,
                link: [0x1d4ed8, 0x1e40af, 0x1e40af],
                highlight: 0x1d4ed8,
                chart: [0x93c5fd, 0x3b82f6, 0x2563eb, 0x1d4ed8, 0x1e3a8a],
            },
            Accent {
                fill: [0x60a5fa, 0x93c5fd, 0x3b82f6],
                on: 0x0b1a33,
                link: [0x60a5fa, 0x93c5fd, 0x3b82f6],
                highlight: 0x93c5fd,
                chart: [0xbfdbfe, 0x93c5fd, 0x60a5fa, 0x3b82f6, 0x1d4ed8],
            },
        )
    }

    /// Green: Tailwind's green, 700 in light (600 carries white at only
    /// 3.3:1) and 400 in dark, on the neutral greys.
    #[must_use]
    pub fn green() -> Self {
        Self::accent(
            "Green",
            Accent {
                fill: [0x15803d, 0x166534, 0x14532d],
                on: 0xffffff,
                link: [0x166534, 0x14532d, 0x14532d],
                highlight: 0x166534,
                chart: [0x86efac, 0x22c55e, 0x15803d, 0x166534, 0x14532d],
            },
            Accent {
                fill: [0x4ade80, 0x86efac, 0x22c55e],
                on: 0x052e16,
                link: [0x4ade80, 0x86efac, 0x22c55e],
                highlight: 0x86efac,
                chart: [0xbbf7d0, 0x86efac, 0x4ade80, 0x22c55e, 0x15803d],
            },
        )
    }

    /// Violet: Tailwind's violet, 600 in light and 400 in dark, on the
    /// neutral greys.
    #[must_use]
    pub fn violet() -> Self {
        Self::accent(
            "Violet",
            Accent {
                fill: [0x7c3aed, 0x6d28d9, 0x5b21b6],
                on: 0xffffff,
                link: [0x6d28d9, 0x5b21b6, 0x5b21b6],
                highlight: 0x6d28d9,
                chart: [0xc4b5fd, 0x8b5cf6, 0x7c3aed, 0x6d28d9, 0x4c1d95],
            },
            Accent {
                fill: [0xa78bfa, 0xc4b5fd, 0x9876f8],
                on: 0x1e0b47,
                link: [0xa78bfa, 0xc4b5fd, 0x8b5cf6],
                highlight: 0xc4b5fd,
                chart: [0xddd6fe, 0xc4b5fd, 0xa78bfa, 0x8b5cf6, 0x6d28d9],
            },
        )
    }

    /// Rose: Tailwind's rose, 600 (a shade deeper, `#d91a45`, so its text
    /// reads on an alert's wash) in light and 400 in dark, on the neutral
    /// greys. Close to the danger colour of most themes, so a destructive
    /// action is better told apart by its words and placement than by
    /// colour alone.
    #[must_use]
    pub fn rose() -> Self {
        Self::accent(
            "Rose",
            Accent {
                fill: [0xd91a45, 0xbe123c, 0x9f1239],
                on: 0xffffff,
                link: [0xbe123c, 0x9f1239, 0x9f1239],
                highlight: 0xbe123c,
                chart: [0xfda4af, 0xf43f5e, 0xe11d48, 0xbe123c, 0x881337],
            },
            Accent {
                fill: [0xfb7185, 0xfda4af, 0xf43f5e],
                on: 0x3b0412,
                link: [0xfb7185, 0xfda4af, 0xf43f5e],
                highlight: 0xfda4af,
                chart: [0xfecdd3, 0xfda4af, 0xfb7185, 0xf43f5e, 0xbe123c],
            },
        )
    }

    /// Cyan: Studio's signal cyan (`#07739a` in light, `#3ab7da` in dark)
    /// on the neutral greys.
    #[must_use]
    pub fn cyan() -> Self {
        Self::neutral()
            .with_accent_of(&Self::studio())
            .named_as("Cyan")
    }

    /// The neutral greys with `light` and `dark` carrying the accent:
    /// ring, caret, bars and edges are the fill, the selection a 30 % wash
    /// of it and selected rows a 12 % (light) or 15 % (dark) one.
    fn accent(name: &str, light: Accent, dark: Accent) -> Self {
        let mut theme = Self::neutral().named_as(name);
        light.colors(0x1f).apply(&mut theme.light);
        dark.colors(0x26).apply(&mut theme.dark);
        theme
    }

    /// This theme called `name`, its appearances `name Light` and
    /// `name Dark`.
    fn named_as(mut self, name: &str) -> Self {
        self.name = name.to_owned();
        self.light.name = format!("{name} Light");
        self.dark.name = format!("{name} Dark");
        self
    }

    /// This theme with `other`'s accent colours (see [`AccentColors`]),
    /// its own greys and state colours kept.
    fn with_accent_of(mut self, other: &Self) -> Self {
        AccentColors::of(&other.light).apply(&mut self.light);
        AccentColors::of(&other.dark).apply(&mut self.dark);
        self
    }
}

static FASTFRAME: OnceLock<Theme> = OnceLock::new();
static NEUTRAL: OnceLock<Theme> = OnceLock::new();
static SIGNAL: OnceLock<Theme> = OnceLock::new();
static SIGNAL_ORANGE: OnceLock<Theme> = OnceLock::new();
static STUDIO: OnceLock<Theme> = OnceLock::new();

/// The theme in `cell`, built once.
fn cached(cell: &'static OnceLock<Theme>, build: impl FnOnce() -> Theme) -> Theme {
    cell.get_or_init(build).clone()
}

/// A bundled theme file's theme.
fn load(json: &str) -> Theme {
    Theme::from_json(json).unwrap_or_else(|error| panic!("a bundled theme parses: {error}"))
}

/// A name as [`Theme::named`] compares it: lower case, words joined by
/// dashes (`signal-orange`).
fn slug(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

/// The colours that carry a theme's accent in one appearance: what the
/// built-in colour themes differ in, set over a theme's greys.
#[derive(Clone, Copy)]
struct AccentColors {
    primary: Fill,
    ring: Color32,
    caret: Color32,
    selection: Color32,
    link: Color32,
    link_hover: Color32,
    link_active: Color32,
    highlight: Color32,
    wash: Color32,
    wash_border: Color32,
    progress_bar: Color32,
    slider_bar: Color32,
    chart: [Color32; 5],
}

impl AccentColors {
    /// The accent colours `colors` draws with now.
    fn of(colors: &Colors) -> Self {
        Self {
            primary: colors.primary,
            ring: colors.ring,
            caret: colors.caret,
            selection: colors.selection,
            link: colors.link.rest,
            link_hover: colors.link.hover,
            link_active: colors.link.active,
            highlight: colors.list.highlight_foreground,
            wash: colors.list.active,
            wash_border: colors.list.active_border,
            progress_bar: colors.controls.progress_bar,
            slider_bar: colors.controls.slider_bar,
            chart: colors.chart.series,
        }
    }

    /// Sets these colours on `colors`, leaving its greys and state colours
    /// alone.
    fn apply(&self, colors: &mut Colors) {
        colors.primary = self.primary;
        colors.button.primary = self.primary;
        colors.sidebar.primary = self.primary.background;
        colors.sidebar.primary_foreground = self.primary.foreground;
        colors.ring = self.ring;
        colors.caret = self.caret;
        colors.selection = self.selection;
        colors.link.rest = self.link;
        colors.link.hover = self.link_hover;
        colors.link.active = self.link_active;
        colors.list.highlight_foreground = self.highlight;
        colors.list.active = self.wash;
        colors.table.active = self.wash;
        colors.list.active_border = self.wash_border;
        colors.table.active_border = self.wash_border;
        colors.controls.progress_bar = self.progress_bar;
        colors.controls.slider_bar = self.slider_bar;
        colors.chart.series = self.chart;
    }
}

/// A colour theme's accent in one appearance, as hex.
struct Accent {
    /// The fill at rest, under the pointer and pressed.
    fill: [u32; 3],
    /// Text on the fill.
    on: u32,
    /// Links at rest, under the pointer and pressed.
    link: [u32; 3],
    highlight: u32,
    chart: [u32; 5],
}

impl Accent {
    fn colors(&self, wash: u8) -> AccentColors {
        let [fill, hover, active] = self.fill.map(rgb);
        let [link, link_hover, link_active] = self.link.map(rgb);
        AccentColors {
            primary: Fill {
                background: fill,
                hover,
                active,
                foreground: rgb(self.on),
            },
            ring: fill,
            caret: fill,
            selection: rgba(self.fill[0], 0x4d),
            link,
            link_hover,
            link_active,
            highlight: rgb(self.highlight),
            wash: rgba(self.fill[0], wash),
            wash_border: fill,
            progress_bar: fill,
            slider_bar: fill,
            chart: self.chart.map(rgb),
        }
    }
}

fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// `hex` at `alpha`, as a theme file's `#rrggbbaa` reads.
fn rgba(hex: u32, alpha: u8) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

#[cfg(test)]
#[path = "themes/contrast_allowlist.rs"]
mod contrast_allowlist;

#[cfg(test)]
mod tests {
    use super::*;

    use super::contrast_allowlist::PRESET_ALLOWLIST;

    /// The built-in themes kept as their looks' colours were, which may
    /// stay under a floor as the presets do.
    const OLD_THEMES: [&str; 2] = ["Signal orange", "Studio cyan"];

    /// ZapFast and Spotifast pick their palette themselves: a theme of one
    /// palette draws it whichever appearance the system is in.
    #[test]
    fn a_uniform_theme_draws_its_one_palette_in_both_appearances() {
        let colors = Theme::blue().dark;
        let theme = Theme::uniform("Mine", colors.clone());
        assert_eq!(theme, Theme::new("Mine", colors.clone(), colors.clone()));
        let look = crate::Look::fastframe().with_theme(theme);
        assert_eq!(look.tokens(false).colors, look.tokens(true).colors);
        assert_eq!(look.tokens(false).primary, colors.primary);
    }

    /// Every theme a switcher lists: the built-in ones, then the presets.
    fn all() -> Vec<Theme> {
        Theme::built_in()
            .into_iter()
            .chain(crate::presets::themes().iter().cloned())
            .collect()
    }

    #[test]
    fn every_theme_reads() {
        use std::fmt::Write as _;

        let built_in: Vec<String> = Theme::built_in()
            .iter()
            .flat_map(|theme| [theme.light.name.clone(), theme.dark.name.clone()])
            .collect();
        let mut report = String::new();
        let mut failures = Vec::new();
        let mut seen = Vec::new();
        for theme in all() {
            for colors in [&theme.light, &theme.dark] {
                if seen.contains(&colors.name) {
                    continue;
                }
                seen.push(colors.name.clone());
                for issue in colors.contrast_issues() {
                    let _ = writeln!(report, "{}: {issue}", colors.name);
                    let allowed = PRESET_ALLOWLIST
                        .iter()
                        .find(|(name, pair, _)| *name == colors.name && *pair == issue.pair);
                    match allowed {
                        Some((_, _, ratio)) if issue.ratio + 0.01 >= *ratio => {}
                        _ => failures.push(format!("{}: {issue}", colors.name)),
                    }
                }
            }
        }
        for (name, pair, ratio) in PRESET_ALLOWLIST {
            let old = OLD_THEMES.iter().any(|old| name.starts_with(old));
            assert!(
                old || !built_in.iter().any(|built_in| built_in == name),
                "{name} is built in: fix it rather than allowing it"
            );
            let listed = format!("{name}: {pair}:");
            if !report.lines().any(|line| line.starts_with(&listed)) {
                failures.push(format!(
                    "{name}: {pair} ({ratio}) now reads: take it off the list"
                ));
            }
        }
        println!("Pairs under their floor:\n{report}");
        assert!(
            failures.is_empty(),
            "{} pairs under their floor:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    #[test]
    fn a_colour_theme_changes_only_the_accent() {
        let neutral = Theme::neutral();
        let blue = Theme::blue();
        assert_eq!(blue.light.primary.background, rgb(0x2563eb));
        assert_eq!(blue.light.button.primary, blue.light.primary);
        assert_eq!(blue.light.ring, rgb(0x2563eb));
        assert_eq!(blue.light.background, neutral.light.background);
        assert_eq!(blue.light.foreground, neutral.light.foreground);
        assert_eq!(blue.light.secondary, neutral.light.secondary);
        assert_eq!(blue.dark.danger, neutral.dark.danger);
        assert_eq!(blue.dark.controls.switch, neutral.dark.controls.switch);
    }

    #[test]
    fn the_looks_own_themes_are_ink_on_their_greys() {
        let neutral = Theme::neutral();
        for theme in [Theme::fastframe(), Theme::signal()] {
            assert_eq!(theme.light.primary, neutral.light.primary, "{}", theme.name);
            assert_eq!(theme.dark.primary, neutral.dark.primary, "{}", theme.name);
        }
        // fastframe keeps the logo's orange where someone is working.
        let fastframe = Theme::fastframe();
        assert_eq!(fastframe.light.ring, Theme::orange().light.ring);
        assert_eq!(fastframe.dark.caret, Theme::orange().dark.caret);
        assert_eq!(fastframe.light.selection, Theme::orange().light.selection);
        // Signal keeps its greys, its old orange one theme away.
        assert_eq!(
            Theme::signal().light.background,
            Theme::signal_orange().light.background
        );
        // Studio lights state in its own cyan; the old name finds it.
        assert_eq!(Theme::named("Studio cyan"), Some(Theme::studio()));
        assert!(all().iter().all(|theme| theme.name != "Studio cyan"));
        assert_ne!(Theme::studio().dark.primary, neutral.dark.primary);
        assert_eq!(Theme::cyan().light.primary, Theme::studio().light.primary);
        assert_eq!(Theme::cyan().light.background, neutral.light.background);
    }

    #[test]
    fn names_are_unique_and_found_by_slug() {
        let all = all();
        let mut names: Vec<_> = all.iter().map(|theme| slug(&theme.name)).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count);
        assert_eq!(
            Theme::named("signal-orange").map(|theme| theme.name),
            Some("Signal orange".to_owned())
        );
        assert!(Theme::named("Catppuccin").is_some());
        assert!(Theme::named("nothing").is_none());
    }

    #[test]
    fn a_one_appearance_file_uses_it_for_both() {
        let alduin = Theme::named("Alduin").expect("bundled");
        assert!(alduin.light.dark && alduin.dark.dark);
        let ayu = Theme::named("Ayu").expect("bundled");
        assert!(!ayu.light.dark && ayu.dark.dark);
    }
}
