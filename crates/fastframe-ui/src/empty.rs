//! The placeholder shown where content will be, as gpui-kit's `Empty`
//! lays it out: media, a title, a description and actions, centred.

use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, FontId, FontSelection, Galley, Id, Image, InnerResponse, Layout,
    Pos2, Rect, Role, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, WidgetText, pos2, vec2,
};

use crate::tokens;

/// The widest the header and the actions grow (gpui-kit's 24 rem).
const MAX_WIDTH: f32 = 384.0;
/// The space between the header and the actions.
const SECTION_GAP: f32 = 16.0;
/// The space between the media, the title and the description.
const HEADER_GAP: f32 = 8.0;

/// What sits above the title.
enum Media<'a> {
    Icon(Image<'a>),
    Custom(Box<dyn FnOnce(&mut Ui) + 'a>),
}

/// An empty state: an icon or other media, a title and a description,
/// with actions below, centred in the available width.
///
/// It has no border or fill unless given one; [`Empty::outline`] draws
/// gpui-kit's dashed border. The app decides when to show it, and owns
/// its actions.
///
/// ```
/// # fn ui(ui: &mut egui::Ui, folder: egui::Image<'static>) {
/// use fastframe_ui::{Button, Empty};
///
/// Empty::new()
///     .icon(folder)
///     .title("No projects yet")
///     .description("Get started by creating your first project.")
///     .show(ui, |ui| {
///         if ui.add(Button::primary("Create project")).clicked() {}
///         if ui.add(Button::new("Import sample")).clicked() {}
///     });
/// # }
/// ```
#[must_use = "show it with `empty.show(ui, |ui| ...)` or `ui.add(empty)`"]
pub struct Empty<'a> {
    media: Option<Media<'a>>,
    title: Option<WidgetText>,
    description: Option<WidgetText>,
    outline: bool,
    fill: Option<Color32>,
    min_height: f32,
}

impl<'a> std::fmt::Debug for Empty<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Empty").finish_non_exhaustive()
    }
}

