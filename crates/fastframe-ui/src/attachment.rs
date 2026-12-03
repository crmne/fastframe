//! File attachments, as gpui-kit's `Attachment` draws them: chips and cards
//! with an icon by file type or a preview, the name and size, upload
//! progress, and remove and retry controls.

use std::sync::Arc;

use egui::{
    Align, Color32, CornerRadius, FontId, Galley, Id, Image, Key, Layout, Painter, Rect, Response,
    Role, Sense, Shadow, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText,
    pos2, vec2,
};

use crate::color::with_opacity;
use crate::keys::consume_plain_key;
use crate::{Button, Progress, Size, Tokens, progress_styles, tokens};

/// Where an attachment is in its upload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AttachmentStatus {
    /// Waiting to start: a dashed border.
    Pending,
    /// Uploading: a ring or a bar with the percentage.
    Uploading,
    /// Uploaded and being processed: a spinner.
    Processing,
    /// The upload failed: a red border and a retry control.
    Failed,
    /// Done. The default.
    #[default]
    Complete,
}

impl AttachmentStatus {
    /// Whether work is still going on: pending, uploading or processing.
    #[must_use]
    pub fn is_in_progress(self) -> bool {
        matches!(self, Self::Pending | Self::Uploading | Self::Processing)
    }

    fn spoken(self) -> Option<&'static str> {
        match self {
            Self::Pending => Some("Waiting"),
            Self::Uploading => Some("Uploading"),
            Self::Processing => Some("Processing"),
            Self::Failed => Some("Failed"),
            Self::Complete => None,
        }
    }
}

/// What kind of file an attachment is, which picks its icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AttachmentKind {
    /// Any other file. The default.
    #[default]
    File,
    /// Text, PDF, a word processor or presentation file.
    Document,
    /// A picture.
    Image,
    /// A film.
    Video,
    /// A recording or a song.
    Audio,
    /// A compressed archive.
    Archive,
    /// Source code or structured data.
    Code,
    /// A spreadsheet or a table of values.
    Spreadsheet,
}

impl AttachmentKind {
    /// The kind a file name's extension suggests.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        let Some(extension) = extension(name) else {
            return Self::File;
        };
        match extension.to_ascii_lowercase().as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" | "heif" | "tif"
            | "tiff" | "avif" | "ico" => Self::Image,
            "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" => Self::Video,
            "mp3" | "wav" | "flac" | "ogg" | "oga" | "m4a" | "aac" | "opus" | "aif" | "aiff" => {
                Self::Audio
            }
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "7z" | "rar" | "zst" => Self::Archive,
            "rs" | "py" | "js" | "ts" | "tsx" | "jsx" | "rb" | "go" | "c" | "h" | "cpp" | "hpp"
            | "java" | "kt" | "swift" | "json" | "toml" | "yaml" | "yml" | "xml" | "html"
            | "css" | "sh" | "sql" => Self::Code,
            "csv" | "tsv" | "xls" | "xlsx" | "ods" | "numbers" => Self::Spreadsheet,
            "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "pages" | "key" | "ppt"
            | "pptx" | "odp" | "epub" => Self::Document,
            _ => Self::File,
        }
    }

    fn glyph(self) -> crate::button::GlyphFn {
        match self {
            Self::File => glyphs::file,
            Self::Document => glyphs::file_text,
            Self::Image => glyphs::image,
            Self::Video => glyphs::video,
            Self::Audio => glyphs::music,
            Self::Archive => glyphs::archive,
            Self::Code => glyphs::code,
            Self::Spreadsheet => glyphs::sheet,
        }
    }
}

/// A file name's extension, without the dot, if it has one.
pub(crate) fn extension(name: &str) -> Option<&str> {
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty() && !extension.is_empty() && !extension.contains(['/', '\\']))
        .then_some(extension)
}

/// A file size in decimal units, as Finder and GNOME Files show it:
/// "512 B", "2.4 MB", "245 KB".
#[must_use]
pub(crate) fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 999.95 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    if value < 9.95 {
        let text = format!("{value:.1}");
        let text = text.strip_suffix(".0").unwrap_or(&text);
        format!("{text} {}", UNITS[unit])
    } else {
        format!("{} {}", value.round(), UNITS[unit])
    }
}

/// The description an attachment shows without one of its own: the
/// extension and the size, "PDF · 2.4 MB".
pub(crate) fn default_description(name: &str, bytes: Option<u64>) -> Option<String> {
    let extension = extension(name).map(str::to_ascii_uppercase);
    match (extension, bytes) {
        (Some(extension), Some(bytes)) => Some(format!("{extension} · {}", format_size(bytes))),
        (Some(extension), None) => Some(extension),
        (None, Some(bytes)) => Some(format_size(bytes)),
        (None, None) => None,
    }
}

/// A file attached to a message or a composer: a chip with an icon by type
/// (or a preview), the name and a description, upload progress, a remove
/// button on hover, and retry when an upload failed. Vertical, it is a card
/// with the preview above; with no name, an image tile.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Attachment, AttachmentStatus};
///
/// let shown = Attachment::new("sales-dashboard.pdf").bytes(2_400_000).removable(true).show(ui);
/// if shown.remove_clicked {
///     // drop it
/// }
/// Attachment::new("cover.png")
///     .status(AttachmentStatus::Uploading)
///     .progress(42.0)
///     .show(ui);
/// # }
/// ```
#[must_use = "call `show` to add it"]
#[derive(Debug)]
pub struct Attachment<'a> {
    name: WidgetText,
    description: Option<WidgetText>,
    bytes: Option<u64>,
    kind: Option<AttachmentKind>,
    image: Option<Image<'a>>,
    status: AttachmentStatus,
    progress: Option<f32>,
    vertical: bool,
    size: Size,
    removable: bool,
    retryable: bool,
    clickable: bool,
    tooltip: Option<WidgetText>,
    id_salt: Option<egui::IdSalt>,
}

