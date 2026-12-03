//! Markdown and plain text, as gpui-kit's `TextView` renders them:
//! headings that step down gently from the body size, paragraphs with a
//! 12-point gap, inline code on the accent colour, framed code blocks with
//! their language, block quotes behind a bar, lists with painted bullets,
//! rules and tables. The text is selectable across blocks.

mod markdown;

use std::ops::Range;
use std::sync::Arc;

use egui::emath::GuiRounding as _;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Color32, CornerRadius, FontId, Galley, Layout, Margin, Pos2, Rect, Response, Role,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::{Tokens, tokens};
use markdown::{Block, ColumnAlign, Inline, Item, List, Table};

const SEMIBOLD: &str = "inter-semibold";
const BOLD: &str = "inter-bold";

/// The narrowest a table column shrinks to before the table scrolls
/// sideways (gpui-kit's 4 rem).
const COLUMN_FLOOR: f32 = 64.0;

/// Renders Markdown, or plain text, as gpui-kit's `TextView` does.
///
/// The text is selectable (and copyable) across all its blocks. A clicked
/// link opens through [`egui::Context::open_url`] unless
/// [`TextView::open_links`] turns that off; either way the response names
/// it. The parsed document is cached for as long as the same source is
/// shown each frame.
///
/// ```
/// # fn ui(ui: &mut egui::Ui) {
/// use fastframe_ui::TextView;
///
/// ui.add(TextView::markdown("# Notes\n\nSome **bold** text and `code`."));
///
/// let view = TextView::markdown("See [the guide](https://example.com).")
///     .open_links(false)
///     .show(ui);
/// if let Some(url) = view.clicked_link {
///     // open it in the app's own browser pane
/// }
/// # }
/// ```
#[must_use = "add it with `ui.add(view)` or call `show`"]
#[derive(Debug)]
pub struct TextView<'a> {
    source: &'a str,
    markdown: bool,
    selectable: bool,
    open_links: bool,
    text_size: Option<f32>,
    paragraph_gap: f32,
}

/// What a [`TextView`] did this frame.
#[derive(Debug)]
pub struct TextViewResponse {
    /// The response for the whole view.
    pub response: Response,
    /// The URL of the link clicked this frame, if any.
    pub clicked_link: Option<String>,
}

impl<'a> TextView<'a> {
    /// Renders `source` as Markdown.
    pub fn markdown(source: &'a str) -> Self {
        Self {
            source,
            markdown: true,
            selectable: true,
            open_links: true,
            text_size: None,
            paragraph_gap: 12.0,
        }
    }

    /// Shows `source` as it is, line breaks kept, without Markdown.
    pub fn plain(source: &'a str) -> Self {
        Self {
            markdown: false,
            ..Self::markdown(source)
        }
    }

    /// Whether the text can be selected and copied. On by default.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Whether a clicked link opens through [`egui::Context::open_url`].
    /// On by default; turn it off to handle
    /// [`TextViewResponse::clicked_link`] yourself.
    pub fn open_links(mut self, open: bool) -> Self {
        self.open_links = open;
        self
    }

    /// The body text size, in points. Headings, code and tables scale with
    /// it. Defaults to the look's font size.
    pub fn text_size(mut self, points: f32) -> Self {
        self.text_size = Some(points);
        self
    }

    /// The space between blocks, in points (gpui-kit's 0.75 rem, 12).
    pub fn paragraph_gap(mut self, points: f32) -> Self {
        self.paragraph_gap = points;
        self
    }

    /// Shows the text.
    pub fn show(self, ui: &mut Ui) -> TextViewResponse {
        let theme = tokens(ui.ctx());
        let body = self.text_size.unwrap_or(theme.shape.font_size());
        let blocks = if self.markdown {
            parsed(ui.ctx(), self.source)
        } else {
            Arc::new(vec![Block::Paragraph(vec![Inline::Text(
                self.source.to_owned(),
            )])])
        };
        let mut view = View {
            theme: &theme,
            body,
            line: (body * 1.5).round(),
            gap: self.paragraph_gap,
            selectable: self.selectable,
            list_depth: 0,
            clicked: None,
        };
        let response = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                view.blocks(ui, &blocks, 0, theme.foreground, false);
            })
            .response;
        let clicked_link = view.clicked;
        if self.open_links
            && let Some(url) = &clicked_link
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        TextViewResponse {
            response,
            clicked_link,
        }
    }
}

impl egui::Widget for TextView<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}

