//! The theme the gallery draws the fastframe look in on fastframe.dev: the
//! fastframe theme with the site's greys, so a frame sits in the page
//! rather than on a warmer patch of its own.
//!
//! `web/fastframe-dev-theme.json` is fastframe.json with every grey moved to
//! the site's neutrals (white and `#f6f6f7` in light, `#1b1b1f` and
//! `#161618` in dark, the site's border and text colours) at the same
//! lightness steps. The accents come from [`Theme::fastframe`] itself.

use fastframe_ui::{Colors, Theme};

/// The fastframe theme in fastframe.dev's greys.
pub(crate) fn theme() -> Theme {
    let greys = Theme::from_json(include_str!("../web/fastframe-dev-theme.json"))
        .expect("the site theme parses");
    let own = Theme::fastframe();
    let mut site = greys;
    accents(&own.light, &mut site.light);
    accents(&own.dark, &mut site.dark);
    site
}

/// Gives `colors` the accents of `from`: what the fastframe theme takes
/// from Neutral and the logo's orange, which no grey replaces.
fn accents(from: &Colors, colors: &mut Colors) {
    colors.primary = from.primary;
    colors.button.primary = from.button.primary;
    colors.sidebar.primary = from.sidebar.primary;
    colors.sidebar.primary_foreground = from.sidebar.primary_foreground;
    colors.ring = from.ring;
    colors.caret = from.caret;
    colors.selection = from.selection;
    colors.link = from.link;
    colors.list.highlight_foreground = from.list.highlight_foreground;
    colors.list.active = from.list.active;
    colors.table.active = from.table.active;
    colors.list.active_border = from.list.active_border;
    colors.table.active_border = from.table.active_border;
    colors.controls.progress_bar = from.controls.progress_bar;
    colors.controls.slider_bar = from.controls.slider_bar;
    colors.chart.series = from.chart.series;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frames' surfaces are the page's own, and the accents the
    /// fastframe theme's.
    #[test]
    fn the_site_theme_has_the_pages_greys_and_fastframes_accents() {
        let site = theme();
        let own = Theme::fastframe();
        assert_eq!(site.light.background, egui::Color32::WHITE);
        assert_eq!(
            site.dark.background,
            egui::Color32::from_rgb(0x1b, 0x1b, 0x1f)
        );
        assert_eq!(site.light.primary, own.light.primary);
        assert_eq!(site.dark.ring, own.dark.ring);
        assert_ne!(site.light.sidebar.background, own.light.sidebar.background);
    }
}