impl Default for Empty<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Empty<'a> {
    /// An empty state with nothing in it yet.
    pub fn new() -> Self {
        Self {
            media: None,
            title: None,
            description: None,
            outline: false,
            fill: None,
            min_height: 0.0,
        }
    }

    /// An icon in a small muted tile above the title.
    pub fn icon(mut self, icon: impl Into<Image<'a>>) -> Self {
        self.media = Some(Media::Icon(icon.into()));
        self
    }

    /// Media of your own above the title, unframed: an avatar, a group of
    /// avatars, an image.
    pub fn media(mut self, add: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.media = Some(Media::Custom(Box::new(add)));
        self
    }

    /// The title, in medium 14-point type.
    pub fn title(mut self, title: impl Into<WidgetText>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Supporting text below the title, muted and wrapped.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A dashed border in the theme's border colour.
    pub fn outline(mut self) -> Self {
        self.outline = true;
        self
    }

    /// A background, to blend into a surface such as a muted panel.
    pub fn fill(mut self, color: Color32) -> Self {
        self.fill = Some(color);
        self
    }

    /// At least this tall, with the content centred vertically.
    pub fn min_height(mut self, height: f32) -> Self {
        self.min_height = height;
        self
    }

    /// Shows the empty state with `add_actions` in a centred row below the
    /// header, and returns what `add_actions` returned.
    pub fn show<R>(self, ui: &mut Ui, add_actions: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let shown = self.show_inner(ui, Some(add_actions));
        let inner = shown.inner.expect("the actions are added on every frame");
        InnerResponse::new(inner, shown.response)
    }

    fn show_inner<R>(
        self,
        ui: &mut Ui,
        add_actions: Option<impl FnOnce(&mut Ui) -> R>,
    ) -> InnerResponse<Option<R>> {
        let theme = tokens(ui.ctx());
        let id = ui.next_auto_id().with("fastframe_empty");
        let width = ui.available_width();
        let padding = theme.shape.metrics.empty.padding;
        let inner_width = (width - 2.0 * padding.x).max(0.0);
        let text_width = inner_width.min(MAX_WIDTH);
        let measured: Option<f32> = ui.data(|data| data.get_temp(id.with("height")));
        let background = ui.painter().add(Shape::Noop);

        let inner =
            ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Center), |ui| {
                ui.set_width(width);
                ui.set_min_height(self.min_height);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let spare = measured.map_or(0.0, |height| {
                    centring_space(self.min_height, padding.y, height)
                });
                ui.add_space(padding.y + spare);
                let top = ui.cursor().top();

                let mut header = false;
                if let Some(media) = self.media {
                    match media {
                        Media::Icon(icon) => {
                            let (tile, _) =
                                ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                            ui.painter().rect_filled(
                                tile,
                                CornerRadius::from(theme.shape.radius_lg),
                                theme.muted,
                            );
                            let glyph = Rect::from_center_size(tile.center(), Vec2::splat(16.0));
                            icon.tint(theme.foreground).paint_at(ui, glyph);
                        }
                        Media::Custom(add) => {
                            ui.scope(add);
                        }
                    }
                    // gpui-kit's media keeps a margin below it, on top of the gap.
                    let space = crate::theme::spacing(ui.ctx());
                    ui.add_space(space.small);
                    header = true;
                }
                if let Some(title) = self.title {
                    if header {
                        ui.add_space(HEADER_GAP);
                    }
                    let font = crate::TextStyle {
                        weight: crate::Weight::Medium,
                        ..theme.shape.text_styles.body
                    }
                    .font_id(ui.ctx());
                    let galley = centred_text(ui, title, font, text_width, None);
                    paint_text(ui, galley, theme.foreground);
                    header = true;
                }
                if let Some(description) = self.description {
                    if header {
                        ui.add_space(HEADER_GAP);
                    }
                    let galley = centred_text(
                        ui,
                        description,
                        theme.shape.text_styles.body.font_id(ui.ctx()),
                        text_width,
                        // Tailwind's relaxed leading.
                        Some(theme.shape.text_styles.body.size * 1.625),
                    );
                    paint_text(ui, galley, theme.muted_foreground);
                    header = true;
                }

                let actions = add_actions.map(|add| {
                    if header {
                        ui.add_space(SECTION_GAP);
                    }
                    centred_row(ui, id.with("actions"), inner_width.min(MAX_WIDTH), add)
                });

                let height = ui.cursor().top() - top;
                if measured.is_none_or(|last| (last - height).abs() > 0.5) {
                    ui.data_mut(|data| data.insert_temp(id.with("height"), height));
                    if self.min_height > 0.0 {
                        ui.ctx()
                            .request_discard("Empty measured its content to centre it");
                    }
                }
                ui.add_space(padding.y);
                actions
            });

        let rect = inner.response.rect;
        let radius = theme
            .shape
            .metrics
            .empty
            .radius
            .resolve(&theme, rect.height());
        if let Some(fill) = self.fill {
            ui.painter().set(
                background,
                Shape::rect_filled(rect, CornerRadius::from(radius), fill),
            );
        }
        if self.outline {
            let outline = rounded_outline(rect.shrink(0.5), radius);
            ui.painter().extend(Shape::dashed_line(
                &outline,
                Stroke::new(1.0, theme.border),
                4.0,
                3.0,
            ));
        }
        inner
    }
}

impl egui::Widget for Empty<'_> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        self.show_inner(ui, None::<fn(&mut Ui)>).response
    }
}

/// The space above content `content` points tall to centre it in a state
/// at least `min_height` points tall, `padding` above and below included.
pub(crate) fn centring_space(min_height: f32, padding: f32, content: f32) -> f32 {
    ((min_height - 2.0 * padding - content) / 2.0)
        .max(0.0)
        .floor()
}

/// `text` wrapped to `width` with each line centred.
fn centred_text(
    ui: &Ui,
    text: WidgetText,
    font: FontId,
    width: f32,
    line_height: Option<f32>,
) -> Arc<Galley> {
    let job = text.into_layout_job(ui.style(), FontSelection::FontId(font), Align::Center);
    let mut job = Arc::unwrap_or_clone(job);
    job.wrap.max_width = width;
    job.halign = Align::Center;
    if line_height.is_some() {
        for section in &mut job.sections {
            section.format.line_height = line_height;
        }
    }
    crate::bidi::reorder(ui.painter().layout_job(job))
}

