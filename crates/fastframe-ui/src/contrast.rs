//! Checking a theme's colours against WCAG's contrast floors: every pair
//! of colours the components draw as text, or as an edge someone needs to
//! see, read from the same functions the components draw with. See
//! [`Colors::contrast_issues`].

use std::fmt;

use egui::Color32;

use crate::Tint;
use crate::button::{self, Scheme, State};
use crate::checkbox::{IndicatorColors, Part};
use crate::color::{blend, contrast_ratio};
use crate::theme::Colors;

/// A pair of colours a component draws that stands too close: text under
/// 4.5:1 against what it sits on, or a focus ring, a control's edge or a
/// switch's thumb, or a scrollbar's thumb on its rows, under 3:1. [`Colors::contrast_issues`] lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct ContrastIssue {
    /// What is drawn on what, and in which state, such as "danger button
    /// text on the danger fill, hovered".
    pub pair: String,
    /// The text's or the edge's colour, painted over the background.
    pub foreground: Color32,
    /// What it sits on, with any see-through fill painted over the
    /// surface under it.
    pub background: Color32,
    /// Their contrast ratio, from 1 to 21.
    pub ratio: f32,
    /// The ratio the pair needs: [`ContrastIssue::TEXT`] or
    /// [`ContrastIssue::EDGE`].
    pub floor: f32,
}

impl ContrastIssue {
    /// WCAG's floor for text (1.4.3, AA): 4.5:1.
    pub const TEXT: f32 = 4.5;
    /// WCAG's floor for focus rings and the edges that show a control
    /// (1.4.11): 3:1.
    pub const EDGE: f32 = 3.0;
}

impl fmt::Display for ContrastIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {:.2}:1, needs {}:1 ({} on {})",
            self.pair,
            self.ratio,
            self.floor,
            hex(self.foreground),
            hex(self.background)
        )
    }
}

fn hex(color: Color32) -> String {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The tints, with the words a report names them by.
const TINTS: [(Tint, Scheme, &str); 6] = [
    (Tint::Primary, Scheme::Primary, "primary"),
    (Tint::Secondary, Scheme::Secondary, "secondary"),
    (Tint::Danger, Scheme::Danger, "danger"),
    (Tint::Warning, Scheme::Warning, "warning"),
    (Tint::Success, Scheme::Success, "success"),
    (Tint::Info, Scheme::Info, "info"),
];

/// The button states a check covers, with their words. A disabled
/// control is exempt from WCAG's floors.
const STATES: [(State, &str); 4] = [
    (State::Normal, "at rest"),
    (State::Hovered, "hovered"),
    (State::Active, "pressed"),
    (State::Selected, "selected"),
];

impl Colors {
    /// Every pair of these colours the components draw as text or as an
    /// edge that stands under WCAG's floor, so an app can check a theme of
    /// its own: text at 4.5:1 ([`ContrastIssue::TEXT`]), the focus ring and
    /// input borders at 3:1 ([`ContrastIssue::EDGE`]). Empty when every
    /// pair reads.
    ///
    /// The pairs are read from the functions the components draw with, in
    /// every look: text on each tint's fill at rest, hovered, pressed and
    /// selected (the looks' filled buttons and tags, and the default
    /// style's buttons, filled and outlined); text, muted text and links on
    /// the page, cards and popovers; tinted text on the page (ghost and
    /// link buttons, outlined tags) and in alerts; text on selected and
    /// hovered rows, the sidebar's active item, tabs, table headers, a
    /// toggle button that is on, badges and selected text; the focus ring
    /// and input borders on the page; and, in each look, what someone must
    /// see to use a checkbox or a switch (WCAG 1.4.11): an unchecked box
    /// and an off track on the page, the thumb on its track off and on, and
    /// the check mark on its fill; and a scrollbar's thumb, at rest and
    /// under the pointer, on the list and table rows it floats over, at
    /// rest, striped and hovered. A part drawn with a border or a rim is
    /// seen by whichever of its colours stands furthest off. A see-through
    /// fill is painted over the surface it sits on first.
    ///
    /// ```
    /// use fastframe_ui::{Colors, ContrastIssue, Theme};
    ///
    /// // The built-in themes read everywhere.
    /// assert!(Theme::fastframe().light.contrast_issues().is_empty());
    ///
    /// // Yellow under white text does not.
    /// let mut colors: Colors = Theme::neutral().light;
    /// colors.warning.background = egui::Color32::from_rgb(0xea, 0xb3, 0x08);
    /// colors.warning.foreground = egui::Color32::WHITE;
    /// let issues = colors.contrast_issues();
    /// let issue = issues
    ///     .iter()
    ///     .find(|issue| issue.pair == "warning button text on the warning fill, at rest")
    ///     .unwrap();
    /// assert!(issue.ratio < ContrastIssue::TEXT);
    /// println!("{issue}");
    /// ```
    #[must_use]
    pub fn contrast_issues(&self) -> Vec<ContrastIssue> {
        let mut issues = Vec::new();
        Pairs {
            colors: self,
            issues: &mut issues,
        }
        .check();
        issues
    }
}

/// Collects the pairs below their floor.
struct Pairs<'a> {
    colors: &'a Colors,
    issues: &'a mut Vec<ContrastIssue>,
}

