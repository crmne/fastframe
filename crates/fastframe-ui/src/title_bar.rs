//! A themed title bar, as gpui-kit's `TitleBar` looks: the look's
//! [`title_bar`](crate::Metrics::title_bar) height, a gradient from the title bar colour mixed with the background down to the
//! title bar colour, a bottom border, the title on the left and actions on
//! the right.
//!
//! It draws; it does not move the window. Apps pair it with
//! `fastframe-titlebar`, which drags the window, draws the caption buttons
//! on Windows and Linux and lines the traffic lights up on macOS:
//!
//! ```ignore
//! let height = fastframe_ui::tokens(ui.ctx()).shape.metrics.title_bar.height;
//! let room = fastframe_titlebar::footprint(ui.ctx(), height);
//! TitleBar::new()
//!     .title("Solco")
//!     .leading(room.left)
//!     .trailing(room.right)
//!     .under_content(|ui, rect| fastframe_titlebar::drag(ui, rect))
//!     .show(ui, |bar| {
//!         bar.right(|ui| ui.add(Button::ghost("Share").small()));
//!     });
//! fastframe_titlebar::controls(ui, &style, &labels);
//! ```

use egui::emath::GuiRounding as _;
use egui::{
    Color32, InnerResponse, Mesh, Rect, Role, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetText, pos2,
};

use crate::status_bar::{Slot, SlotBar};
use crate::tokens;

/// The room gpui-kit leaves before the title on macOS, for the traffic
/// lights. Elsewhere the title starts at the look's content inset.
const MAC_LEADING: f32 = 80.0;

type UnderContent<'a> = Box<dyn FnOnce(&mut Ui, Rect) + 'a>;

/// A window's title bar: a title and items on the left, items on the
/// right, on gpui-kit's title bar gradient.
///
/// See the module docs for pairing it with `fastframe-titlebar`, which
/// moves the window and draws its buttons.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Button, TitleBar};
///
/// TitleBar::new().title("Untitled").show(ui, |bar| {
///     bar.right(|ui| {
///         ui.add(Button::ghost("Share").small());
///     });
/// });
/// # }
/// ```
#[must_use = "show it with `title_bar.show(ui, |bar| ...)`"]
pub struct TitleBar<'a> {
    title: Option<WidgetText>,
    height: Option<f32>,
    leading: Option<f32>,
    trailing: f32,
    border: bool,
    under_content: Option<UnderContent<'a>>,
}

impl<'a> std::fmt::Debug for TitleBar<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TitleBar").finish_non_exhaustive()
    }
}

impl Default for TitleBar<'_> {
    fn default() -> Self {
        Self::new()
    }
}

/// The slots of a [`TitleBar`] being shown.
pub struct TitleBarUi<'u> {
    ui: &'u mut Ui,
    slots: SlotBar,
    rect: Rect,
}

impl<'u> std::fmt::Debug for TitleBarUi<'u> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TitleBarUi").finish_non_exhaustive()
    }
}

impl TitleBarUi<'_> {
    /// Adds to the left, after the title.
    pub fn left<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        add(self.slots.slot(self.ui, Slot::Left))
    }

    /// Adds to the centre, between the left and right items.
    pub fn center<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        add(self.slots.slot(self.ui, Slot::Center))
    }

    /// Adds to the right, ending at the bar's trailing room.
    pub fn right<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        add(self.slots.slot(self.ui, Slot::Right))
    }

    /// The whole bar, in screen points.
    pub fn rect(&self) -> Rect {
        self.rect
    }
}

/// gpui-kit's title bar background: the title bar colour mixed 55 to 45
/// with the background at the top, the title bar colour at the bottom.
pub(crate) fn gradient(title_bar: Color32, background: Color32) -> (Color32, Color32) {
    let mix = |a: u8, b: u8| (f32::from(a) * 0.55 + f32::from(b) * 0.45).round() as u8;
    let [tr, tg, tb, ta] = title_bar.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = background.to_srgba_unmultiplied();
    let top = Color32::from_rgba_unmultiplied(mix(tr, br), mix(tg, bg), mix(tb, bb), mix(ta, ba));
    (top, title_bar)
}