/// Parses Markdown once per source while it stays on screen.
#[derive(Default)]
struct Parser;

impl egui::cache::ComputerMut<&str, Arc<Vec<Block>>> for Parser {
    fn compute(&mut self, source: &str) -> Arc<Vec<Block>> {
        Arc::new(markdown::parse(source))
    }
}

type ParseCache = egui::cache::FrameCache<Arc<Vec<Block>>, Parser>;

fn parsed(ctx: &egui::Context, source: &str) -> Arc<Vec<Block>> {
    ctx.memory_mut(|memory| memory.caches.cache::<ParseCache>().get(source).clone())
}

/// A heading's size relative to the body, its line height and the gap
/// above it relative to its own size: gpui-kit's `heading_metrics`, where
/// hierarchy comes from weight more than size.
pub(crate) fn heading_metrics(level: u8) -> (f32, f32, f32) {
    match level {
        1 => (1.8, 1.25, 1.1),
        2 => (4.0 / 3.0, 1.35, 1.6),
        3 => (17.0 / 15.0, 1.35, 1.4),
        4 => (1.0, 1.35, 1.4),
        5 => (14.0 / 15.0, 1.35, 1.4),
        _ => (13.0 / 15.0, 1.35, 1.4),
    }
}

/// The gap below a heading, relative to its size.
const HEADING_BOTTOM_GAP: f32 = 0.35;

/// What the previous block was, for the gap above the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Previous {
    Heading,
    Rule,
    Other,
}

/// The space between a block and the one before it, which left `after`
/// below itself: gpui-kit's collapsing margins around headings and rules.
pub(crate) fn space_above(
    block_heading_size: Option<(f32, f32)>,
    is_rule: bool,
    previous: Previous,
    after: f32,
    rule_space: f32,
) -> f32 {
    if let Some((size, section)) = block_heading_size {
        return match previous {
            Previous::Heading => after + size * 0.25,
            Previous::Rule | Previous::Other => after.max(size * section),
        };
    }
    if is_rule {
        return after.max(rule_space);
    }
    after
}

/// An ordered item's label, as gpui-kit numbers them: numbers at the top
/// level, then capital letters, then small ones.
pub(crate) fn ordered_label(start: u32, index: usize, depth: usize) -> String {
    let ordinal = start as usize + index;
    if depth == 0 || start == 0 {
        return format!("{ordinal}.");
    }
    let first = if depth == 1 { b'A' } else { b'a' };
    let mut remaining = ordinal;
    let mut letters = Vec::new();
    while remaining > 0 {
        remaining -= 1;
        letters.push((first + (remaining % 26) as u8) as char);
        remaining /= 26;
    }
    letters.iter().rev().collect::<String>() + "."
}

/// Column widths that fit `available`: the natural widths when they fit,
/// otherwise each column shrunk in proportion to how far it sits above
/// `floor`, and never below it (the table then scrolls).
pub(crate) fn fit_columns(natural: &[f32], available: f32, floor: f32) -> Vec<f32> {
    let total: f32 = natural.iter().sum();
    if total <= available {
        return natural.to_vec();
    }
    let floors: Vec<f32> = natural.iter().map(|width| width.min(floor)).collect();
    let floor_total: f32 = floors.iter().sum();
    if floor_total >= available {
        return floors;
    }
    let ratio = (available - floor_total) / (total - floor_total);
    natural
        .iter()
        .zip(floors)
        .map(|(width, floor)| (floor + (width - floor) * ratio).floor())
        .collect()
}

/// The text style a run of inline spans starts from.
struct Font {
    size: f32,
    families: &'static [&'static str],
    color: Color32,
    line_height: f32,
}

/// Inline spans laid out, with where their links and code spans are.
struct Laid {
    galley: Arc<Galley>,
    /// Character ranges and URLs, outer links before the links inside them.
    links: Vec<(Range<usize>, String)>,
    code: Vec<Range<usize>>,
}

#[derive(Clone, Copy, Default)]
struct Span {
    strong: bool,
    emphasis: bool,
    strike: bool,
    code: bool,
    link: Option<usize>,
}

/// Builds a layout job from inline spans.
struct JobBuilder<'f> {
    ctx: &'f egui::Context,
    theme: &'f Tokens,
    font: &'f Font,
    hovered: Option<usize>,
    job: LayoutJob,
    chars: usize,
    links: Vec<(Range<usize>, String)>,
    code: Vec<Range<usize>>,
}