impl Pairs<'_> {
    /// Checks `foreground` on `background`, each painted over `surface`.
    fn pair(
        &mut self,
        pair: impl FnOnce() -> String,
        foreground: Color32,
        background: Color32,
        surface: Color32,
        floor: f32,
    ) {
        let background = opaque(blend(opaque(surface), background));
        let foreground = opaque(blend(background, foreground));
        let ratio = contrast_ratio(foreground, background);
        if ratio + 0.005 < floor {
            let pair = pair();
            // The same colours under another name are one issue.
            if !self
                .issues
                .iter()
                .any(|issue| issue.foreground == foreground && issue.background == background)
            {
                self.issues.push(ContrastIssue {
                    pair,
                    foreground,
                    background,
                    ratio,
                    floor,
                });
            }
        }
    }

    fn text(&mut self, pair: impl FnOnce() -> String, fg: Color32, bg: Color32, on: Color32) {
        self.pair(pair, fg, bg, on, ContrastIssue::TEXT);
    }

    fn check(&mut self) {
        let c = self.colors;
        let page = c.background;
        let card = opaque(blend(page, c.group_box.background));

        // Text, muted text and links on the page, cards and popovers.
        for (surface, name, text) in [
            (page, "the page", c.foreground),
            (card, "cards", c.group_box.foreground),
            (c.popover, "popovers", c.popover_foreground),
        ] {
            self.text(|| format!("text on {name}"), text, surface, page);
            self.text(
                || format!("muted text on {name}"),
                c.muted_foreground,
                surface,
                page,
            );
            for (link, state) in [(c.link.rest, ""), (c.link.hover, ", hovered")] {
                self.text(|| format!("links on {name}{state}"), link, surface, page);
            }
        }
        self.text(
            || "text on muted surfaces".to_owned(),
            c.foreground,
            c.muted,
            page,
        );

        self.tints();
        self.rows();

        // The focus ring and input borders, at 3:1.
        self.pair(
            || "focus ring on the page".to_owned(),
            c.ring,
            page,
            page,
            ContrastIssue::EDGE,
        );
        self.pair(
            || "input border on the page".to_owned(),
            c.input,
            page,
            page,
            ContrastIssue::EDGE,
        );

        self.toggles();
        self.scrollbars();
    }

    /// A scrollbar's thumb, at rest and under the pointer, on the rows it
    /// floats over, at rest and hovered (the pointer on the bar lights the
    /// row under it too), at 3:1.
    fn scrollbars(&mut self) {
        let c = self.colors;
        let page = c.background;
        let list = opaque(blend(page, c.list.background));
        let table = opaque(blend(page, c.table.background));
        let rows = [
            ("a list row", list),
            ("a hovered list row", opaque(blend(list, c.list.hover))),
            ("a table row", table),
            ("a striped table row", opaque(blend(table, c.table.even))),
            ("a hovered table row", opaque(blend(table, c.table.hover))),
        ];
        for (thumb, state) in [
            (c.scrollbar.thumb, ""),
            (c.scrollbar.thumb_hover, ", hovered,"),
        ] {
            for (name, row) in rows {
                self.pair(
                    || format!("scrollbar thumb{state} on {name}"),
                    thumb,
                    row,
                    row,
                    ContrastIssue::EDGE,
                );
            }
        }
    }

    /// Text on and in each tint: the looks' solid fills, the default
    /// style's filled and outlined buttons, tinted text, tags and alerts.
    fn tints(&mut self) {
        let c = self.colors;
        let page = c.background;
        for (tint, scheme, name) in TINTS {
            // The looks' filled buttons, tags and toggles: `Tint::fill`.
            let fill = tint.fill(c);
            for (background, state) in [
                (fill.background, "at rest"),
                (fill.hover, "hovered"),
                (fill.active, "pressed"),
                (fill.selected(c.dark), "selected"),
            ] {
                self.text(
                    || format!("{name} button text on the {name} fill, {state}"),
                    fill.foreground,
                    background,
                    page,
                );
            }
            // The default style's buttons, filled and outlined.
            for outline in [false, true] {
                for (state, words) in STATES {
                    let look = button::look(c, scheme, outline, state);
                    let style = if outline { "outlined" } else { "default style" };
                    self.text(
                        || format!("{name} button text, {style}, {words}"),
                        look.foreground,
                        look.background,
                        page,
                    );
                }
            }
            let tag = crate::tag::colors(c, crate::tag::Colors::Tint(Some(tint)), false);
            self.text(
                || format!("{name} tag text"),
                tag.foreground,
                tag.fill,
                page,
            );
            if tint == Tint::Secondary {
                continue;
            }
            // Ghost, link and plain buttons, outlined tags and tabs.
            self.text(
                || format!("{name} text on the page"),
                fill.background,
                page,
                page,
            );
            let alert = crate::alert::look(c, Some(tint));
            self.text(
                || format!("{name} alert text"),
                alert.foreground,
                alert.background,
                page,
            );
        }
        for (state, words) in STATES {
            let look = button::look(c, Scheme::Default, false, state);
            self.text(
                || format!("button text, default style, {words}"),
                look.foreground,
                look.background,
                page,
            );
        }
        // A toggle button that is on.
        let on = crate::toggle::button_look(c, false, true, None, false, false);
        self.text(
            || "toggle button text, on".to_owned(),
            on.foreground,
            on.background,
            page,
        );
        // A badge's count.
        self.text(
            || "badge count on red".to_owned(),
            crate::badge::ink(c.hues.red),
            c.hues.red,
            page,
        );
    }

    /// Text on rows, the sidebar, tabs and tables.
    fn rows(&mut self) {
        let c = self.colors;
        let page = c.background;
        let selected = crate::list::ListItemLook {
            selected: true,
            ..Default::default()
        };
        let row = crate::list::row_background(c, selected, false);
        self.text(
            || "text on a selected list row".to_owned(),
            c.foreground,
            row,
            c.list.background,
        );
        let hovered = crate::list::row_background(c, Default::default(), true);
        self.text(
            || "text on a hovered list row".to_owned(),
            c.foreground,
            hovered,
            c.list.background,
        );
        self.text(
            || "matched text in a list".to_owned(),
            c.list.highlight_foreground,
            c.list.background,
            page,
        );
        self.text(
            || "text on a selected table row".to_owned(),
            c.foreground,
            c.table.active,
            c.table.background,
        );
        self.text(
            || "table header text".to_owned(),
            c.table.head_foreground,
            c.table.head,
            c.table.background,
        );
        self.text(
            || "description list labels".to_owned(),
            c.description_list_label.foreground,
            c.description_list_label.background,
            page,
        );
        self.text(
            || "text on a hovered menu item".to_owned(),
            c.accent_foreground,
            c.accent,
            c.popover,
        );
        self.text(
            || "selected text".to_owned(),
            c.foreground,
            c.selection,
            page,
        );

        // The sidebar.
        let sidebar = opaque(blend(page, c.sidebar.background));
        self.text(
            || "text in the sidebar".to_owned(),
            c.sidebar.foreground,
            sidebar,
            page,
        );
        let active = crate::sidebar::item_look(c, true, true, false);
        self.text(
            || "the sidebar's active item".to_owned(),
            active.foreground,
            active.background,
            sidebar,
        );

        // Tabs.
        let tab_bar = opaque(blend(page, c.tab.bar));
        for (selected, words) in [(false, "tab text"), (true, "selected tab text")] {
            let look = crate::tabs::tab_look(
                c,
                crate::tabs::TabVariant::Tab,
                crate::tabs::TabState {
                    selected,
                    ..Default::default()
                },
            );
            self.text(
                || words.to_owned(),
                look.foreground,
                look.background,
                tab_bar,
            );
        }
    }
}