/// The room before the first item and after the last: `leading` when
/// set, else the traffic lights' on macOS and the bar `inset`
/// elsewhere; the caption buttons' `trailing` room and the `gap` between
/// items, or the inset when there are none.
fn edges(leading: Option<f32>, trailing: f32, inset: f32, gap: f32) -> (f32, f32) {
    let leading = leading.unwrap_or(if cfg!(target_os = "macos") {
        MAC_LEADING
    } else {
        inset
    });
    let end = if trailing > 0.0 {
        trailing + gap
    } else {
        inset
    };
    (leading, end)
}

impl<'a> TitleBar<'a> {
    /// A title bar with no title.
    pub fn new() -> Self {
        Self {
            title: None,
            height: None,
            leading: None,
            trailing: 0.0,
            border: true,
            under_content: None,
        }
    }

    /// The window's name, in medium 14-point text on the left.
    pub fn title(mut self, title: impl Into<WidgetText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// The height, instead of the look's
    /// [`title_bar`](crate::Metrics::title_bar) height.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Room before the first item, such as the traffic lights' or the
    /// left-hand caption buttons' (`fastframe_titlebar::footprint(..).left`).
    /// 80 points on macOS by default; elsewhere the look's
    /// [`bar_inset`](crate::Metrics::bar_inset), as the toolbars below
    /// start theirs.
    pub fn leading(mut self, points: f32) -> Self {
        self.leading = Some(points);
        self
    }

    /// Room after the last item, such as the caption buttons'
    /// (`fastframe_titlebar::footprint(..).right`), which the last item
    /// keeps the bar's gap from. With none, the last item ends the look's
    /// [`bar_inset`](crate::Metrics::bar_inset) from the edge, in line
    /// with the toolbars below.
    pub fn trailing(mut self, points: f32) -> Self {
        self.trailing = points;
        self
    }

    /// Leaves out the bottom border.
    pub fn borderless(mut self) -> Self {
        self.border = false;
        self
    }

    /// Runs `add` with the bar's rect after the background is painted and
    /// before the items, which is where `fastframe_titlebar::drag` goes so
    /// the items keep their clicks.
    pub fn under_content(mut self, add: impl FnOnce(&mut Ui, Rect) + 'a) -> Self {
        self.under_content = Some(Box::new(add));
        self
    }

    /// Shows the bar across the available width.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut TitleBarUi<'_>) -> R,
    ) -> InnerResponse<R> {
        let theme = tokens(ui.ctx());
        let id = ui.next_auto_id().with("fastframe-title-bar");
        let measures = theme.shape.metrics.title_bar;
        let height = self.height.unwrap_or(measures.height);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let rect = rect.round_to_pixels(ui.pixels_per_point());
        let title = self.title.as_ref().map(|title| title.text().to_owned());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::TitleBar,
                ui.is_enabled(),
                title.as_deref().unwrap_or(""),
            )
        });

        let (top, bottom) = gradient(theme.bars.title, theme.background);
        let mut mesh = Mesh::default();
        mesh.colored_vertex(rect.left_top(), top);
        mesh.colored_vertex(rect.right_top(), top);
        mesh.colored_vertex(rect.right_bottom(), bottom);
        mesh.colored_vertex(rect.left_bottom(), bottom);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        ui.painter().add(mesh);
        if self.border {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom() - 0.5,
                Stroke::new(1.0, theme.bars.title_border),
            );
        }
        if let Some(under) = self.under_content {
            under(ui, rect);
        }

        let (leading, end) = edges(
            self.leading,
            self.trailing,
            theme.shape.metrics.bar_inset,
            measures.gap,
        );
        let content = Rect::from_min_max(
            pos2(rect.left() + leading, rect.top()),
            pos2(
                (rect.right() - end).max(rect.left() + leading),
                rect.bottom(),
            ),
        );
        // Clipped to the bar, not its content: a badge on the last item, a
        // raised button's shadow and a focus ring show in the bar's inset.
        let slots = SlotBar::new(ui, id, content, measures.gap)
            .clip_to(rect)
            .text_style(
                theme.shape.text_styles.body.font_id(ui.ctx()),
                theme.foreground,
            );
        let mut bar = TitleBarUi { ui, slots, rect };
        if let Some(title) = self.title {
            let font = crate::TextStyle {
                weight: crate::Weight::Medium,
                ..theme.shape.text_styles.body
            }
            .font_id(bar.ui.ctx());
            bar.left(|ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(title.text())
                            .font(font)
                            .color(theme.foreground),
                    )
                    .selectable(false)
                    .truncate(),
                );
                // A group's step after the title, so what follows it on
                // the left (a breadcrumb, a search) does not read as part
                // of the window's name.
                ui.add_space((theme.shape.spacing.large - measures.gap).max(0.0));
            });
        }
        let inner = add(&mut bar);
        let TitleBarUi { ui, slots, .. } = bar;
        slots.finish(ui);
        InnerResponse::new(inner, response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tokens;

    #[test]
    fn the_gradient_starts_mixed_with_the_background() {
        let (top, bottom) = gradient(
            Color32::from_rgb(200, 100, 0),
            Color32::from_rgb(0, 100, 200),
        );
        assert_eq!(top, Color32::from_rgb(110, 100, 90));
        assert_eq!(bottom, Color32::from_rgb(200, 100, 0));
        let theme = Tokens::dark();
        assert_eq!(
            gradient(theme.bars.title, theme.background).1,
            theme.bars.title
        );
    }

    #[test]
    fn its_ends_sit_the_bar_inset_in() {
        let inset = 12.0;
        let (leading, end) = edges(None, 0.0, inset, 8.0);
        if cfg!(target_os = "macos") {
            assert_eq!(leading, MAC_LEADING);
        } else {
            assert_eq!(leading, inset);
        }
        assert_eq!(end, inset);
        assert_eq!(edges(Some(70.0), 138.0, inset, 8.0), (70.0, 146.0));
    }

    #[test]
    fn the_title_stands_apart_from_what_follows_it() {
        let mut rects = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                TitleBar::new().title("Tracker").show(ui, |bar| {
                    rects.1 = bar.left(|ui| ui.label("Fieldwork")).rect;
                });
            });
            output.textures_delta.clear();
            for clipped in &output.shapes {
                if let egui::Shape::Text(text) = &clipped.shape
                    && text.galley.text() == "Tracker"
                {
                    rects.0 = egui::Rect::from_min_size(text.pos, text.galley.size());
                }
            }
        }
        let gap = rects.1.left() - rects.0.right();
        let large = Tokens::light().shape.spacing.large;
        assert!(
            gap >= large - 0.5,
            "{gap} between the title and the breadcrumb"
        );
    }

    #[test]
    fn its_items_draw_into_the_bars_inset() {
        let (mut bar, mut clip) = (egui::Rect::NOTHING, egui::Rect::NOTHING);
        let ctx = egui::Context::default();
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                bar = TitleBar::new()
                    .show(ui, |bar| {
                        bar.right(|ui| {
                            ui.label("Account");
                            clip = ui.clip_rect();
                        });
                    })
                    .response
                    .rect;
            });
            output.textures_delta.clear();
        }
        // A count badge on the last item's corner reaches past it.
        assert_eq!(clip.right(), bar.right(), "clipped at {clip:?} in {bar:?}");
        assert_eq!(clip.top(), bar.top());
    }

    #[test]
    fn the_bar_is_the_looks_height() {
        let mut height = 0.0;
        crate::test_ui(|ui| {
            height = TitleBar::new()
                .title("Untitled")
                .show(ui, |_| {})
                .response
                .rect
                .height();
        });
        // shadcn's dashboard header.
        assert_eq!(height, 48.0);
        assert_eq!(height, Tokens::light().shape.metrics.title_bar.height);
    }

    #[test]
    fn under_content_gets_the_bar() {
        let mut seen = None;
        crate::test_ui(|ui| {
            TitleBar::new()
                .under_content(|_, rect| seen = Some(rect))
                .show(ui, |_| {});
        });
        assert_eq!(seen.map(|rect| rect.height()), Some(48.0));
    }
}