/// What showing an [`Attachment`] produced.
#[derive(Debug)]
pub struct AttachmentResponse<A = ()> {
    /// The card.
    pub response: Response,
    /// The card was clicked, or Enter or Space pressed on it.
    pub clicked: bool,
    /// The remove button was clicked, or Delete or Backspace pressed on the
    /// card.
    pub remove_clicked: bool,
    /// A retry control was clicked.
    pub retry_clicked: bool,
    /// What the actions closure returned, when there was one.
    pub actions: Option<A>,
}

/// How far the remove button rides outside the card.
const REMOVE_OVERHANG: f32 = 6.0;
/// The remove button's side.
const REMOVE_SIZE: f32 = 20.0;
/// The retry button's side.
const RETRY_SIZE: f32 = 24.0;
/// The upload bar's thickness.
const BAR: f32 = 2.0;
/// A vertical card's width (`7.5rem`).
const CARD_WIDTH: f32 = 120.0;

/// gpui-kit's card geometry at a size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Metrics {
    pub(crate) height: f32,
    pub(crate) chip_width: f32,
    pub(crate) media: f32,
    pub(crate) glyph: f32,
    pub(crate) padding_start: f32,
    pub(crate) padding_end: f32,
    pub(crate) card_padding: f32,
    pub(crate) gap: f32,
    pub(crate) text: f32,
    pub(crate) description: f32,
}

pub(crate) fn metrics(size: Size) -> Metrics {
    let r = |rem: f32| rem * 16.0;
    match size {
        Size::XSmall => Metrics {
            height: r(2.5),
            chip_width: r(11.0),
            media: r(1.75),
            glyph: r(0.875),
            padding_start: r(0.25),
            padding_end: r(0.375),
            card_padding: r(0.25),
            gap: r(0.375),
            text: r(0.6875),
            description: r(0.625),
        },
        Size::Small => Metrics {
            height: r(3.0),
            chip_width: r(12.5),
            media: r(2.0),
            glyph: r(1.0),
            padding_start: r(0.375),
            padding_end: r(0.5),
            card_padding: r(0.375),
            gap: r(0.5),
            text: r(0.75),
            description: r(0.6875),
        },
        Size::Medium => Metrics {
            height: r(3.5),
            chip_width: r(14.5),
            media: r(2.375),
            glyph: r(1.25),
            padding_start: r(0.5),
            padding_end: r(0.75),
            card_padding: r(0.5),
            gap: r(0.625),
            text: r(0.8125),
            description: r(0.75),
        },
        Size::Large => Metrics {
            height: r(4.0),
            chip_width: r(17.0),
            media: r(2.75),
            glyph: r(1.5),
            padding_start: r(0.625),
            padding_end: r(1.0),
            card_padding: r(0.75),
            gap: r(0.75),
            text: r(0.875),
            description: r(0.8125),
        },
    }
}

fn card_radius(theme: &Tokens, size: Size) -> f32 {
    if size == Size::XSmall {
        theme.shape.radius
    } else {
        theme.shape.radius_lg
    }
}

fn media_radius(theme: &Tokens, size: Size) -> f32 {
    if size == Size::XSmall {
        theme.shape.radius / 2.0
    } else {
        theme.shape.radius
    }
}

impl<'a> Attachment<'a> {
    /// A chip for the file `name`, its icon picked by its extension.
    pub fn new(name: impl Into<WidgetText>) -> Self {
        Self {
            name: name.into(),
            description: None,
            bytes: None,
            kind: None,
            image: None,
            status: AttachmentStatus::Complete,
            progress: None,
            vertical: false,
            size: Size::Medium,
            removable: false,
            retryable: false,
            clickable: false,
            tooltip: None,
            id_salt: None,
        }
    }

    /// A square image tile with no name: the preview fills it.
    pub fn image_tile(image: impl Into<Image<'a>>) -> Self {
        Self::new("").image(image).vertical(true)
    }