impl Pairs<'_> {
    /// What someone must see to use a checkbox or a switch, at 3:1, in
    /// every look: an unchecked box and an off track on the page, the
    /// thumb on the track off and on, and the check mark on the fill.
    fn toggles(&mut self) {
        let c = self.colors;
        let page = c.background;
        let tokens = crate::Tokens::new(c.clone(), crate::theme::Shape::default());
        let looks: [(&str, IndicatorColors); 4] = [
            ("shadcn", crate::toggle::indicator_colors(&tokens)),
            (
                "fastframe",
                crate::fastframe_styles::indicator_colors(&tokens),
            ),
            ("Signal", crate::signal_styles::indicator_colors(&tokens)),
            ("Studio", crate::studio_styles::indicator_colors(&tokens)),
        ];
        for (look, colors) in looks {
            self.part(
                || format!("{look} unchecked checkbox on the page"),
                colors.unchecked,
                page,
            );
            self.part(
                || format!("{look} switch track, off, on the page"),
                colors.track,
                page,
            );
            let track = opaque(blend(opaque(page), colors.track.fill));
            self.part(
                || format!("{look} switch thumb on the track, off"),
                colors.thumb,
                track,
            );
        }
        // On, the track and the box take the toggle's fill (the primary
        // colour unless it has a tint) in every look, and the thumb keeps
        // its colours. A tint is the app's choice for one toggle, so only
        // the primary is held here, as the thumb is one colour for all.
        let fill = c.primary;
        let on = opaque(blend(opaque(page), fill.background));
        for (look, colors) in looks {
            self.part(
                || format!("{look} switch thumb on the track, on"),
                colors.thumb,
                on,
            );
        }
        self.pair(
            || "check mark on the checked box".to_owned(),
            fill.foreground,
            fill.background,
            page,
            ContrastIssue::EDGE,
        );
    }

    /// Checks that `part` stands 3:1 off `around` (opaque) by its fill or
    /// any line drawn over it, reporting the colour that comes closest.
    fn part(&mut self, pair: impl FnOnce() -> String, part: Part, around: Color32) {
        let fill = opaque(blend(around, part.fill));
        let best = part
            .lines
            .iter()
            .map(|&line| opaque(blend(fill, line)))
            .chain([fill])
            .max_by(|a, b| contrast_ratio(*a, around).total_cmp(&contrast_ratio(*b, around)))
            .unwrap_or(fill);
        self.pair(pair, best, around, around, ContrastIssue::EDGE);
    }
}