/// The first of `families` the app registered, or the proportional font.
fn font_id(ctx: &egui::Context, size: f32, families: &[&str]) -> FontId {
    ctx.fonts(|fonts| {
        let known = &fonts.definitions().families;
        families
            .iter()
            .map(|name| egui::FontFamily::Name((*name).into()))
            .find(|family| known.contains_key(family))
            .map_or_else(
                || FontId::proportional(size),
                |family| FontId::new(size, family),
            )
    })
}

impl JobBuilder<'_> {
    fn append(&mut self, inlines: &[Inline], span: Span) {
        for inline in inlines {
            match inline {
                Inline::Text(text) => self.push(text, span),
                Inline::Code(text) => self.push(text, Span { code: true, ..span }),
                Inline::Emphasis(children) => self.append(
                    children,
                    Span {
                        emphasis: true,
                        ..span
                    },
                ),
                Inline::Strong(children) => self.append(
                    children,
                    Span {
                        strong: true,
                        ..span
                    },
                ),
                Inline::Strike(children) => self.append(
                    children,
                    Span {
                        strike: true,
                        ..span
                    },
                ),
                Inline::Link { url, content } => {
                    let index = self.links.len();
                    self.links.push((self.chars..self.chars, url.clone()));
                    self.append(
                        content,
                        Span {
                            link: Some(index),
                            ..span
                        },
                    );
                    self.links[index].0.end = self.chars;
                }
                Inline::Image { url, alt } => {
                    let index = self.links.len();
                    self.links.push((self.chars..self.chars, url.clone()));
                    let text = if alt.is_empty() { url } else { alt };
                    self.push(
                        text,
                        Span {
                            link: Some(index),
                            ..span
                        },
                    );
                    self.links[index].0.end = self.chars;
                }
                Inline::SoftBreak => self.push(" ", span),
                Inline::HardBreak => self.push("\n", span),
            }
        }
    }

    fn push(&mut self, text: &str, span: Span) {
        if text.is_empty() {
            return;
        }
        let font = self.font;
        let color = match span.link {
            Some(index) if self.hovered == Some(index) => self.theme.link.hover,
            Some(_) => self.theme.link.rest,
            None => font.color,
        };
        let line = |color: Color32, on: bool| {
            if on {
                Stroke::new(1.0, color)
            } else {
                Stroke::NONE
            }
        };
        let count = text.chars().count();
        let format = if span.code {
            self.code.push(self.chars..self.chars + count);
            TextFormat {
                font_id: FontId::monospace(font.size * 0.875),
                color,
                valign: Align::Center,
                underline: line(color, span.link.is_some()),
                strikethrough: line(color, span.strike),
                ..Default::default()
            }
        } else {
            let font_id = if span.strong {
                font_id(self.ctx, font.size, &[BOLD, SEMIBOLD])
            } else {
                font_id(self.ctx, font.size, font.families)
            };
            TextFormat {
                font_id,
                color,
                line_height: Some(font.line_height),
                valign: Align::Center,
                italics: span.emphasis,
                underline: line(color, span.link.is_some()),
                strikethrough: line(color, span.strike),
                ..Default::default()
            }
        };
        self.job.append(text, 0.0, format);
        self.chars += count;
    }
}

/// The rectangles, relative to the galley, that cover the characters in
/// `range`: one per row it touches.
fn char_rects(galley: &Galley, range: &Range<usize>) -> Vec<Rect> {
    let mut rects = Vec::new();
    let mut index = 0;
    for row in &galley.rows {
        let mut run: Option<Rect> = None;
        for (offset, glyph) in row.row.glyphs.iter().enumerate() {
            if range.contains(&(index + offset)) {
                let rect = Rect::from_min_size(
                    glyph.pos - vec2(0.0, glyph.font_ascent),
                    vec2(glyph.advance_width, glyph.font_height),
                )
                .translate(row.pos.to_vec2());
                run = Some(run.map_or(rect, |run| run.union(rect)));
            }
        }
        rects.extend(run);
        index += row.row.glyphs.len() + usize::from(row.ends_with_newline);
    }
    rects
}

/// The innermost link under `point`, a position relative to the galley.
fn link_at(laid: &Laid, point: Vec2) -> Option<usize> {
    let point = point.to_pos2();
    laid.links
        .iter()
        .enumerate()
        .rev()
        .find(|(_, (range, _))| {
            char_rects(&laid.galley, range)
                .iter()
                .any(|rect| rect.expand(1.0).contains(point))
        })
        .map(|(index, _)| index)
}

