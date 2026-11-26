//! Palettes: the accent colours of a theme, as an axis of their own.
//! See [`Palette`].

use egui::Color32;

use crate::Theme;
use crate::theme::Fill;

/// The accent colours of one appearance, light or dark: every theme field
/// a [`Palette`] sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaletteColors {
    /// The primary fill (primary buttons, switches, checked boxes, the
    /// sidebar's primary items) under the pointer and pressed, and the
    /// text drawn on it.
    pub primary: Fill,
    /// The keyboard focus ring.
    pub ring: Color32,
    /// The text caret.
    pub caret: Color32,
    /// Selected text, usually see-through.
    pub selection: Color32,
    /// Links.
    pub link: Color32,
    /// Links under the pointer.
    pub link_hover: Color32,
    /// Links while pressed.
    pub link_active: Color32,
    /// Matched text in a filtered list.
    pub highlight: Color32,
    /// The wash behind a selected list or table row, usually see-through.
    pub wash: Color32,
    /// The edge of a selected list or table row.
    pub wash_border: Color32,
    /// The filled part of a progress bar.
    pub progress_bar: Color32,
    /// The filled part of a slider.
    pub slider_bar: Color32,
    /// Chart series colours, in order.
    pub chart: [Color32; 5],
}

impl PaletteColors {
    /// The accent colours `theme` draws with now.
    #[must_use]
    pub fn of(theme: &Theme) -> Self {
        Self {
            primary: theme.primary,
            ring: theme.ring,
            caret: theme.caret,
            selection: theme.selection,
            link: theme.link,
            link_hover: theme.link_hover,
            link_active: theme.link_active,
            highlight: theme.list_highlight_foreground,
            wash: theme.list_active,
            wash_border: theme.list_active_border,
            progress_bar: theme.progress_bar,
            slider_bar: theme.slider_bar,
            chart: theme.chart,
        }
    }

    /// Sets these colours on `theme`, leaving its neutrals and state
    /// colours alone.
    pub fn apply(&self, theme: &mut Theme) {
        theme.primary = self.primary;
        theme.button.primary = self.primary;
        theme.sidebar_primary = self.primary.background;
        theme.sidebar_primary_foreground = self.primary.foreground;
        theme.ring = self.ring;
        theme.caret = self.caret;
        theme.selection = self.selection;
        theme.link = self.link;
        theme.link_hover = self.link_hover;
        theme.link_active = self.link_active;
        theme.list_highlight_foreground = self.highlight;
        theme.list_active = self.wash;
        theme.table_active = self.wash;
        theme.list_active_border = self.wash_border;
        theme.table_active_border = self.wash_border;
        theme.progress_bar = self.progress_bar;
        theme.slider_bar = self.slider_bar;
        theme.chart = self.chart;
    }
}

/// A colour theme for the accent, apart from the look: what carries the
/// accent in a light and a dark appearance.
///
/// A [`Look`](crate::Look) decides shape and styles; a [`Palette`] decides
/// which colour carries its accent: primary buttons, switches and checked
/// boxes, the focus ring, the caret, links, text selection, selected rows
/// and the chart ramp. Neutrals (page, surfaces, borders, text) and the
/// state colours (danger, warning, success, info) stay the theme's, so any
/// look takes any palette:
///
/// ```
/// use fastframe_ui::{Look, Palette};
///
/// # let ctx = egui::Context::default();
/// // Fastframe's shapes and surfaces, with a blue accent.
/// fastframe_ui::set_look(&ctx, Look::fastframe().with_palette(Palette::blue()));
///
/// // A palette of your own: start from a built-in one and change what
/// // you need, here a violet focus ring on the neutral palette.
/// let mut mine = Palette::neutral();
/// mine.name = "Neutral, violet focus".to_owned();
/// mine.light.ring = Palette::violet().light.ring;
/// mine.dark.ring = Palette::violet().dark.ring;
/// fastframe_ui::set_look(&ctx, Look::fastframe().with_palette(mine));
/// ```
///
/// A palette is applied once, when the look (or theme) is built: the
/// components read the same theme fields as before, so a palette costs
/// nothing per frame.
///
/// The built-in palettes follow shadcn/ui's colour themes: [`neutral`]
/// (ink as the primary, the default), [`orange`] (fastframe's logo),
/// [`blue`], [`green`], [`violet`], [`rose`] and [`cyan`] (Studio's
/// signal). Every one keeps text on the primary fill at WCAG AA (4.5:1)
/// or better, except where noted.
///
/// [`neutral`]: Self::neutral
/// [`orange`]: Self::orange
/// [`blue`]: Self::blue
/// [`green`]: Self::green
/// [`violet`]: Self::violet
/// [`rose`]: Self::rose
/// [`cyan`]: Self::cyan
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    /// The palette's name, as a switcher shows it.
    pub name: String,
    /// The colours in a light appearance.
    pub light: PaletteColors,
    /// The colours in a dark appearance.
    pub dark: PaletteColors,
}