/// `color` with its alpha dropped, for a colour already painted over an
/// opaque surface.
fn opaque(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Theme;

    fn issue<'a>(issues: &'a [ContrastIssue], pair: &str) -> Option<&'a ContrastIssue> {
        issues.iter().find(|issue| issue.pair == pair)
    }

    #[test]
    fn a_pale_off_switch_on_the_page_is_an_edge_issue() {
        let mut colors = Theme::neutral().light;
        colors.controls.switch = Color32::from_rgb(0xe5, 0xe5, 0xe5);
        let issues = colors.contrast_issues();
        let track = issue(&issues, "shadcn switch track, off, on the page").unwrap();
        assert_eq!(track.floor, ContrastIssue::EDGE);
        assert_eq!(track.background, colors.background);
        assert!(track.ratio < ContrastIssue::EDGE);
        assert!(issue(&issues, "shadcn switch thumb on the track, off").is_some());
    }

    #[test]
    fn a_thumb_the_colour_of_the_on_track_is_an_edge_issue() {
        let mut colors = Theme::neutral().dark;
        colors.controls.switch_thumb = colors.primary.background;
        let issues = colors.contrast_issues();
        let thumb = issue(&issues, "shadcn switch thumb on the track, on").unwrap();
        assert!(thumb.ratio < 1.1, "{thumb}");
    }

    #[test]
    fn a_part_is_seen_by_its_strongest_line() {
        let page = Color32::WHITE;
        let grey = Color32::from_rgb(0x70, 0x70, 0x70);
        let colors = Theme::neutral().light;
        let mut issues = Vec::new();
        let mut pairs = Pairs {
            colors: &colors,
            issues: &mut issues,
        };
        // A white well on a white page, outlined in grey, reads by its
        // outline; without it, it does not.
        pairs.part(|| "outlined".to_owned(), Part::outlined(page, grey), page);
        pairs.part(|| "bare".to_owned(), Part::fill(page), page);
        assert!(issue(&issues, "outlined").is_none());
        assert!(issue(&issues, "bare").is_some());
    }

    /// A floating thumb stands 3:1 off the rows it floats over, at rest
    /// and hovered, in every built-in theme in both appearances, and an
    /// app's palette that names no scrollbar colours gets a thumb that
    /// does too: one that took the hover colour vanished on a hovered row.
    /// Under the pointer it stands further off than at rest.
    #[test]
    fn a_scrollbar_thumb_stands_off_its_rows() {
        let base = |dark: bool| {
            let grey = |v: u8| Color32::from_rgb(v, v, v);
            let (window, surface, hover, text) = if dark {
                (grey(19), grey(28), grey(37), grey(236))
            } else {
                (grey(250), grey(255), grey(240), grey(20))
            };
            Colors::from_base(
                "an app's palette",
                dark,
                &crate::BaseColors {
                    window,
                    panel: window,
                    surface,
                    surface_hover: hover,
                    surface_active: hover,
                    outline: grey(128),
                    text,
                    secondary: grey(140),
                    accent: Color32::from_rgb(0x3b, 0x82, 0xf6),
                    accent_hover: Color32::from_rgb(0x25, 0x63, 0xeb),
                    on_accent: Color32::WHITE,
                    danger: Color32::from_rgb(0xdc, 0x26, 0x26),
                    warning: Color32::from_rgb(0xea, 0xb3, 0x08),
                    popover: surface,
                    scrim: Color32::from_black_alpha(172),
                },
            )
        };
        let themes = Theme::built_in()
            .into_iter()
            .flat_map(|theme| [theme.light, theme.dark])
            .chain([base(false), base(true)]);
        for colors in themes {
            let thumbs: Vec<_> = colors
                .contrast_issues()
                .into_iter()
                .filter(|issue| issue.pair.starts_with("scrollbar thumb"))
                .collect();
            assert!(thumbs.is_empty(), "{}: {thumbs:#?}", colors.name);
            let row = opaque(blend(colors.background, colors.list.hover));
            let ratio = |thumb| contrast_ratio(opaque(blend(row, thumb)), row);
            assert!(
                ratio(colors.scrollbar.thumb_hover) > ratio(colors.scrollbar.thumb),
                "{}",
                colors.name
            );
        }
    }

    #[test]
    fn the_looks_own_themes_hold_their_toggles_to_three_to_one() {
        for theme in [
            Theme::neutral(),
            Theme::fastframe(),
            Theme::signal(),
            Theme::studio(),
        ] {
            for colors in [&theme.light, &theme.dark] {
                let toggles: Vec<_> = colors
                    .contrast_issues()
                    .into_iter()
                    .filter(|issue| issue.pair.contains("switch") || issue.pair.contains("check"))
                    .collect();
                assert!(toggles.is_empty(), "{}: {toggles:?}", colors.name);
            }
        }
    }
}