    /// The line under the name, instead of the extension and size.
    pub fn description(mut self, description: impl Into<WidgetText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The file's size, shown after its extension.
    pub fn bytes(mut self, bytes: u64) -> Self {
        self.bytes = Some(bytes);
        self
    }

    /// The kind of file, instead of the one its extension suggests.
    pub fn kind(mut self, kind: AttachmentKind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// A preview in place of the icon, cropped to fill its square.
    pub fn image(mut self, image: impl Into<Image<'a>>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// Where the upload is.
    pub fn status(mut self, status: AttachmentStatus) -> Self {
        self.status = status;
        self
    }

    /// The upload's progress, 0 to 100, while uploading.
    pub fn progress(mut self, percent: f32) -> Self {
        self.progress = Some(percent.clamp(0.0, 100.0));
        self
    }

    /// A card with the preview above the name, instead of a chip.
    pub fn vertical(mut self, vertical: bool) -> Self {
        self.vertical = vertical;
        self
    }

    /// The size.
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Shows a remove button while hovered or focused.
    pub fn removable(mut self, removable: bool) -> Self {
        self.removable = removable;
        self
    }

    /// Offers retry when the upload failed.
    pub fn retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
        self
    }

    /// Makes the whole card a button, to open the file.
    pub fn clickable(mut self, clickable: bool) -> Self {
        self.clickable = clickable;
        self
    }

    /// Text shown while hovering the card.
    pub fn tooltip(mut self, text: impl Into<WidgetText>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// A stable id, for an attachment whose position among its siblings
    /// changes.
    pub fn id_salt(mut self, salt: impl egui::AsIdSalt) -> Self {
        self.id_salt = Some(egui::IdSalt::new(salt));
        self
    }

    /// Shows the attachment.
    pub fn show(self, ui: &mut Ui) -> AttachmentResponse {
        self.show_impl(ui, None::<fn(&mut Ui)>)
    }

    /// Shows the attachment with `actions` (an Open button, say) at its
    /// end, or in its top corner when vertical.
    pub fn show_with_actions<A>(
        self,
        ui: &mut Ui,
        actions: impl FnOnce(&mut Ui) -> A,
    ) -> AttachmentResponse<A> {
        self.show_impl(ui, Some(actions))
    }

    fn show_impl<A>(
        self,
        ui: &mut Ui,
        actions: Option<impl FnOnce(&mut Ui) -> A>,
    ) -> AttachmentResponse<A> {
        let theme = tokens(ui.ctx());
        // The automatic id is the one the space allocated below takes, so
        // the card's own is derived from it: sharing it, the card would
        // lose the keyboard focus every frame.
        let id = self.id_salt.map_or_else(
            || ui.next_auto_id().with("attachment"),
            |salt| ui.make_persistent_id(salt),
        );
        let size = self.size;
        let m = metrics(size);
        let radius = card_radius(&theme, size);
        let status = self.status;
        let has_content = !self.name.is_empty();
        let flush = self.vertical && !has_content;
        let enabled = ui.is_enabled();
        let ppp = ui.pixels_per_point();

        let card_size = if !self.vertical {
            vec2(
                if has_content {
                    m.chip_width
                } else {
                    m.media + m.padding_start + m.padding_end
                },
                m.height,
            )
        } else if flush {
            Vec2::splat(m.height)
        } else {
            let inner = CARD_WIDTH - 2.0 * m.card_padding;
            let text_height = m.text * 1.25 + 2.0 + m.description * 1.25;
            vec2(
                CARD_WIDTH,
                2.0 * m.card_padding + inner + m.gap + text_height,
            )
        };
        let overhang = if self.removable { REMOVE_OVERHANG } else { 0.0 };
        let (outer, _) =
            ui.allocate_exact_size(card_size + vec2(overhang, overhang), Sense::hover());
        let card = Rect::from_min_size(pos2(outer.left(), outer.top() + overhang), card_size)
            .round_to_pixels(ppp);

        let sense = if self.clickable && enabled {
            Sense::click()
        } else if self.removable && enabled {
            Sense::focusable_noninteractive()
        } else {
            Sense::hover()
        };
        let mut response = ui.interact(card, id, sense);
        let name = self.name.text();
        let description = self
            .description
            .clone()
            .or_else(|| default_description(self.name.text(), self.bytes).map(WidgetText::from));
        let progress = self
            .progress
            .filter(|_| status == AttachmentStatus::Uploading);
        response.widget_info(|| {
            let mut spoken = name.to_owned();
            if let Some(description) = &description {
                spoken = format!("{spoken}, {}", description.text());
            }
            if let Some(state) = status.spoken() {
                spoken = format!("{spoken}, {state}");
            }
            if let Some(percent) = progress {
                spoken = format!("{spoken} {}%", percent.round());
            }
            let role = if self.clickable {
                Role::Button
            } else {
                Role::Group
            };
            WidgetInfo::labeled(role, enabled, spoken)
        });
        if let Some(tooltip) = &self.tooltip {
            response = response.on_hover_text(tooltip.clone());
        }
        let mut clicked = response.clicked();
        let mut remove_clicked = false;
        if response.has_focus() {
            ui.input_mut(|input| {
                if self.removable
                    && (consume_plain_key(input, Key::Delete)
                        || consume_plain_key(input, Key::Backspace))
                {
                    remove_clicked = true;
                }
                if self.clickable
                    && (consume_plain_key(input, Key::Enter)
                        || consume_plain_key(input, Key::Space))
                {
                    clicked = true;
                }
            });
        }

        let visible = ui.is_rect_visible(outer);
        let border = if status == AttachmentStatus::Failed {
            theme.danger.background
        } else {
            theme.border
        };
        if visible {
            let painter = ui.painter();
            let fill = if self.clickable && response.hovered() {
                crate::color::blend(theme.background, with_opacity(theme.muted, 0.5))
            } else {
                theme.background
            };
            painter.rect_filled(card, CornerRadius::from(radius), fill);
            if status == AttachmentStatus::Pending {
                dashed_round_rect(painter, card.shrink(0.5), radius, Stroke::new(1.0, border));
            } else {
                painter.rect_stroke(
                    card,
                    CornerRadius::from(radius),
                    Stroke::new(1.0, border),
                    StrokeKind::Inside,
                );
            }
            if crate::keyboard_focused(&response) {
                crate::paint::focus_ring(painter, card, radius, &theme);
            }
        }

        // The media slot.
        let media_rect = if !self.vertical {
            Rect::from_min_size(
                pos2(
                    card.left() + m.padding_start,
                    card.center().y - m.media / 2.0,
                ),
                Vec2::splat(m.media),
            )
        } else if flush {
            card.shrink(1.0)
        } else {
            Rect::from_min_size(
                card.min + Vec2::splat(m.card_padding),
                Vec2::splat(CARD_WIDTH - 2.0 * m.card_padding),
            )
        };
        let media_radius = if flush {
            (radius - 1.0).max(0.0)
        } else {
            media_radius(&theme, size)
        };
        let kind = self
            .kind
            .unwrap_or_else(|| AttachmentKind::from_name(self.name.text()));
        let mut retry_clicked = false;
        if visible {
            retry_clicked |= paint_media(
                ui,
                id,
                &theme,
                media_rect,
                media_radius,
                size,
                self.image,
                kind,
                status,
                progress,
                self.retryable,
            );
        }

        // The name and description.
        let mut actions_out = None;
        if has_content {
            let (content_rect, actions_rect) = if self.vertical {
                (
                    Rect::from_min_max(
                        pos2(
                            card.left() + m.card_padding + 4.0,
                            media_rect.bottom() + m.gap,
                        ),
                        pos2(
                            card.right() - m.card_padding - 4.0,
                            card.bottom() - m.card_padding,
                        ),
                    ),
                    Rect::from_min_max(
                        pos2(card.left(), card.top() + 12.0),
                        pos2(card.right() - 12.0, card.top() + 12.0 + 24.0),
                    ),
                )
            } else {
                let left = media_rect.right() + m.gap;
                let right = card.right() - m.padding_end;
                (
                    Rect::from_min_max(pos2(left, card.top()), pos2(right, card.bottom())),
                    Rect::from_min_max(pos2(left, card.top()), pos2(right, card.bottom())),
                )
            };
            // Actions first, from the end, so the text knows its room.
            let mut text_right = content_rect.right();
            if let Some(actions) = actions {
                let mut row = ui.new_child(
                    UiBuilder::new()
                        .id_salt(id.with("actions"))
                        .max_rect(actions_rect)
                        .layout(Layout::right_to_left(Align::Center)),
                );
                let space = crate::theme::spacing(row.ctx());
                row.spacing_mut().item_spacing.x = space.xsmall;
                actions_out = Some(actions(&mut row));
                if !self.vertical {
                    text_right = row.min_rect().left() - m.gap;
                }
            }
            let width = (text_right - content_rect.left()).max(1.0);
            let title_font = crate::alert::weighted_font(ui.ctx(), m.text, "inter-medium");
            let title = truncated(ui, self.name.clone(), title_font, width, theme.foreground);
            let failed = status == AttachmentStatus::Failed;
            let description_color = if failed {
                theme.danger.background
            } else {
                theme.muted_foreground
            };
            let description_text = description.map(|text| match (progress, text) {
                (Some(percent), WidgetText::Text(text)) => {
                    WidgetText::from(format!("{text} · {}%", percent.round() as u32))
                }
                (Some(percent), text) => {
                    let percent = format!(" · {}%", percent.round() as u32);
                    crate::rich_text::concat(ui.style(), &text, &percent.into())
                }
                (None, text) => text,
            });
            let retry_link = failed && self.retryable;
            let retry_width = if retry_link { 48.0 } else { 0.0 };
            let described = description_text.map(|text| {
                truncated(
                    ui,
                    text,
                    FontId::proportional(m.description),
                    (width - retry_width).max(1.0),
                    description_color,
                )
            });
            let total = title.size().y
                + described
                    .as_ref()
                    .map_or(0.0, |galley| 2.0 + galley.size().y);
            let top = if self.vertical {
                content_rect.top()
            } else {
                (content_rect.center().y - total / 2.0).round()
            };
            if visible {
                let title_pos = pos2(content_rect.left(), top);
                if status.is_in_progress() && !crate::spinner::reduced_motion(ui) {
                    crate::marker::paint_shimmer(
                        ui,
                        ui.painter(),
                        title_pos,
                        &title,
                        theme.foreground,
                        theme.muted_foreground,
                    );
                    crate::spinner::request_frame(ui);
                } else {
                    ui.painter()
                        .galley(title_pos, title.clone(), theme.foreground);
                }
            }
            if let Some(galley) = described {
                let pos = pos2(content_rect.left(), top + title.size().y + 2.0);
                let line = Rect::from_min_size(pos, galley.size());
                if visible {
                    ui.painter().galley(pos, galley, description_color);
                }
                if retry_link {
                    let dot = ui.painter().layout_no_wrap(
                        "·".to_owned(),
                        FontId::proportional(m.description),
                        theme.muted_foreground,
                    );
                    let dot_pos = pos2(line.right() + 4.0, line.top());
                    let dot_width = dot.size().x;
                    ui.painter().galley(dot_pos, dot, theme.muted_foreground);
                    let link_rect = Rect::from_min_size(
                        pos2(dot_pos.x + dot_width + 4.0, line.center().y - 10.0),
                        vec2(retry_width - dot_width - 8.0, 20.0),
                    );
                    retry_clicked |= ui
                        .place(
                            link_rect,
                            Button::new("Retry")
                                .style(&crate::button_styles::Link)
                                .xsmall(),
                        )
                        .clicked();
                }
            }
        }

        // The upload bar along the bottom edge, hugging the corners.
        if visible
            && !self.vertical
            && let Some(percent) = progress
            && let Some(points) = upload_bar(card.shrink(1.0), percent, (radius - 1.0).max(0.0))
        {
            ui.painter().add(Shape::convex_polygon(
                points,
                theme.primary.background,
                Stroke::NONE,
            ));
        }

        // The remove control rides outside the card's top end corner.
        if self.removable {
            let rect = Rect::from_min_size(
                pos2(outer.right() - REMOVE_SIZE, outer.top()),
                Vec2::splat(REMOVE_SIZE),
            );
            let remove_id = id.with("remove");
            let focused = ui.memory(|memory| memory.has_focus(remove_id));
            let shown = ui.rect_contains_pointer(outer) || focused || response.has_focus();
            let remove = ui.interact(
                rect,
                remove_id,
                if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            remove.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    enabled,
                    format!("Remove {}", self.name.text()),
                )
            });
            if (shown || remove.has_focus()) && visible {
                paint_round_control(ui.painter(), &theme, rect, remove.hovered());
                glyphs::x(
                    ui.painter(),
                    Rect::from_center_size(rect.center(), Vec2::splat(10.0)),
                    theme.foreground,
                );
                if crate::keyboard_focused(&remove) {
                    crate::paint::focus_ring(ui.painter(), rect, REMOVE_SIZE / 2.0, &theme);
                }
            }
            remove_clicked |= remove.clicked();
        }

        AttachmentResponse {
            response,
            clicked,
            remove_clicked,
            retry_clicked,
            actions: actions_out,
        }
    }
}

/// A one-line galley cut with an ellipsis to `width`.
fn truncated(ui: &Ui, text: WidgetText, font: FontId, width: f32, color: Color32) -> Arc<Galley> {
    let mut job = crate::rich_text::no_wrap_job(ui.style(), text, font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    crate::bidi::reorder(ui.painter().layout_job(job))
}

/// Draws the media slot, returning whether its retry button was clicked.
#[allow(clippy::too_many_arguments, reason = "one private drawing step")]
fn paint_media(
    ui: &mut Ui,
    id: Id,
    theme: &Tokens,
    rect: Rect,
    radius: f32,
    size: Size,
    image: Option<Image<'_>>,
    kind: AttachmentKind,
    status: AttachmentStatus,
    progress: Option<f32>,
    retryable: bool,
) -> bool {
    let has_image = image.is_some();
    let failed = status == AttachmentStatus::Failed;
    let failed_media = failed && !has_image;
    let corner = CornerRadius::from(radius);
    ui.painter().rect_filled(
        rect,
        corner,
        if failed_media {
            with_opacity(theme.danger.background, 0.1)
        } else {
            theme.muted
        },
    );
    let m = metrics(size);
    let glyph_rect = Rect::from_center_size(rect.center(), Vec2::splat(m.glyph));
    let ring = if size == Size::XSmall { 14.0 } else { 20.0 };
    if let Some(image) = image {
        image
            .corner_radius(corner)
            .fit_to_exact_size(rect.size())
            .maintain_aspect_ratio(false)
            .paint_at(ui, rect);
        let scrim = if status.is_in_progress() {
            Some(0.35)
        } else if failed {
            Some(0.55)
        } else {
            None
        };
        if let Some(alpha) = scrim {
            ui.painter()
                .rect_filled(rect, corner, with_opacity(Color32::BLACK, alpha));
        }
    }
    let busy_color = if has_image {
        Color32::WHITE
    } else {
        theme.primary.background
    };
    let mut retry_clicked = false;
    if status.is_in_progress() {
        let centre = Rect::from_center_size(rect.center(), Vec2::splat(ring));
        match progress {
            Some(percent) => {
                // In a child, so the parent's layout cursor stays put.
                ui.new_child(egui::UiBuilder::new().max_rect(centre)).add(
                    Progress::new()
                        .value(percent)
                        .style(&progress_styles::Circular)
                        .width(ring)
                        .color(busy_color),
                );
            }
            None => {
                let side = if size == Size::XSmall { 12.0 } else { 14.0 };
                ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_center_size(rect.center(), Vec2::splat(side))),
                )
                .add(
                    Progress::new()
                        .style(&progress_styles::Circular)
                        .width(side)
                        .color(busy_color),
                );
            }
        }
    } else if failed {
        if retryable {
            let button = Rect::from_center_size(rect.center(), Vec2::splat(RETRY_SIZE));
            let response = ui.interact(button, id.with("retry"), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Retry"));
            paint_round_control(ui.painter(), theme, button, response.hovered());
            glyphs::refresh(
                ui.painter(),
                Rect::from_center_size(button.center(), Vec2::splat(12.0)),
                theme.danger.background,
            );
            if crate::keyboard_focused(&response) {
                crate::paint::focus_ring(ui.painter(), button, RETRY_SIZE / 2.0, theme);
            }
            retry_clicked = response.clicked();
        } else {
            let color = if has_image {
                Color32::WHITE
            } else {
                theme.danger.background
            };
            glyphs::ban(ui.painter(), glyph_rect, color);
        }
    } else if !has_image {
        (kind.glyph())(ui.painter(), glyph_rect, theme.foreground);
    }
    retry_clicked
}

/// A round control on the background with a border and a small shadow, as
/// the remove and retry buttons are drawn.
fn paint_round_control(painter: &Painter, theme: &Tokens, rect: Rect, hovered: bool) {
    let radius = CornerRadius::from(rect.width() / 2.0);
    if theme.shape.elevation.casts_shadows() {
        let shadow = Shadow {
            offset: [0, 1],
            blur: 2,
            spread: 0,
            color: Color32::from_black_alpha(13),
        };
        painter.add(shadow.as_shape(rect, radius));
    }
    painter.rect(
        rect,
        radius,
        if hovered {
            theme.muted
        } else {
            theme.background
        },
        Stroke::new(1.0, theme.border),
        StrokeKind::Inside,
    );
}

/// The upload bar's outline: `percent` of the way along the bottom
/// [`BAR`] points of `inner`, following its rounded corners of `radius`.
/// Convex, so it fills as one polygon.
pub(crate) fn upload_bar(inner: Rect, percent: f32, radius: f32) -> Option<Vec<egui::Pos2>> {
    const STEPS: usize = 6;
    let width = inner.width();
    let height = inner.height();
    let radius = radius.clamp(0.0, width.min(height) / 2.0);
    let top = inner.bottom() - BAR;
    let end = inner.left() + width * (percent / 100.0).clamp(0.0, 1.0);
    if end <= inner.left() || top <= inner.top() {
        return None;
    }
    let centre_y = inner.bottom() - radius;
    let arc_dx = |y: f32| {
        if radius > 0.0 && y > centre_y {
            (radius * radius - (y - centre_y) * (y - centre_y))
                .max(0.0)
                .sqrt()
        } else {
            radius
        }
    };
    let left_at = |y: f32| inner.left() + radius - arc_dx(y);
    let right_at = |y: f32| (inner.right() - radius + arc_dx(y)).min(end);
    let rows: Vec<f32> = (0..=STEPS)
        .map(|i| top + BAR * i as f32 / STEPS as f32)
        .collect();
    let mut points: Vec<egui::Pos2> = rows.iter().map(|&y| pos2(right_at(y), y)).collect();
    points.extend(rows.iter().rev().map(|&y| pos2(left_at(y), y)));
    points.dedup_by(|b, a| a.distance(*b) < 1e-3);
    (points.len() >= 3).then_some(points)
}

/// A rounded rectangle's outline in dashes, for a pending attachment.
fn dashed_round_rect(painter: &Painter, rect: Rect, radius: f32, stroke: Stroke) {
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (
            pos2(rect.left() + radius, rect.top() + radius),
            std::f32::consts::PI,
        ),
        (
            pos2(rect.right() - radius, rect.top() + radius),
            -std::f32::consts::FRAC_PI_2,
        ),
        (pos2(rect.right() - radius, rect.bottom() - radius), 0.0),
        (
            pos2(rect.left() + radius, rect.bottom() - radius),
            std::f32::consts::FRAC_PI_2,
        ),
    ];
    let mut points = Vec::new();
    for (centre, start) in corners {
        for step in 0..=6 {
            let angle = start + std::f32::consts::FRAC_PI_2 * step as f32 / 6.0;
            points.push(centre + vec2(angle.cos(), angle.sin()) * radius);
        }
    }
    if let Some(first) = points.first().copied() {
        points.push(first);
    }
    painter.extend(Shape::dashed_line(&points, stroke, 4.0, 3.0));
}