/// Draws Markdown blocks.
struct View<'t> {
    theme: &'t Tokens,
    body: f32,
    line: f32,
    gap: f32,
    selectable: bool,
    list_depth: usize,
    clicked: Option<String>,
}

impl View<'_> {
    fn layout(
        &self,
        ui: &Ui,
        inlines: &[Inline],
        font: &Font,
        width: f32,
        hovered: Option<usize>,
    ) -> Laid {
        let mut job = LayoutJob::default();
        job.wrap.max_width = width;
        let mut builder = JobBuilder {
            ctx: ui.ctx(),
            theme: self.theme,
            font,
            hovered,
            job,
            chars: 0,
            links: Vec::new(),
            code: Vec::new(),
        };
        builder.append(inlines, Span::default());
        let JobBuilder {
            job, links, code, ..
        } = builder;
        let galley = crate::bidi::reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)));
        Laid {
            galley,
            links,
            code,
        }
    }

    fn sense(&self, ui: &Ui, links: bool) -> Sense {
        if self.selectable {
            if ui.input(|input| input.has_touch_screen()) {
                Sense::CLICK
            } else {
                Sense::CLICK | Sense::DRAG
            }
        } else if links {
            Sense::CLICK
        } else {
            Sense::HOVER
        }
    }

    /// Lays out and shows a run of inline spans at the cursor.
    fn text(&mut self, ui: &mut Ui, inlines: &[Inline], font: &Font, role: Role) {
        let width = ui.available_width().max(1.0);
        let laid = self.layout(ui, inlines, font, width, None);
        let sense = self.sense(ui, !laid.links.is_empty());
        let (rect, response) = ui.allocate_exact_size(laid.galley.size(), sense);
        self.finish(ui, inlines, font, width, laid, rect.min, &response, role);
    }

    /// Paints laid-out text at `pos`, with link hover and clicks.
    #[allow(clippy::too_many_arguments, reason = "one private drawing step")]
    fn finish(
        &mut self,
        ui: &mut Ui,
        inlines: &[Inline],
        font: &Font,
        width: f32,
        laid: Laid,
        pos: Pos2,
        response: &Response,
        role: Role,
    ) {
        let text = laid.galley.text().to_owned();
        response.widget_info(|| WidgetInfo::labeled(role, ui.is_enabled(), &text));
        if !ui.is_rect_visible(response.rect) {
            return;
        }
        let hovered = response
            .hover_pos()
            .and_then(|pointer| link_at(&laid, pointer - pos));
        let laid = if hovered.is_some() {
            self.layout(ui, inlines, font, width, hovered)
        } else {
            laid
        };
        if hovered.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked()
            && let Some(pointer) = response.interact_pointer_pos()
            && let Some(index) = link_at(&laid, pointer - pos)
        {
            self.clicked = Some(laid.links[index].1.clone());
        }
        let painter = ui.painter();
        let pixels = ui.ctx().pixels_per_point();
        for range in &laid.code {
            for rect in char_rects(&laid.galley, range) {
                let rect = rect
                    .translate(pos.to_vec2())
                    .expand2(vec2(2.0, 0.0))
                    .round_to_pixels(pixels);
                painter.rect_filled(rect, self.theme.shape.radius * 0.5, self.theme.accent);
            }
        }
        if self.selectable {
            egui::text_selection::LabelSelectionState::label_text_selection(
                ui,
                response,
                pos,
                laid.galley,
                font.color,
                Stroke::NONE,
            );
        } else {
            painter.galley(pos, laid.galley, font.color);
        }
    }

    fn body_font(&self, color: Color32) -> Font {
        Font {
            size: self.body,
            families: &[],
            color,
            line_height: self.line,
        }
    }

    fn rule_space(&self) -> f32 {
        (self.body * 1.6).round()
    }

    /// Shows `blocks` one under the other. `depth` counts the containers
    /// around them; `tight` is set inside a tight list's items, where
    /// blocks other than code sit flush.
    fn blocks(&mut self, ui: &mut Ui, blocks: &[Block], depth: usize, color: Color32, tight: bool) {
        let mut previous: Option<(Previous, f32)> = None;
        for block in blocks {
            if let Some((kind, after)) = previous {
                let heading = match block {
                    Block::Heading { level, .. } if depth == 0 => {
                        let (scale, _, section) = heading_metrics(*level);
                        Some((self.body * scale, section))
                    }
                    _ => None,
                };
                let space = space_above(
                    heading,
                    matches!(block, Block::Rule),
                    kind,
                    after,
                    self.rule_space(),
                );
                ui.add_space(space.round());
            }
            let after = self.block(ui, block, depth, color);
            let after = if tight && !matches!(block, Block::Code { .. }) {
                0.0
            } else {
                after
            };
            let kind = match block {
                Block::Heading { .. } => Previous::Heading,
                Block::Rule => Previous::Rule,
                _ => Previous::Other,
            };
            previous = Some((kind, after));
        }
    }

    /// Shows one block and returns the space it wants below itself.
    fn block(&mut self, ui: &mut Ui, block: &Block, depth: usize, color: Color32) -> f32 {
        match block {
            Block::Heading { level, content } => {
                let (scale, line_height, _) = heading_metrics(*level);
                let size = self.body * scale;
                let font = Font {
                    size,
                    families: &[SEMIBOLD, BOLD],
                    color: if *level >= 6 {
                        self.theme.muted_foreground
                    } else {
                        color
                    },
                    line_height: (size * line_height).round(),
                };
                self.text(ui, content, &font, Role::Heading);
                size * HEADING_BOTTOM_GAP
            }
            Block::Paragraph(content) => {
                let font = self.body_font(color);
                self.text(ui, content, &font, Role::Label);
                self.gap
            }
            Block::Code { lang, text } => {
                self.code_block(ui, lang.as_deref(), text);
                self.gap
            }
            Block::Quote(children) => {
                self.quote(ui, children, depth);
                self.gap
            }
            Block::List(list) => {
                self.list(ui, list, depth, color);
                self.gap
            }
            Block::Rule => {
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(vec2(width, 1.0), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, self.theme.border);
                self.rule_space()
            }
            Block::Table(table) => {
                self.table(ui, table);
                self.gap
            }
        }
    }

    fn code_block(&mut self, ui: &mut Ui, lang: Option<&str>, text: &str) {
        let theme = self.theme;
        let size = (self.body - 1.0).max(1.0);
        let top: i8 = if lang.is_some() { 28 } else { 14 };
        let frame = egui::Frame::new()
            .fill(theme.muted)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(theme.shape.radius)
            .inner_margin(Margin {
                left: 16,
                right: 16,
                top,
                bottom: 14,
            });
        let frame = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut job = LayoutJob::single_section(
                text.to_owned(),
                TextFormat {
                    font_id: FontId::monospace(size),
                    color: theme.foreground,
                    line_height: Some((size * 1.6).round()),
                    valign: Align::Center,
                    ..Default::default()
                },
            );
            job.wrap.max_width = ui.available_width().max(1.0);
            let galley = crate::bidi::reorder(ui.fonts_mut(|fonts| fonts.layout_job(job)));
            let sense = self.sense(ui, false);
            let (rect, response) = ui.allocate_exact_size(galley.size(), sense);
            let label = galley.text().to_owned();
            response.widget_info(|| WidgetInfo::labeled(Role::Code, ui.is_enabled(), &label));
            if self.selectable {
                egui::text_selection::LabelSelectionState::label_text_selection(
                    ui,
                    &response,
                    rect.min,
                    galley,
                    theme.foreground,
                    Stroke::NONE,
                );
            } else {
                ui.painter().galley(rect.min, galley, theme.foreground);
            }
        });
        if let Some(lang) = lang {
            let rect = frame.response.rect;
            let galley = ui.painter().layout_no_wrap(
                lang.to_owned(),
                font_id(ui.ctx(), 12.0, &[]),
                theme.muted_foreground,
            );
            let pos = pos2(rect.right() - 12.0 - galley.size().x, rect.top() + 7.0);
            ui.painter().galley(pos, galley, theme.muted_foreground);
        }
    }

    fn quote(&mut self, ui: &mut Ui, children: &[Block], depth: usize) {
        let pad = (self.body * 0.9).round() as i8;
        let muted = self.theme.muted_foreground;
        let response = egui::Frame::new()
            .inner_margin(Margin {
                left: pad + 2,
                ..Margin::ZERO
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.blocks(ui, children, depth + 1, muted, false);
            })
            .response;
        let rect = response.rect;
        ui.painter().rect_filled(
            Rect::from_min_max(rect.min, pos2(rect.left() + 2.0, rect.bottom())),
            0.0,
            self.theme.border,
        );
    }

    fn list(&mut self, ui: &mut Ui, list: &List, depth: usize, color: Color32) {
        let indent = (self.body * 1.4).round();
        let list_depth = self.list_depth;
        self.list_depth += 1;
        for (index, item) in list.items.iter().enumerate() {
            if index > 0 {
                ui.add_space(if list.tight {
                    (self.body * 0.25).round()
                } else {
                    self.gap
                });
            }
            self.item(ui, list, item, index, indent, list_depth, depth, color);
        }
        self.list_depth -= 1;
    }

    #[allow(clippy::too_many_arguments, reason = "one private drawing step")]
    fn item(
        &mut self,
        ui: &mut Ui,
        list: &List,
        item: &Item,
        index: usize,
        indent: f32,
        list_depth: usize,
        depth: usize,
        color: Color32,
    ) {
        let theme = self.theme;
        const BOX: f32 = 15.0;
        let marker_width = if item.task.is_some() {
            BOX + 8.0
        } else {
            indent
        };
        let available = ui.available_rect_before_wrap();
        let top = available.top();
        let left = available.left();
        let content = Rect::from_min_max(pos2(left + marker_width, top), available.max);
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(content)
                .layout(Layout::top_down(Align::Min)),
        );
        child.spacing_mut().item_spacing = Vec2::ZERO;
        let item_color = if item.task == Some(true) {
            theme.muted_foreground
        } else {
            color
        };
        self.blocks(&mut child, &item.blocks, depth + 1, item_color, list.tight);
        let used = child.min_rect();
        let bottom = used.bottom().max(top + self.line);
        let painter = ui.painter();
        let middle = top + self.line / 2.0;
        let marker_right = left + marker_width - (indent * 0.3).round();
        let muted = theme.muted_foreground;
        match item.task {
            Some(done) => {
                let rect =
                    Rect::from_min_size(pos2(left, (middle - BOX / 2.0).round()), Vec2::splat(BOX));
                if done {
                    painter.rect_filled(rect, 4.0, theme.link.rest);
                    crate::alert::icons::check(painter, rect.shrink(1.5), theme.background);
                } else {
                    painter.rect_stroke(rect, 4.0, Stroke::new(1.5, muted), StrokeKind::Inside);
                }
            }
            None if list.ordered => {
                let label = ordered_label(list.start, index, list_depth);
                let galley =
                    painter.layout_no_wrap(label, font_id(ui.ctx(), self.body, &[]), muted);
                let pos = pos2(
                    marker_right - galley.size().x,
                    crate::paint::text_top(ui.ctx(), middle, &galley).round(),
                );
                painter.galley(pos, galley, muted);
            }
            None => paint_bullet(
                painter,
                pos2(marker_right, middle),
                self.body,
                list_depth,
                muted,
            ),
        }
        ui.advance_cursor_after_rect(Rect::from_min_max(
            pos2(left, top),
            pos2(used.right().max(left + marker_width), bottom),
        ));
    }

    fn table(&mut self, ui: &mut Ui, table: &Table) {
        let theme = self.theme;
        let size = self.body * 14.0 / 15.0;
        let font = Font {
            size,
            families: &[],
            color: theme.foreground,
            line_height: (size * 1.5).round(),
        };
        // gpui-kit's header row keeps the body weight on a muted fill.
        let head_font = Font {
            families: &[],
            ..font
        };
        let rows: Vec<&Vec<Vec<Inline>>> =
            std::iter::once(&table.head).chain(&table.rows).collect();
        let columns = table.align.len();
        let padding = vec2(12.0, 7.0);
        let mut natural = vec![0.0f32; columns];
        for (row_index, row) in rows.iter().enumerate() {
            let font = if row_index == 0 { &head_font } else { &font };
            for (column, cell) in row.iter().enumerate() {
                let laid = self.layout(ui, cell, font, f32::INFINITY, None);
                natural[column] =
                    natural[column].max(laid.galley.size().x.ceil() + 2.0 * padding.x);
            }
        }
        let widths = fit_columns(
            &natural,
            (ui.available_width() - 2.0).max(0.0),
            COLUMN_FLOOR,
        );
        egui::ScrollArea::horizontal()
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let mut laid_rows = Vec::with_capacity(rows.len());
                for (row_index, row) in rows.iter().enumerate() {
                    let font = if row_index == 0 { &head_font } else { &font };
                    let cells: Vec<Laid> = row
                        .iter()
                        .zip(&widths)
                        .map(|(cell, width)| {
                            self.layout(ui, cell, font, (width - 2.0 * padding.x).max(1.0), None)
                        })
                        .collect();
                    let height = cells
                        .iter()
                        .map(|laid| laid.galley.size().y)
                        .fold(font.line_height, f32::max)
                        + 2.0 * padding.y;
                    laid_rows.push((cells, height.round()));
                }
                let total = vec2(
                    widths.iter().sum::<f32>() + 2.0,
                    laid_rows.iter().map(|(_, height)| height).sum::<f32>() + 2.0,
                );
                let (rect, _) = ui.allocate_exact_size(total, Sense::hover());
                let radius = theme.shape.radius;
                let inner = rect.shrink(1.0);
                if let Some((_, head_height)) = laid_rows.first() {
                    let inset = (radius - 1.0).max(0.0) as u8;
                    ui.painter().rect_filled(
                        Rect::from_min_size(inner.min, vec2(inner.width(), *head_height)),
                        CornerRadius {
                            nw: inset,
                            ne: inset,
                            sw: 0,
                            se: 0,
                        },
                        theme.muted,
                    );
                }
                let mut y = inner.top();
                let row_count = laid_rows.len();
                for (row_index, (cells, height)) in laid_rows.into_iter().enumerate() {
                    let font = if row_index == 0 { &head_font } else { &font };
                    let mut x = inner.left();
                    let row = rows[row_index];
                    for (column, laid) in cells.into_iter().enumerate() {
                        let width = widths[column];
                        let cell = Rect::from_min_size(pos2(x, y), vec2(width, height));
                        let text_width = laid.galley.size().x;
                        let slack = (width - 2.0 * padding.x - text_width).max(0.0);
                        let offset = match table.align[column] {
                            ColumnAlign::Center => (slack / 2.0).round(),
                            ColumnAlign::Right => slack,
                            ColumnAlign::None | ColumnAlign::Left => 0.0,
                        };
                        let pos = cell.min + padding + vec2(offset, 0.0);
                        let text_rect = Rect::from_min_size(pos, laid.galley.size());
                        let sense = self.sense(ui, !laid.links.is_empty());
                        let id = ui.scope_id().with(("text-view-cell", row_index, column));
                        let response = ui.interact(text_rect, id, sense);
                        self.finish(
                            ui,
                            &row[column],
                            font,
                            (width - 2.0 * padding.x).max(1.0),
                            laid,
                            pos,
                            &response,
                            Role::Cell,
                        );
                        if column + 1 < columns {
                            ui.painter().vline(
                                cell.right() - 0.5,
                                cell.y_range(),
                                Stroke::new(1.0, theme.border),
                            );
                        }
                        x += width;
                    }
                    y += height;
                    if row_index + 1 < row_count {
                        ui.painter().hline(
                            inner.x_range(),
                            y - 0.5,
                            Stroke::new(1.0, theme.border),
                        );
                    }
                }
                ui.painter().rect_stroke(
                    rect,
                    radius,
                    Stroke::new(1.0, theme.border),
                    StrokeKind::Inside,
                );
            });
    }
}