impl Palette {
    /// The palette `light` and `dark` draw with now, such as a theme
    /// file's or a look's own.
    #[must_use]
    pub fn from_themes(name: impl Into<String>, light: &Theme, dark: &Theme) -> Self {
        Self {
            name: name.into(),
            light: PaletteColors::of(light),
            dark: PaletteColors::of(dark),
        }
    }

    /// This palette with `other`'s focus ring, caret and text selection,
    /// named "Neutral, orange focus" for those two: a quiet palette keeping a little of
    /// a brand colour where it helps most, as the Fastframe look's default
    /// keeps the logo's orange on neutral.
    ///
    /// ```
    /// use fastframe_ui::Palette;
    ///
    /// let palette = Palette::neutral().with_focus_from(&Palette::orange());
    /// assert_eq!(palette.name, "Neutral, orange focus");
    /// assert_eq!(palette.light.primary, Palette::neutral().light.primary);
    /// assert_eq!(palette.light.ring, Palette::orange().light.ring);
    /// ```
    #[must_use]
    pub fn with_focus_from(mut self, other: &Palette) -> Self {
        self.name = format!("{}, {} focus", self.name, other.name.to_lowercase());
        for (colors, theirs) in [
            (&mut self.light, &other.light),
            (&mut self.dark, &other.dark),
        ] {
            colors.ring = theirs.ring;
            colors.caret = theirs.caret;
            colors.selection = theirs.selection;
        }
        self
    }

    /// The colours for a dark (`true`) or light appearance.
    #[must_use]
    pub fn colors(&self, dark: bool) -> &PaletteColors {
        if dark { &self.dark } else { &self.light }
    }

    /// Every built-in palette, the default first, as a switcher lists
    /// them.
    #[must_use]
    pub fn built_in() -> [Self; 7] {
        [
            Self::neutral(),
            Self::orange(),
            Self::blue(),
            Self::green(),
            Self::violet(),
            Self::rose(),
            Self::cyan(),
        ]
    }

    /// Neutral, the default: ink as the primary (near-black in light,
    /// near-white in dark), a grey focus ring and blue selections, exactly
    /// as shadcn/ui's neutral theme and gpui-kit's default themes.
    #[must_use]
    pub fn neutral() -> Self {
        Self::from_themes("Neutral", &Theme::light(), &Theme::dark())
    }

