//! Links: underlined text in the link colour that opens a URL or acts on
//! a click, as gpui-kit's `Link`.

use std::borrow::Cow;

use egui::{Color32, Response, Role, Sense, Stroke, Ui, WidgetInfo, WidgetText, vec2};

use crate::color::with_opacity;
use crate::{Tokens, paint, tokens};

/// Text in the link colour with a faint underline that firms up under the
/// pointer. Clicking it, or pressing Enter or Space while it has focus,
/// opens its [`Link::href`] if it has one; check
/// [`Response::clicked`] to act on it yourself.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::Link;
///
/// ui.add(Link::new("Documentation").href("https://gpui-kit.com"));
/// if ui.add(Link::new("Show details")).clicked() {
///     // show them
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(link)`"]
#[derive(Debug)]
pub struct Link<'a> {
    text: WidgetText,
    href: Option<Cow<'a, str>>,
    disabled: bool,
    truncate: bool,
}

impl<'a> Link<'a> {
    /// A link reading `text`.
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Self {
            text: text.into(),
            href: None,
            disabled: false,
            truncate: false,
        }
    }

    /// Opens this URL when clicked, in a new browser tab.
    pub fn href(mut self, href: impl Into<Cow<'a, str>>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Dims the link and ignores clicks.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keeps the link on one line, cut short with an ellipsis when there
    /// is no room, and shows the whole text on hover when it was cut.
    pub fn truncate(mut self) -> Self {
        self.truncate = true;
        self
    }
}

/// A link's state, for its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Normal,
    Hovered,
    Pressed,
    Disabled,
}

/// The text and underline colours in `state`, following gpui-kit: the
/// link colour with a half-strength underline, 80 percent under the
/// pointer and 60 percent pressed, both with a full underline.
pub(crate) fn colors(theme: &Tokens, state: State) -> (Color32, Color32) {
    let link = theme.link.rest;
    match state {
        State::Normal => (link, with_opacity(link, 0.5)),
        State::Hovered => (with_opacity(link, 0.8), link),
        State::Pressed => (with_opacity(link, 0.6), link),
        State::Disabled => (with_opacity(link, 0.5), with_opacity(link, 0.25)),
    }
}

impl egui::Widget for Link<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let theme = tokens(ui.ctx());
        let text = self.text.text().to_owned();
        let wrap = if self.truncate {
            egui::TextWrapMode::Truncate
        } else {
            egui::TextWrapMode::Wrap
        };
        let galley = crate::bidi::reorder(self.text.into_galley(
            ui,
            Some(wrap),
            ui.available_width(),
            egui::FontId::proportional(theme.shape.font_size()),
        ));
        let enabled = ui.is_enabled() && !self.disabled;
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(galley.size(), sense);
        response.widget_info(|| WidgetInfo::labeled(Role::Link, enabled, &text));
        if let Some(href) = &self.href {
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_url(href.clone()));
        }

        if ui.is_rect_visible(rect) {
            let state = if !enabled {
                State::Disabled
            } else if response.is_pointer_button_down_on() {
                State::Pressed
            } else if response.hovered() {
                State::Hovered
            } else {
                State::Normal
            };
            let (color, underline) = colors(&theme, state);
            let painter = ui.painter();
            if crate::keyboard_focused(&response) {
                paint::focus_ring(painter, rect.expand2(vec2(2.0, 0.0)), 2.0, &theme);
            }
            for row in &galley.rows {
                let row_rect = row.rect().translate(rect.min.to_vec2());
                if row_rect.width() > 0.0 {
                    let y = painter.round_to_pixel_center(row_rect.bottom() - 1.5);
                    painter.hline(row_rect.x_range(), y, Stroke::new(1.0, underline));
                }
            }
            painter.galley_with_override_text_color(rect.min, galley.clone(), color);
        }

        let elided = galley.elided;
        let mut response = if enabled {
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            response
        };
        if elided {
            response = response.on_hover_text(text);
        }
        if response.clicked()
            && let Some(href) = self.href
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(href));
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_underline_firms_up_under_the_pointer() {
        let theme = Tokens::light();
        let (text, underline) = colors(&theme, State::Normal);
        assert_eq!(text, theme.link.rest);
        assert_eq!(underline, with_opacity(theme.link.rest, 0.5));
        let (text, underline) = colors(&theme, State::Hovered);
        assert_eq!(text, with_opacity(theme.link.rest, 0.8));
        assert_eq!(underline, theme.link.rest);
        assert_eq!(
            colors(&theme, State::Pressed).0,
            with_opacity(theme.link.rest, 0.6)
        );
    }

    #[test]
    fn a_link_is_as_big_as_its_text() {
        let mut sizes = Vec::new();
        crate::test_ui(|ui| {
            let short = ui.add(Link::new("Docs")).rect;
            let long = ui.add(Link::new("Documentation and guides")).rect;
            sizes.push((short, long));
        });
        let (short, long) = sizes[0];
        assert!(long.width() > short.width());
        assert_eq!(short.height(), long.height());
    }

    #[test]
    fn a_truncated_link_fits_its_room() {
        let mut width = 0.0;
        crate::test_ui(|ui| {
            ui.set_max_width(60.0);
            width = ui
                .add(Link::new("A very long link that cannot fit").truncate())
                .rect
                .width();
        });
        assert!(width <= 60.0, "{width}");
    }
}