/// A row of attachments that scrolls sideways when it overflows, with its
/// scroll bar hidden and its clipped edges faded into the background.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::{Attachment, AttachmentGroup};
///
/// AttachmentGroup::new("composer-files").show(ui, |ui| {
///     Attachment::new("notes.txt").removable(true).show(ui);
///     Attachment::new("photo.jpg").removable(true).show(ui);
/// });
/// # }
/// ```
#[must_use = "call `show` to add it"]
#[derive(Debug)]
pub struct AttachmentGroup {
    id_salt: egui::IdSalt,
}

impl AttachmentGroup {
    /// A row whose scroll position egui remembers under `id_salt`.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id_salt: egui::IdSalt::new(id_salt),
        }
    }

    /// Shows the attachments `add` lays out, side by side, and returns
    /// what `add` returned with the row's response.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let theme = tokens(ui.ctx());
        let output = egui::ScrollArea::horizontal()
            .id_salt(self.id_salt)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let space = crate::theme::spacing(ui.ctx());
                    ui.spacing_mut().item_spacing.x = space.small;
                    add(ui)
                })
                .inner
            });
        let viewport = output.inner_rect;
        let offset = output.state.clamped_offset().x;
        let max = (output.content_size.x - viewport.width()).max(0.0);
        let fade = |rect: Rect, clear_left: bool| {
            let mut mesh = egui::Mesh::default();
            let (left, right) = if clear_left {
                (Color32::TRANSPARENT, theme.background)
            } else {
                (theme.background, Color32::TRANSPARENT)
            };
            mesh.colored_vertex(rect.left_top(), left);
            mesh.colored_vertex(rect.right_top(), right);
            mesh.colored_vertex(rect.right_bottom(), right);
            mesh.colored_vertex(rect.left_bottom(), left);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            ui.painter().add(Shape::mesh(mesh));
        };
        const FADE: f32 = 24.0;
        if offset > 0.5 {
            fade(
                Rect::from_min_size(viewport.min, vec2(FADE, viewport.height())),
                false,
            );
        }
        if offset < max - 0.5 {
            fade(
                Rect::from_min_max(pos2(viewport.right() - FADE, viewport.top()), viewport.max),
                true,
            );
        }
        let response = ui.interact(
            viewport,
            output.id.with("fastframe-attachment-group"),
            egui::Sense::hover(),
        );
        egui::InnerResponse::new(output.inner, response)
    }
}