    /// Orange: fastframe's logo, the two ends of its tile's gradient.
    /// White on the light fill is 4.4:1, a hair under AA, to keep the
    /// logo's own colour.
    #[must_use]
    pub fn orange() -> Self {
        Self::accent(
            "Orange",
            Accent {
                fill: [0xd9412b, 0xc93a24, 0xb8361f],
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

    /// Blue: Tailwind's blue, 600 in light and 400 in dark.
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
    /// 3.3:1) and 400 in dark.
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

    /// Violet: Tailwind's violet, 600 in light and 400 in dark.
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

    /// Rose: Tailwind's rose, 600 in light and 400 in dark. Close to the
    /// danger colour of most themes, so a destructive action is better
    /// told apart by its words and placement than by colour alone.
    #[must_use]
    pub fn rose() -> Self {
        Self::accent(
            "Rose",
            Accent {
                fill: [0xe11d48, 0xbe123c, 0x9f1239],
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

    /// Cyan: the Studio look's signal colour, exactly as its theme file
    /// sets it (`#0879a0` in light, `#3ab7da` in dark).
    #[must_use]
    pub fn cyan() -> Self {
        let (light, dark) = crate::studio_styles::themes();
        Self::from_themes("Cyan", light, dark)
    }

    /// A palette whose ring, caret, bars and edges are its fill, its
    /// selection a 30 % wash of it and selected rows a 12 % (light) or
    /// 15 % (dark) one.
    fn accent(name: &str, light: Accent, dark: Accent) -> Self {
        Self {
            name: name.to_owned(),
            light: light.colors(0x1f),
            dark: dark.colors(0x26),
        }
    }
}

/// A palette's colours in one appearance, as hex: what the built-in
/// palettes differ in.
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
    fn colors(&self, wash: u8) -> PaletteColors {
        let [fill, hover, active] = self.fill.map(rgb);
        let [link, link_hover, link_active] = self.link.map(rgb);
        PaletteColors {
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

impl Theme {
    /// This theme with `palette`'s accent colours for its appearance, its
    /// neutrals and state colours kept.
    #[must_use]
    pub fn with_palette(mut self, palette: &Palette) -> Self {
        palette.colors(self.dark).apply(&mut self);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.039_28 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_on_every_primary_fill_reads() {
        for palette in Palette::built_in() {
            for colors in [palette.light, palette.dark] {
                let fill = colors.primary;
                for (state, background) in [
                    ("rest", fill.background),
                    ("hover", fill.hover),
                    ("pressed", fill.active),
                ] {
                    let ratio = contrast(background, fill.foreground);
                    // Orange keeps the logo's own colour, at 4.4:1.
                    let floor = if palette.name == "Orange" { 4.4 } else { 4.5 };
                    assert!(ratio >= floor, "{} {state}: {ratio:.2}:1", palette.name);
                }
            }
        }
    }

    #[test]
    fn links_read_on_the_page() {
        for palette in Palette::built_in() {
            let light = contrast(palette.light.link, Color32::WHITE);
            let dark = contrast(palette.dark.link, crate::color::from_rgb(0x141518));
            assert!(light >= 4.5, "{} light link: {light:.2}:1", palette.name);
            assert!(dark >= 4.5, "{} dark link: {dark:.2}:1", palette.name);
        }
    }

    #[test]
    fn a_palette_sets_only_accent_colours() {
        let theme = Theme::light();
        let blue = theme.clone().with_palette(&Palette::blue());
        assert_eq!(blue.primary.background, rgb(0x2563eb));
        assert_eq!(blue.button.primary, blue.primary);
        assert_eq!(blue.ring, rgb(0x2563eb));
        assert_eq!(blue.background, theme.background);
        assert_eq!(blue.foreground, theme.foreground);
        assert_eq!(blue.secondary, theme.secondary);
        assert_eq!(blue.danger, theme.danger);
        assert_eq!(blue.switch, theme.switch);
    }

    #[test]
    fn neutral_is_the_default_themes_own() {
        let light = Theme::light();
        assert_eq!(light.clone().with_palette(&Palette::neutral()), light);
        let dark = Theme::dark();
        // gpui-kit's dark sidebar primary is a shade off its primary; no
        // component draws it.
        let mut expected = dark.clone();
        expected.sidebar_primary = dark.primary.background;
        expected.sidebar_primary_foreground = dark.primary.foreground;
        assert_eq!(dark.with_palette(&Palette::neutral()), expected);
    }
}