/// Allocates room for `galley` in the centred column and paints it, with
/// `color` for any text that has none of its own.
fn paint_text(ui: &mut Ui, galley: Arc<Galley>, color: Color32) {
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    let text = galley.text().to_owned();
    response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &text));
    let position: Pos2 = (rect.min - galley.rect.min.to_vec2()).round();
    ui.painter().galley(position, galley, color);
}

/// Runs `add` in a wrapping row centred in `width`, using the row's width
/// from the frame before.
fn centred_row<R>(ui: &mut Ui, id: Id, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let measured: Option<f32> = ui.data(|data| data.get_temp(id));
    let inset = measured.map_or(0.0, |row| ((width - row) / 2.0).max(0.0).floor());
    let inner = ui.allocate_ui_with_layout(
        vec2(width, 0.0),
        Layout::left_to_right(Align::Center).with_main_wrap(true),
        |ui| {
            let space = crate::theme::spacing(ui.ctx());
            ui.spacing_mut().item_spacing = vec2(space.small, space.small);
            ui.add_space(inset);
            let start = ui.cursor().left();
            let value = add(ui);
            (value, ui.min_rect().right() - start)
        },
    );
    let (value, row) = inner.inner;
    if measured.is_none_or(|last| (last - row).abs() > 0.5) {
        ui.data_mut(|data| data.insert_temp(id, row));
        ui.ctx()
            .request_discard("Empty measured its actions to centre them");
    }
    value
}

/// Points around a rounded rectangle, closed, for a dashed border.
pub(crate) fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (pos2(rect.right() - radius, rect.top() + radius), -90.0_f32),
        (pos2(rect.right() - radius, rect.bottom() - radius), 0.0),
        (pos2(rect.left() + radius, rect.bottom() - radius), 90.0),
        (pos2(rect.left() + radius, rect.top() + radius), 180.0),
    ];
    let mut points = Vec::new();
    for (center, start) in corners {
        for step in 0..=8 {
            let angle = (start + 90.0 * step as f32 / 8.0).to_radians();
            points.push(center + vec2(angle.cos(), angle.sin()) * radius);
        }
    }
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_is_centred_in_a_taller_state() {
        assert_eq!(centring_space(256.0, 24.0, 100.0), 54.0);
        assert_eq!(centring_space(0.0, 24.0, 100.0), 0.0);
        assert_eq!(centring_space(120.0, 24.0, 100.0), 0.0);
    }

    #[test]
    fn the_outline_closes_on_itself() {
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(200.0, 100.0));
        let points = rounded_outline(rect, 12.0);
        assert_eq!(points.first(), points.last());
        assert!(
            points
                .iter()
                .all(|point| rect.expand(0.01).contains(*point))
        );
    }

    #[test]
    fn the_state_fills_the_width_and_its_minimum_height() {
        // Measuring asks egui to run the pass again, so keep the last one.
        let mut size = (false, 0.0);
        crate::test_ui(|ui| {
            let available = ui.available_width();
            let response = ui.add(Empty::new().title("No projects yet").min_height(256.0));
            size = (response.rect.width() == available, response.rect.height());
        });
        assert_eq!(size, (true, 256.0));
    }

    #[test]
    fn the_header_stacks_media_title_and_description() {
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            heights.clear();
            heights.push(ui.add(Empty::new().title("Title")).rect.height());
            heights.push(
                ui.add(
                    Empty::new()
                        .media(|ui| {
                            ui.add_space(32.0);
                        })
                        .title("Title"),
                )
                .rect
                .height(),
            );
        });
        // Media adds its own height, its 8-point margin and the 8-point gap.
        assert!(heights[1] >= heights[0] + 16.0, "{heights:?}");
    }

    #[test]
    fn actions_run_inside_the_state() {
        let mut ran = false;
        crate::test_ui(|ui| {
            Empty::new().title("No results").show(ui, |_| ran = true);
        });
        assert!(ran);
    }
}