/// Lucide's file-type icons and controls, painted on their 24-unit grid
/// with a 2-unit stroke.
mod glyphs {
    use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

    fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    }

    fn stroke(rect: Rect, color: Color32) -> Stroke {
        Stroke::new((rect.width() / 12.0).max(1.0), color)
    }

    fn line(painter: &Painter, rect: Rect, color: Color32, points: &[(f32, f32)]) {
        let points = points.iter().map(|&(x, y)| at(rect, x, y)).collect();
        painter.add(Shape::line(points, stroke(rect, color)));
    }

    fn ring(painter: &Painter, rect: Rect, color: Color32, x: f32, y: f32, r: f32) {
        painter.circle_stroke(at(rect, x, y), r / 24.0 * rect.width(), stroke(rect, color));
    }

    /// A page with a folded corner.
    fn page(painter: &Painter, rect: Rect, color: Color32) {
        line(
            painter,
            rect,
            color,
            &[
                (14.0, 2.0),
                (6.0, 2.0),
                (4.5, 2.6),
                (4.0, 4.0),
                (4.0, 20.0),
                (4.6, 21.4),
                (6.0, 22.0),
                (18.0, 22.0),
                (19.4, 21.4),
                (20.0, 20.0),
                (20.0, 8.0),
                (14.0, 2.0),
            ],
        );
        line(
            painter,
            rect,
            color,
            &[(14.0, 2.0), (14.0, 8.0), (20.0, 8.0)],
        );
    }

    pub(super) fn file(painter: &Painter, rect: Rect, color: Color32) {
        page(painter, rect, color);
    }

    pub(super) fn file_text(painter: &Painter, rect: Rect, color: Color32) {
        page(painter, rect, color);
        line(painter, rect, color, &[(10.0, 9.0), (8.0, 9.0)]);
        line(painter, rect, color, &[(16.0, 13.0), (8.0, 13.0)]);
        line(painter, rect, color, &[(16.0, 17.0), (8.0, 17.0)]);
    }

    pub(super) fn archive(painter: &Painter, rect: Rect, color: Color32) {
        page(painter, rect, color);
        for y in [6.0, 9.0, 12.0] {
            line(painter, rect, color, &[(10.0, y), (12.0, y)]);
        }
        line(
            painter,
            rect,
            color,
            &[
                (10.0, 15.0),
                (12.0, 15.0),
                (12.0, 18.0),
                (10.0, 18.0),
                (10.0, 15.0),
            ],
        );
    }

    pub(super) fn code(painter: &Painter, rect: Rect, color: Color32) {
        page(painter, rect, color);
        line(
            painter,
            rect,
            color,
            &[(10.0, 12.5), (8.0, 14.5), (10.0, 16.5)],
        );
        line(
            painter,
            rect,
            color,
            &[(14.0, 12.5), (16.0, 14.5), (14.0, 16.5)],
        );
    }

    pub(super) fn sheet(painter: &Painter, rect: Rect, color: Color32) {
        page(painter, rect, color);
        line(painter, rect, color, &[(8.0, 13.0), (16.0, 13.0)]);
        line(painter, rect, color, &[(8.0, 17.0), (16.0, 17.0)]);
        line(painter, rect, color, &[(12.0, 11.0), (12.0, 19.0)]);
    }

    pub(super) fn image(painter: &Painter, rect: Rect, color: Color32) {
        painter.rect_stroke(
            Rect::from_min_max(at(rect, 3.0, 3.0), at(rect, 21.0, 21.0)),
            rect.width() * 2.0 / 24.0,
            stroke(rect, color),
            egui::StrokeKind::Middle,
        );
        ring(painter, rect, color, 9.0, 9.0, 2.0);
        line(
            painter,
            rect,
            color,
            &[(21.0, 15.0), (16.0, 10.0), (5.0, 21.0)],
        );
    }

    pub(super) fn video(painter: &Painter, rect: Rect, color: Color32) {
        painter.rect_stroke(
            Rect::from_min_max(at(rect, 2.0, 6.0), at(rect, 16.0, 18.0)),
            rect.width() * 2.0 / 24.0,
            stroke(rect, color),
            egui::StrokeKind::Middle,
        );
        line(
            painter,
            rect,
            color,
            &[(16.0, 10.5), (22.0, 7.0), (22.0, 17.0), (16.0, 13.5)],
        );
    }

    pub(super) fn music(painter: &Painter, rect: Rect, color: Color32) {
        line(
            painter,
            rect,
            color,
            &[(9.0, 18.0), (9.0, 5.0), (21.0, 3.0), (21.0, 16.0)],
        );
        ring(painter, rect, color, 6.0, 18.0, 3.0);
        ring(painter, rect, color, 18.0, 16.0, 3.0);
    }

    pub(super) fn ban(painter: &Painter, rect: Rect, color: Color32) {
        ring(painter, rect, color, 12.0, 12.0, 10.0);
        line(painter, rect, color, &[(4.9, 4.9), (19.1, 19.1)]);
    }

    pub(super) fn x(painter: &Painter, rect: Rect, color: Color32) {
        line(painter, rect, color, &[(18.0, 6.0), (6.0, 18.0)]);
        line(painter, rect, color, &[(6.0, 6.0), (18.0, 18.0)]);
    }

    /// Lucide's `refresh-cw`: a turning arc with an arrowhead.
    pub(super) fn refresh(painter: &Painter, rect: Rect, color: Color32) {
        let centre = at(rect, 12.0, 12.0);
        let radius = rect.width() * 9.0 / 24.0;
        let start = -1.2_f32;
        let sweep = std::f32::consts::TAU * 0.8;
        let points: Vec<Pos2> = (0..=16)
            .map(|step| {
                let angle = start + sweep * step as f32 / 16.0;
                centre + vec2(angle.cos(), angle.sin()) * radius
            })
            .collect();
        let tip = points[0];
        painter.add(Shape::line(points, stroke(rect, color)));
        let size = rect.width() * 5.0 / 24.0;
        painter.add(Shape::line(
            vec![
                tip + vec2(-size, -size * 0.2),
                tip,
                tip + vec2(-size * 0.2, size),
            ],
            stroke(rect, color),
        ));
    }
}