/// gpui-kit's bullets by depth (`•`, `◦`, `▪`, `‣`, `⁃`), painted so they
/// never depend on the font, with their right edge at `right`.
fn paint_bullet(
    painter: &egui::Painter,
    right_middle: Pos2,
    body: f32,
    depth: usize,
    color: Color32,
) {
    let radius = (body * 0.16).max(1.5);
    let center = pos2(right_middle.x - radius - 1.0, right_middle.y);
    match depth {
        0 => {
            painter.circle_filled(center, radius, color);
        }
        1 => {
            painter.circle_stroke(center, radius - 0.5, Stroke::new(1.0, color));
        }
        2 => {
            painter.rect_filled(
                Rect::from_center_size(center, Vec2::splat(radius * 2.0)),
                0.0,
                color,
            );
        }
        3 => {
            let points = vec![
                pos2(center.x - radius, center.y - radius * 1.2),
                pos2(center.x + radius, center.y),
                pos2(center.x - radius, center.y + radius * 1.2),
            ];
            painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
        }
        _ => {
            painter.rect_filled(
                Rect::from_center_size(center, vec2(radius * 2.4, 1.5)),
                0.0,
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_step_down_from_the_body_size() {
        let sizes: Vec<f32> = (1..=6).map(|level| heading_metrics(level).0).collect();
        assert!(sizes.windows(2).all(|pair| pair[0] > pair[1]));
        assert_eq!(heading_metrics(4).0, 1.0);
    }

    #[test]
    fn margins_collapse_around_headings_and_rules() {
        // After a paragraph's 12-point gap, a 24-point heading with a 1.1
        // section gap sits 26.4 points down.
        let heading = Some((24.0, 1.1));
        assert!((space_above(heading, false, Previous::Other, 12.0, 22.4) - 26.4).abs() < 1e-4);
        // Straight after another heading, it adds a quarter of its size.
        assert_eq!(
            space_above(heading, false, Previous::Heading, 5.0, 22.4),
            11.0
        );
        // A rule keeps its own space, or the larger gap above it.
        assert_eq!(space_above(None, true, Previous::Other, 12.0, 22.4), 22.4);
        assert_eq!(space_above(None, false, Previous::Other, 12.0, 22.4), 12.0);
    }

    #[test]
    fn ordered_labels_turn_to_letters_when_nested() {
        assert_eq!(ordered_label(1, 0, 0), "1.");
        assert_eq!(ordered_label(3, 2, 0), "5.");
        assert_eq!(ordered_label(1, 0, 1), "A.");
        assert_eq!(ordered_label(1, 26, 1), "AA.");
        assert_eq!(ordered_label(1, 1, 2), "b.");
        assert_eq!(ordered_label(0, 0, 2), "0.");
    }

    #[test]
    fn columns_shrink_in_proportion_and_stop_at_the_floor() {
        assert_eq!(fit_columns(&[100.0, 50.0], 200.0, 64.0), vec![100.0, 50.0]);
        let fitted = fit_columns(&[200.0, 100.0], 200.0, 64.0);
        assert!(fitted.iter().sum::<f32>() <= 200.0);
        assert!(fitted[0] > fitted[1]);
        assert!(fitted.iter().all(|width| *width >= 64.0));
        assert_eq!(fit_columns(&[200.0, 200.0], 100.0, 64.0), vec![64.0, 64.0]);
        assert_eq!(fit_columns(&[200.0, 30.0], 150.0, 64.0)[1], 30.0);
    }

    #[test]
    fn the_parsed_document_is_cached_per_source() {
        let ctx = egui::Context::default();
        let first = parsed(&ctx, "# a");
        let second = parsed(&ctx, "# a");
        assert!(Arc::ptr_eq(&first, &second));
        assert!(!Arc::ptr_eq(&first, &parsed(&ctx, "# b")));
    }

    #[test]
    fn link_and_code_ranges_follow_the_text() {
        let ctx = egui::Context::default();
        let mut found = None;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let theme = tokens(ui.ctx());
            let view = View {
                theme: &theme,
                body: 14.0,
                line: 21.0,
                gap: 12.0,
                selectable: true,
                list_depth: 0,
                clicked: None,
            };
            let inlines = markdown::inlines("a `b` [cd](u) e");
            let font = view.body_font(theme.foreground);
            let laid = view.layout(ui, &inlines, &font, 400.0, None);
            let rects = char_rects(&laid.galley, &laid.links[0].0);
            let hit = link_at(&laid, rects[0].center().to_vec2());
            found = Some((
                laid.code.clone(),
                laid.links[0].0.clone(),
                hit,
                laid.galley.text().to_owned(),
            ));
        });
        output.textures_delta.clear();
        let (code, link, hit, text) = found.expect("a frame ran");
        assert_eq!(text, "a b cd e");
        assert_eq!(code, vec![2..3]);
        assert_eq!(link, 4..6);
        assert_eq!(hit, Some(0));
    }

    #[test]
    fn a_document_lays_out_its_blocks_top_to_bottom() {
        let source = "# Title\n\nA paragraph with **bold** text.\n\n- one\n- two\n\n> quoted\n\n```rust\nlet x = 1;\n```\n\n---\n\n| a | b |\n|---|--:|\n| 1 | 2 |";
        let mut heights = Vec::new();
        crate::test_ui(|ui| {
            let short = ui.add(TextView::markdown("# Title")).rect.height();
            let full = ui.add(TextView::markdown(source)).rect.height();
            let plain = ui.add(TextView::plain("one\ntwo")).rect.height();
            heights = vec![short, full, plain];
        });
        assert!(heights[0] > 0.0);
        assert!(heights[1] > heights[0] * 5.0, "{heights:?}");
        assert_eq!(heights[2], 42.0, "two lines of 14-point text");
    }

    #[test]
    fn an_empty_document_takes_no_height() {
        let mut height = None;
        crate::test_ui(|ui| height = Some(ui.add(TextView::markdown("")).rect.height()));
        assert_eq!(height, Some(0.0));
    }
}