use egui::emath::GuiRounding as _;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_follow_the_extension() {
        assert_eq!(AttachmentKind::from_name("a.PNG"), AttachmentKind::Image);
        assert_eq!(
            AttachmentKind::from_name("report.pdf"),
            AttachmentKind::Document
        );
        assert_eq!(
            AttachmentKind::from_name("song.flac"),
            AttachmentKind::Audio
        );
        assert_eq!(AttachmentKind::from_name("clip.mov"), AttachmentKind::Video);
        assert_eq!(
            AttachmentKind::from_name("src.tar.gz"),
            AttachmentKind::Archive
        );
        assert_eq!(AttachmentKind::from_name("main.rs"), AttachmentKind::Code);
        assert_eq!(
            AttachmentKind::from_name("q3.xlsx"),
            AttachmentKind::Spreadsheet
        );
        assert_eq!(AttachmentKind::from_name("README"), AttachmentKind::File);
        assert_eq!(AttachmentKind::from_name(".bashrc"), AttachmentKind::File);
        assert_eq!(AttachmentKind::from_name("archive."), AttachmentKind::File);
    }

    #[test]
    fn sizes_read_in_decimal_units() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(999), "999 B");
        assert_eq!(format_size(1000), "1 KB");
        assert_eq!(format_size(1500), "1.5 KB");
        assert_eq!(format_size(245_000), "245 KB");
        assert_eq!(format_size(2_400_000), "2.4 MB");
        assert_eq!(format_size(999_999), "1 MB");
        assert_eq!(format_size(12_000_000_000), "12 GB");
    }

    #[test]
    fn the_description_defaults_to_type_and_size() {
        assert_eq!(
            default_description("sales.pdf", Some(2_400_000)).as_deref(),
            Some("PDF · 2.4 MB")
        );
        assert_eq!(
            default_description("sales.pdf", None).as_deref(),
            Some("PDF")
        );
        assert_eq!(
            default_description("README", Some(512)).as_deref(),
            Some("512 B")
        );
        assert_eq!(default_description("README", None), None);
    }

    #[test]
    fn the_upload_bar_grows_and_hugs_the_corners() {
        let inner = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 54.0));
        assert!(upload_bar(inner, 0.0, 7.0).is_none());
        let half = upload_bar(inner, 50.0, 7.0).expect("half a bar");
        let right = half.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        assert!((right - 100.0).abs() < 1e-3);
        // Along the bottom row the bar starts inside the rounded corner.
        let bottom_left = half
            .iter()
            .filter(|p| (p.y - 54.0).abs() < 1e-3)
            .map(|p| p.x)
            .fold(f32::MAX, f32::min);
        assert!(bottom_left > 0.5);
        let full = upload_bar(inner, 100.0, 7.0).expect("a full bar");
        let right = full.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        assert!(right <= 200.0 + 1e-3);
    }

    #[test]
    fn metrics_follow_gpui_kit() {
        let m = metrics(Size::Medium);
        assert_eq!((m.height, m.chip_width, m.media), (56.0, 232.0, 38.0));
        assert_eq!(metrics(Size::XSmall).height, 40.0);
        assert_eq!(metrics(Size::Large).chip_width, 272.0);
    }

    #[test]
    fn a_chip_is_as_big_as_its_size_and_a_removable_one_makes_room() {
        let mut out = Vec::new();
        crate::test_ui(|ui| {
            let chip = Attachment::new("a.pdf").show(ui).response.rect;
            let removable = Attachment::new("a.pdf")
                .removable(true)
                .show(ui)
                .response
                .rect;
            let tile = Attachment::new("").vertical(true).show(ui).response.rect;
            out.push((chip, removable, tile));
        });
        let (chip, removable, tile) = out[0];
        assert_eq!(chip.size(), vec2(232.0, 56.0));
        assert_eq!(removable.size(), vec2(232.0, 56.0));
        assert_eq!(tile.size(), vec2(56.0, 56.0));
    }

    #[test]
    fn chips_in_progress_take_their_own_width_in_a_row() {
        let mut lefts = Vec::new();
        crate::test_ui(|ui| {
            ui.horizontal(|ui| {
                for status in [
                    AttachmentStatus::Pending,
                    AttachmentStatus::Uploading,
                    AttachmentStatus::Pending,
                ] {
                    let shown = Attachment::new("file.pdf").status(status).show(ui);
                    lefts.push(shown.response.rect.left());
                }
            });
        });
        let width = lefts[1] - lefts[0];
        assert!(
            width > 100.0,
            "the second chip starts a chip's width along: {lefts:?}"
        );
        assert!(
            (lefts[2] - lefts[1] - width).abs() < 1.0,
            "even steps: {lefts:?}"
        );
    }

    #[test]
    fn only_plain_delete_or_backspace_removes_a_card() {
        let ctx = egui::Context::default();
        let run = |events: Vec<egui::Event>| {
            let mut removed = false;
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            crate::input::test_frame(&ctx, input, |ui| {
                let shown = Attachment::new("a.pdf").removable(true).show(ui);
                if !shown.response.has_focus() {
                    shown.response.request_focus();
                }
                removed = shown.remove_clicked;
            });
            removed
        };
        let press = crate::keys::press;
        run(vec![]);
        run(vec![]);
        for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::ALT] {
            for key in [Key::Delete, Key::Backspace] {
                assert!(!run(vec![press(key, modifiers)]), "{key:?} {modifiers:?}");
            }
        }
        assert!(run(vec![press(Key::Delete, egui::Modifiers::NONE)]));
        assert!(run(vec![press(Key::Backspace, egui::Modifiers::NONE)]));
    }

    #[test]
    fn a_card_without_an_id_keeps_the_keyboard_focus() {
        let ctx = egui::Context::default();
        let mut card = Id::NULL;
        for frame in 0..4 {
            crate::input::test_frame(&ctx, egui::RawInput::default(), |ui| {
                let shown = Attachment::new("a.pdf").clickable(true).show(ui);
                card = shown.response.id;
                if frame == 0 {
                    shown.response.request_focus();
                } else {
                    assert!(shown.response.has_focus(), "lost in frame {frame}");
                }
            });
        }
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(card));
    }
}
