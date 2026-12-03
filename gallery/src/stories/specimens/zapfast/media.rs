//! Media and audio: the recording strip, video controls, the image viewer,
//! the cropper, the QR code and the link preview card.

use eframe::egui;
use egui::{
    Align, Color32, CornerRadius, Layout, Rect, Sense, Stroke, StrokeKind, UiBuilder, Vec2, pos2,
    vec2,
};
use fastframe_fonts::Weight;
use fastframe_ui::Icon;

use super::{
    Palette, circle_button, icon_button, line, medium, next_frame, paint_icon, pill_button,
    regular, semibold, soft_button, text,
};
use crate::stories::{State as Gallery, Story, section};

pub(super) const RECORDING: Story = Story {
    name: "Recording waveform",
    slug: "zapfast-recording-waveform",
    description: "The strip that replaces the composer while a voice message records: discard, a pulsing light, the time, recent levels flowing in from the right, and send. From ZapFast, ui/conversation.rs:11574.",
    show: show_recording,
};

pub(super) const MEDIA_CONTROLS: Story = Story {
    name: "Media controls overlay",
    slug: "zapfast-media-controls",
    description: "White controls on a dark scrim along a playing video (play, time, seek, speed, sound, expand), and the time and ticks on a soft scrim in a picture's corner. From ZapFast, ui/conversation.rs:10790 and :6564.",
    show: show_media_controls,
};

pub(super) const LIGHTBOX: Story = Story {
    name: "Image viewer",
    slug: "zapfast-lightbox",
    description: "A full-window picture viewer: header actions and zoom, the picture fitted or zoomed and dragged, previous and next on hover, and the album strip. From ZapFast, ui/image_preview.rs:35.",
    show: show_lightbox,
};

pub(super) const CROPPER: Story = Story {
    name: "Image cropper",
    slug: "zapfast-cropper",
    description: "Crops and turns a picture before it is sent: a crop rectangle with eight handles and their cursors, the rest shaded, quarter turns. From ZapFast, ui/image_editor.rs:45.",
    show: show_cropper,
};

pub(super) const QR_CODE: Story = Story {
    name: "QR code",
    slug: "zapfast-qr-code",
    description: "A vector-painted QR code with its quiet zone, whole device pixels per module so it stays sharp at any zoom. From ZapFast, qr.rs:26.",
    show: show_qr,
};

pub(super) const LINK_PREVIEW: Story = Story {
    name: "Link preview card",
    slug: "zapfast-link-preview",
    description: "A link's card inside a message: a thumbnail, the title, two lines of description and the domain, at a fixed width. From ZapFast, ui/conversation.rs:9946.",
    show: show_link_preview,
};

/// What the media specimens keep between frames.
pub(super) struct State {
    recording_since: Option<f64>,
    sent: u32,
    video: Video,
    viewer: Viewer,
    crop: Crop,
    previews_opened: u32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            recording_since: None,
            sent: 0,
            video: Video::default(),
            viewer: Viewer {
                open: true,
                index: 0,
                zoom: None,
                closed_by: "",
            },
            crop: Crop::default(),
            previews_opened: 0,
        }
    }
}

// --- Recording waveform ----------------------------------------------------

/// Made-up microphone levels: a voice-like envelope of two slow waves and a
/// fast flutter, from 0 to about 0.25 as the recorder reports them.
fn level(at: f64) -> f32 {
    let syllables = (0.5 + 0.5 * (at * 7.3).sin()) * (0.5 + 0.5 * (at * 2.1 + 1.0).sin());
    let flutter = 0.75 + 0.25 * (at * 41.0).sin() * (at * 17.0).cos();
    (syllables * flutter * 0.26) as f32
}

fn show_recording(ui: &mut egui::Ui, state: &mut Gallery) {
    let state = &mut state.specimens.zapfast.media;
    let palette = Palette::of(ui);
    let now = ui.input(|input| input.time);
    let since = *state.recording_since.get_or_insert(now);
    section(ui, "Recording", |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(560.0));
            if let Some(change) = recording_strip(ui, &palette, now - since, true) {
                if change {
                    state.sent += 1;
                }
                state.recording_since = Some(now);
            }
            ui.add_space(6.0);
            text(
                ui,
                format!("Discard or send to start again. Sent: {}", state.sent),
                regular(12.5),
                palette.secondary,
            );
        });
    });
    section(ui, "While the microphone wakes", |ui| {
        ui.vertical(|ui| {
            ui.set_width(ui.available_width().min(560.0));
            recording_strip(ui, &palette, 0.0, false);
        });
    });
    section(ui, "Narrow", |ui| {
        ui.vertical(|ui| {
            ui.set_width(260.0);
            recording_strip(ui, &palette, now - since, true);
        });
    });
}

/// Draws the strip; `Some(true)` when Send was pressed, `Some(false)` when
/// Discard was.
fn recording_strip(
    ui: &mut egui::Ui,
    palette: &Palette,
    elapsed: f64,
    listening: bool,
) -> Option<bool> {
    let mut pressed = None;
    let row_height = 40.0;
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), row_height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if circle_button(
                ui,
                Icon::Trash,
                row_height,
                (palette.surface, palette.surface_hover),
                palette.secondary,
                "Discard",
            )
            .clicked()
            {
                pressed = Some(false);
            }
            // The light pulses red once sound arrives.
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
            let light = if listening {
                let pulse = 0.55 + 0.45 * (elapsed as f32 * 3.0).sin().abs();
                palette.danger.gamma_multiply(pulse)
            } else {
                palette.secondary.gamma_multiply(0.5)
            };
            ui.painter().circle_filled(dot.center(), 5.0, light);
            let seconds = elapsed as u32;
            text(
                ui,
                format!("{}:{:02}", seconds / 60, seconds % 60),
                Weight::Medium.font_id(14.0),
                palette.text,
            );
            // Recent levels, newest on the right against send.
            let spacing = ui.spacing().item_spacing.x;
            let wave_width = (ui.available_width() - row_height - spacing).max(0.0);
            let (rect, _) = ui.allocate_exact_size(vec2(wave_width, 28.0), Sense::hover());
            if listening && ui.is_rect_visible(rect) {
                let pitch = 3.0;
                let count = (rect.width() / pitch).floor() as usize;
                // Twenty levels a second, as the recorder hands them over.
                let newest = (elapsed * 20.0).floor() as usize;
                let shown = count.min(newest);
                for index in 0..shown {
                    let age = shown - index;
                    let at = (newest - age) as f64 / 20.0;
                    let height = 2.0_f32 + (level(at) * 4.0).min(1.0) * 24.0;
                    let x = rect.right() - age as f32 * pitch + 1.0;
                    ui.painter().rect_filled(
                        Rect::from_center_size(pos2(x, rect.center().y), vec2(2.0, height)),
                        1.0,
                        palette.accent,
                    );
                }
                next_frame(ui);
            }
            if circle_button(
                ui,
                Icon::ArrowUp,
                row_height,
                (palette.accent, palette.accent_hover),
                palette.on_accent,
                "Send",
            )
            .clicked()
            {
                pressed = Some(true);
            }
        },
    );
    pressed
}

// --- Media controls --------------------------------------------------------

/// A made-up clip's playback.
struct Video {
    playing: bool,
    muted: bool,
    expanded: bool,
    speed: usize,
    /// Where it is, in seconds.
    position: f64,
    /// When it was last advanced.
    last: Option<f64>,
}

impl Default for Video {
    fn default() -> Self {
        Self {
            playing: false,
            muted: false,
            expanded: false,
            speed: 0,
            position: 14.0,
            last: None,
        }
    }
}

const CLIP_SECONDS: f64 = 48.0;
const SPEEDS: [(f64, &str); 3] = [(1.0, "1×"), (1.5, "1.5×"), (2.0, "2×")];

fn show_media_controls(ui: &mut egui::Ui, state: &mut Gallery) {
    let zapfast = &mut state.specimens.zapfast;
    let palette = Palette::of(ui);
    let picture = zapfast.pictures.get(ui.ctx())[1].id();
    let video = &mut zapfast.media.video;
    let now = ui.input(|input| input.time);
    if video.playing {
        let last = video.last.unwrap_or(now);
        video.position += (now - last) * SPEEDS[video.speed].0;
        if video.position >= CLIP_SECONDS {
            video.position = 0.0;
            video.playing = false;
        }
    }
    video.last = Some(now);
    section(ui, "Video controls", |ui| {
        let size = if video.expanded {
            vec2(560.0, 340.0)
        } else {
            vec2(380.0, 232.0)
        };
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        egui::Image::from_texture((picture, size))
            .corner_radius(6.0)
            .paint_at(ui, rect);
        video_controls(ui, video, palette.accent, rect);
        if video.playing {
            next_frame(ui);
        }
    });
    section(ui, "Time over a picture", |ui| {
        for (index, (time, own)) in [("12:41", true), ("09:03", false)].into_iter().enumerate() {
            let size = vec2(220.0, 150.0);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let texture = zapfast.pictures.get(ui.ctx())[3 + index].id();
            egui::Image::from_texture((texture, size))
                .corner_radius(6.0)
                .paint_at(ui, rect);
            footer_over_picture(ui, rect, time, own);
        }
    });
}

/// Play/pause, the time, a seek bar, the speed, sound, and the switch
/// between the message and the whole window, along the bottom of `rect`.
fn video_controls(ui: &mut egui::Ui, video: &mut Video, accent: Color32, rect: Rect) {
    let bar = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 32.0), rect.max);
    ui.painter().rect_filled(
        bar,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 6,
            se: 6,
        },
        Color32::from_black_alpha(150),
    );
    let id = ui.scope_id().with("zapfast-video-controls");
    let toggle = Rect::from_center_size(pos2(bar.left() + 18.0, bar.center().y), Vec2::splat(26.0));
    paint_icon(
        ui,
        if video.playing {
            Icon::Pause
        } else {
            Icon::Play
        },
        toggle,
        16.0,
        Color32::WHITE,
    );
    if ui
        .interact(toggle, id.with("toggle"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if video.playing { "Pause" } else { "Play" })
        .clicked()
    {
        video.playing = !video.playing;
    }
    let window =
        Rect::from_center_size(pos2(bar.right() - 18.0, bar.center().y), Vec2::splat(26.0));
    paint_icon(
        ui,
        if video.expanded {
            Icon::Minimize
        } else {
            Icon::Maximize
        },
        window,
        16.0,
        Color32::WHITE,
    );
    if ui
        .interact(window, id.with("window"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if video.expanded {
            "Back to the message (Esc)"
        } else {
            "Fill the window"
        })
        .clicked()
    {
        video.expanded = !video.expanded;
    }
    let sound = Rect::from_center_size(
        pos2(window.left() - 15.0, bar.center().y),
        Vec2::splat(26.0),
    );
    paint_icon(
        ui,
        if video.muted {
            Icon::VolumeOff
        } else {
            Icon::Volume
        },
        sound,
        16.0,
        Color32::WHITE,
    );
    if ui
        .interact(sound, id.with("sound"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if video.muted { "Unmute" } else { "Mute" })
        .clicked()
    {
        video.muted = !video.muted;
    }
    // The playback speed, cycled by a click.
    let figures = Weight::Medium.font_id(11.5);
    let speed_galley = ui.painter().layout_no_wrap(
        SPEEDS[video.speed].1.to_owned(),
        figures.clone(),
        Color32::WHITE,
    );
    let speed = Rect::from_center_size(
        pos2(
            sound.left() - 4.0 - (speed_galley.size().x + 10.0) / 2.0,
            bar.center().y,
        ),
        vec2(speed_galley.size().x + 10.0, 18.0),
    );
    ui.painter()
        .rect_filled(speed, 9.0, Color32::from_white_alpha(40));
    ui.painter().galley(
        speed.center() - speed_galley.size() / 2.0,
        speed_galley,
        Color32::WHITE,
    );
    if ui
        .interact(speed, id.with("speed"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        video.speed = (video.speed + 1) % SPEEDS.len();
    }
    let at = video.position as u32;
    let total = CLIP_SECONDS as u32;
    let galley = ui.painter().layout_no_wrap(
        format!(
            "{}:{:02} / {}:{:02}",
            at / 60,
            at % 60,
            total / 60,
            total % 60
        ),
        figures,
        Color32::WHITE,
    );
    let text_at = pos2(toggle.right() + 4.0, bar.center().y - galley.size().y / 2.0);
    let track = Rect::from_min_max(
        pos2(text_at.x + galley.size().x + 10.0, bar.center().y - 8.0),
        pos2(speed.left() - 6.0, bar.center().y + 8.0),
    );
    ui.painter().galley(text_at, galley, Color32::WHITE);
    if track.width() < 12.0 {
        return;
    }
    let response = ui
        .interact(track, id.with("seek"), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let pointed = response
        .interact_pointer_pos()
        .map(|pointer| ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0));
    // A drag seeks once, where it ends.
    let fraction = match pointed {
        Some(fraction) if response.dragged() => fraction,
        _ => (video.position / CLIP_SECONDS) as f32,
    };
    let line = Rect::from_center_size(track.center(), vec2(track.width(), 3.0));
    ui.painter()
        .rect_filled(line, 1.5, Color32::from_white_alpha(90));
    let played = pos2(line.left() + fraction * line.width(), line.center().y);
    ui.painter().rect_filled(
        Rect::from_min_max(line.min, pos2(played.x, line.bottom())),
        1.5,
        accent,
    );
    ui.painter().circle_filled(played, 5.0, accent);
    if (response.clicked() || response.drag_stopped())
        && let Some(fraction) = pointed
    {
        video.position = f64::from(fraction) * CLIP_SECONDS;
    }
}

/// The time, and the read ticks on your own, in white on a soft dark scrim
/// in the bottom corner of `picture`.
fn footer_over_picture(ui: &egui::Ui, picture: Rect, time: &str, own: bool) {
    let inset = vec2(10.0, 6.0);
    let galley = ui
        .painter()
        .layout_no_wrap(time.to_owned(), regular(11.0), Color32::WHITE);
    let tick_width = if own { 19.0 } else { 0.0 };
    let width = galley.size().x + tick_width;
    let row = Rect::from_min_max(
        pos2(
            picture.right() - inset.x - width,
            picture.bottom() - inset.y - 15.0,
        ),
        picture.right_bottom() - inset,
    );
    let scrim = row.expand2(vec2(6.0, 2.0)).intersect(picture);
    ui.painter()
        .rect_filled(scrim, scrim.height() / 2.0, Color32::from_black_alpha(110));
    let mut x = row.right();
    if own {
        // Two overlapping ticks: read.
        let ticks = Rect::from_center_size(pos2(x - 7.5, row.center().y), Vec2::splat(15.0));
        for shift in [-2.5, 2.5] {
            Icon::Check.paint(
                ui.painter(),
                Rect::from_center_size(ticks.center() + vec2(shift, 0.0), Vec2::splat(12.0)),
                Color32::WHITE,
            );
        }
        x -= tick_width;
    }
    ui.painter().galley(
        pos2(x - galley.size().x, row.center().y - galley.size().y / 2.0),
        galley,
        Color32::WHITE,
    );
}

// --- Image viewer ----------------------------------------------------------

struct Viewer {
    open: bool,
    index: usize,
    /// The scale against the picture's own pixels, or `None` to fit.
    zoom: Option<f32>,
    /// What closed it last.
    closed_by: &'static str,
}

const ZOOM_STEP: f32 = 1.25;
const VIEWER_HEADER: f32 = 56.0;
const STRIP: f32 = 78.0;
const THUMB: f32 = 56.0;
const STRIP_GAP: f32 = 6.0;

fn show_lightbox(ui: &mut egui::Ui, state: &mut Gallery) {
    let zapfast = &mut state.specimens.zapfast;
    let palette = Palette::of(ui);
    let pictures: Vec<(egui::TextureId, Vec2)> = zapfast
        .pictures
        .get(ui.ctx())
        .iter()
        .map(|texture| (texture.id(), texture.resolution_vec2()))
        .collect();
    let viewer = &mut zapfast.media.viewer;
    section(ui, "In a window", |ui| {
        let size = vec2(ui.available_width().min(900.0), 540.0);
        let (window, _) = ui.allocate_exact_size(size, Sense::hover());
        if !viewer.open {
            ui.painter().rect_filled(window, 8.0, palette.chat);
            let mut child = ui.new_child(
                UiBuilder::new()
                    .layout(egui::Layout::top_down(egui::Align::Min))
                    .max_rect(window)
                    .layout(Layout::centered_and_justified(egui::Direction::TopDown)),
            );
            child.vertical_centered(|ui| {
                ui.add_space(window.height() / 2.0 - 40.0);
                text(
                    ui,
                    format!("Closed by {}.", viewer.closed_by),
                    regular(13.0),
                    palette.secondary,
                );
                ui.add_space(8.0);
                if pill_button(ui, &palette, "Open the viewer", true).clicked() {
                    viewer.open = true;
                }
            });
            return;
        }
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(window),
        );
        child.set_clip_rect(window.intersect(ui.clip_rect()));
        lightbox(&mut child, &palette, viewer, &pictures, window);
    });
}

fn lightbox(
    ui: &mut egui::Ui,
    palette: &Palette,
    viewer: &mut Viewer,
    pictures: &[(egui::TextureId, Vec2)],
    window: Rect,
) {
    ui.painter().rect_filled(window, 8.0, palette.overlay);
    // Claimed first, so every control drawn over it wins the click: a click
    // on the empty field closes the viewer.
    let backdrop = ui.interact(window, ui.scope_id().with("viewer-field"), Sense::CLICK);
    let header = Rect::from_min_max(window.min, pos2(window.max.x, window.min.y + VIEWER_HEADER));
    let strip = Rect::from_min_max(pos2(window.min.x, window.max.y - STRIP), window.max);
    let stage = Rect::from_min_max(
        pos2(window.min.x, header.max.y),
        pos2(window.max.x, strip.min.y),
    );
    let (texture, original) = pictures[viewer.index];

    let mut head = ui.new_child(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(header.shrink2(vec2(14.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    viewer_header(&mut head, palette, viewer);
    if !viewer.open {
        return;
    }

    // Zoom by Ctrl or Command and the wheel, or a pinch, around the pointer.
    let hovering_stage = ui.rect_contains_pointer(stage);
    if hovering_stage {
        let factor = ui.input(egui::InputState::zoom_delta);
        if factor != 1.0 {
            let fit = fit_scale(original, stage.size());
            let zoom = viewer.zoom.unwrap_or(fit) * factor;
            viewer.zoom = Some(zoom.clamp(0.1, 8.0));
        }
        if ui.input(|input| input.key_pressed(egui::Key::ArrowRight)) {
            viewer.index = (viewer.index + 1) % pictures.len();
            viewer.zoom = None;
        }
        if ui.input(|input| input.key_pressed(egui::Key::ArrowLeft)) {
            viewer.index = (viewer.index + pictures.len() - 1) % pictures.len();
            viewer.zoom = None;
        }
    }
    let scale = viewer
        .zoom
        .unwrap_or_else(|| fit_scale(original, stage.size()));
    let shown = original * scale;
    let mut body = ui.new_child(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(stage),
    );
    body.set_clip_rect(stage.intersect(ui.clip_rect()));
    let output = egui::ScrollArea::both()
        .id_salt(("zapfast-viewer", viewer.index))
        .auto_shrink([false, false])
        .scroll_source(egui::scroll_area::ScrollSource {
            drag: egui::scroll_area::DragScroll::Always,
            ..Default::default()
        })
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_drag_cursor(egui::CursorIcon::Grabbing)
        .show(&mut body, |ui| {
            ui.allocate_ui_with_layout(
                stage.size().max(shown),
                Layout::centered_and_justified(egui::Direction::TopDown),
                |ui| {
                    let response =
                        ui.add(egui::Image::from_texture((texture, shown)).sense(Sense::click()));
                    (
                        ui.layout().align_size_within_rect(shown, response.rect),
                        response.double_clicked(),
                    )
                },
            )
            .inner
        });
    let (drawn, double_clicked) = output.inner;
    if double_clicked {
        viewer.zoom = match viewer.zoom {
            None => Some(1.0),
            Some(_) => None,
        };
    }
    let drawn = drawn.intersect(output.inner_rect);
    // The field around a fitted picture closes the viewer.
    if viewer.zoom.is_none() {
        for (index, panel) in field_panels(stage, drawn).into_iter().enumerate() {
            if ui
                .interact(
                    panel,
                    ui.scope_id().with(("viewer-panel", index)),
                    Sense::CLICK,
                )
                .clicked()
            {
                viewer.open = false;
                viewer.closed_by = "a click beside the picture";
            }
        }
    }
    navigation_overlay(ui, palette, viewer, pictures.len(), stage);
    let mut bar = ui.new_child(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(strip),
    );
    bar.set_clip_rect(strip.intersect(ui.clip_rect()));
    strip_bar(&mut bar, palette, viewer, pictures, strip);
    if backdrop.clicked() {
        viewer.open = false;
        viewer.closed_by = "a click on the field";
    }
}

/// The scale that fits `size` inside `room`.
fn fit_scale(size: Vec2, room: Vec2) -> f32 {
    (room.x / size.x.max(1.0)).min(room.y / size.y.max(1.0))
}

/// The four parts of the stage around the picture.
fn field_panels(stage: Rect, drawn: Rect) -> [Rect; 4] {
    let drawn = drawn.intersect(stage);
    [
        Rect::from_x_y_ranges(stage.x_range(), stage.min.y..=drawn.min.y),
        Rect::from_x_y_ranges(stage.x_range(), drawn.max.y..=stage.max.y),
        Rect::from_x_y_ranges(stage.min.x..=drawn.min.x, drawn.y_range()),
        Rect::from_x_y_ranges(drawn.max.x..=stage.max.x, drawn.y_range()),
    ]
}

/// The title, then from the right: close, open elsewhere, copy, the zoom
/// controls, and what the message can do.
fn viewer_header(ui: &mut egui::Ui, palette: &Palette, viewer: &mut Viewer) {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let button = |ui: &mut egui::Ui, icon, hint: &str| {
            icon_button(ui, icon, 18.0, palette.secondary, palette.text, hint).clicked()
        };
        if button(ui, Icon::X, "Close preview (Esc)") {
            viewer.open = false;
            viewer.closed_by = "Close";
        }
        button(ui, Icon::ExternalLink, "Open in another app");
        button(ui, Icon::Copy, "Copy image (Ctrl+C)");
        ui.add_space(8.0);
        if button(ui, Icon::Plus, "Zoom in") {
            viewer.zoom = Some((viewer.zoom.unwrap_or(0.5) * ZOOM_STEP).min(8.0));
        }
        let label = match viewer.zoom {
            None => "Fit".to_owned(),
            Some(zoom) => format!("{:.0}%", zoom * 100.0),
        };
        let hint = if viewer.zoom.is_none() {
            "Show at original size"
        } else {
            "Fit to the window (0)"
        };
        if soft_button(ui, palette, None, &label, false)
            .on_hover_text(hint)
            .clicked()
        {
            viewer.zoom = match viewer.zoom {
                None => Some(1.0),
                Some(_) => None,
            };
        }
        if button(ui, Icon::Minus, "Zoom out") {
            viewer.zoom = Some((viewer.zoom.unwrap_or(0.5) / ZOOM_STEP).max(0.1));
        }
        ui.add_space(8.0);
        button(ui, Icon::ArrowRight, "Forward");
        button(ui, Icon::Heart, "React");
        button(ui, Icon::ArrowLeft, "Reply");
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.vertical(|ui| {
                text(ui, "Weekend in the hills", semibold(14.0), palette.text);
                text(
                    ui,
                    format!(
                        "Mara Quint · photo {} of {}",
                        viewer.index + 1,
                        super::PICTURES
                    ),
                    regular(12.0),
                    palette.secondary,
                );
            });
        });
    });
}

/// Previous and next at the stage's edges while the pointer is over it.
fn navigation_overlay(
    ui: &mut egui::Ui,
    palette: &Palette,
    viewer: &mut Viewer,
    count: usize,
    stage: Rect,
) {
    const DIAMETER: f32 = 40.0;
    const INSET: f32 = 12.0;
    if !ui.rect_contains_pointer(stage) {
        return;
    }
    for (right, icon, hint) in [
        (false, Icon::ChevronLeft, "Previous (Left arrow)"),
        (true, Icon::ChevronRight, "Next (Right arrow)"),
    ] {
        let x = if right {
            stage.right() - INSET - DIAMETER / 2.0
        } else {
            stage.left() + INSET + DIAMETER / 2.0
        };
        let rect = Rect::from_center_size(pos2(x, stage.center().y), Vec2::splat(DIAMETER));
        let clicked = ui
            .scope_builder(
                UiBuilder::new()
                    .layout(egui::Layout::top_down(egui::Align::Min))
                    .id_salt(("zapfast-viewer-navigation", right))
                    .max_rect(rect),
                |ui| {
                    circle_button(
                        ui,
                        icon,
                        DIAMETER,
                        (palette.overlay.gamma_multiply(0.85), palette.surface_hover),
                        palette.text,
                        hint,
                    )
                    .clicked()
                },
            )
            .inner;
        if clicked {
            viewer.index = if right {
                (viewer.index + 1) % count
            } else {
                (viewer.index + count - 1) % count
            };
            viewer.zoom = None;
        }
    }
}

/// The album along the bottom: square thumbnails, the current one ringed.
fn strip_bar(
    ui: &mut egui::Ui,
    palette: &Palette,
    viewer: &mut Viewer,
    pictures: &[(egui::TextureId, Vec2)],
    rect: Rect,
) {
    ui.painter().rect_filled(
        rect,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 8,
            se: 8,
        },
        palette.shadow,
    );
    let inner = rect.shrink(4.0);
    let row = pictures.len() as f32 * THUMB + (pictures.len() - 1) as f32 * STRIP_GAP;
    let pad = ((inner.width() - row) * 0.5).max(0.0);
    let mut child = ui.new_child(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(inner),
    );
    egui::ScrollArea::horizontal()
        .id_salt("zapfast-viewer-strip")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(pad);
                for (index, (texture, size)) in pictures.iter().enumerate() {
                    if index > 0 {
                        ui.add_space(STRIP_GAP);
                    }
                    let (thumb, response) =
                        ui.allocate_exact_size(Vec2::splat(THUMB), Sense::click());
                    let current = index == viewer.index;
                    if ui.is_rect_visible(thumb) {
                        ui.painter().rect_filled(thumb, 6.0, palette.surface_hover);
                        // Crop the longer side rather than stretching.
                        let uv = Vec2::splat(size.min_elem()) / *size;
                        egui::Image::from_texture((*texture, thumb.size()))
                            .uv(Rect::from_center_size(pos2(0.5, 0.5), uv))
                            .corner_radius(6.0)
                            .paint_at(ui, thumb);
                        if current {
                            ui.painter().rect_stroke(
                                thumb,
                                CornerRadius::same(6),
                                Stroke::new(2.0, palette.accent),
                                StrokeKind::Inside,
                            );
                        }
                    }
                    if response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        viewer.index = index;
                        viewer.zoom = None;
                    }
                }
                ui.add_space(pad);
            });
        });
}

// --- Image cropper ---------------------------------------------------------

/// A crop, in the turned picture's pixels.
#[derive(Default)]
struct Crop {
    rect: Option<Rect>,
    turns: u8,
    kept: Option<(f32, f32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Edge {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
}

const HANDLE: f32 = 13.0;
const GRIP: f32 = 22.0;
/// The smallest crop, in picture pixels.
const MIN_CROP: f32 = 48.0;

fn show_cropper(ui: &mut egui::Ui, state: &mut Gallery) {
    let zapfast = &mut state.specimens.zapfast;
    let palette = Palette::of(ui);
    let texture = &zapfast.pictures.get(ui.ctx())[2];
    let (texture, original) = (texture.id(), texture.resolution_vec2());
    let crop = &mut zapfast.media.crop;
    section(ui, "Over the window", |ui| {
        let size = vec2(ui.available_width().min(820.0), 520.0);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut child = ui.new_child(
            UiBuilder::new()
                .layout(egui::Layout::top_down(egui::Align::Min))
                .max_rect(rect),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        cropper(&mut child, &palette, crop, texture, original, rect);
    });
}

fn cropper(
    ui: &mut egui::Ui,
    palette: &Palette,
    crop: &mut Crop,
    texture: egui::TextureId,
    original: Vec2,
    rect: Rect,
) {
    const MARGIN: f32 = 28.0;
    const BAR: f32 = 44.0;
    ui.painter().rect_filled(rect, 8.0, palette.window);
    let room = rect.shrink(MARGIN);
    let top = Rect::from_min_size(room.min, vec2(room.width(), BAR));
    let bottom = Rect::from_min_size(pos2(room.min.x, room.max.y - BAR), vec2(room.width(), BAR));
    let displayed = if crop.turns % 2 == 1 {
        vec2(original.y, original.x)
    } else {
        original
    };
    let inner = Rect::from_min_max(pos2(room.min.x, top.max.y), pos2(room.max.x, bottom.min.y));
    let scale = fit_scale(displayed, inner.size());
    let picture = Rect::from_center_size(inner.center(), displayed * scale);
    let bounds = Rect::from_min_size(egui::Pos2::ZERO, displayed);
    let mut region = crop.rect.unwrap_or(bounds);
    paint_turned(ui, texture, picture, crop.turns);
    let on_screen = |region: Rect| {
        Rect::from_min_size(
            picture.min + region.min.to_vec2() * scale,
            region.size() * scale,
        )
    };
    let moving = ui
        .interact(
            on_screen(region),
            ui.scope_id().with("crop-inside"),
            Sense::DRAG,
        )
        .on_hover_cursor(egui::CursorIcon::Grab);
    if moving.dragged() {
        let delta = moving.drag_delta() / scale;
        let moved = region.translate(delta);
        let shift = vec2(
            (bounds.min.x - moved.min.x).max(0.0) - (moved.max.x - bounds.max.x).max(0.0),
            (bounds.min.y - moved.min.y).max(0.0) - (moved.max.y - bounds.max.y).max(0.0),
        );
        region = moved.translate(shift);
    }
    for (edge, at) in handles(on_screen(region)) {
        let grip = Rect::from_center_size(at, Vec2::splat(GRIP));
        let response = ui
            .interact(
                grip,
                ui.scope_id().with(("crop-edge", edge as u8)),
                Sense::DRAG,
            )
            .on_hover_cursor(cursor(edge));
        if response.dragged() {
            region = drag_edge(region, edge, response.drag_delta() / scale, bounds);
        }
    }
    crop.rect = Some(region);
    shade_outside(ui, palette, picture, on_screen(region));
    ui.scope_builder(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(top)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            if icon_button(
                ui,
                Icon::X,
                18.0,
                palette.secondary,
                palette.text,
                "Cancel (Esc)",
            )
            .clicked()
            {
                crop.rect = None;
                crop.turns = 0;
                crop.kept = None;
            }
            if circle_button(
                ui,
                Icon::Check,
                36.0,
                (palette.accent, palette.accent_hover),
                palette.on_accent,
                "Keep this crop",
            )
            .clicked()
            {
                crop.kept = Some((region.width().round(), region.height().round()));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let note = match crop.kept {
                    Some((wide, tall)) => format!("Kept a crop of {wide:.0} × {tall:.0} pixels."),
                    None => "Drag the edges, the corners or the crop itself.".to_owned(),
                };
                text(ui, note, regular(13.0), palette.secondary);
            });
        },
    );
    ui.scope_builder(
        UiBuilder::new()
            .layout(egui::Layout::top_down(egui::Align::Min))
            .max_rect(bottom)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            if pill_button(ui, palette, "Reset", false).clicked() {
                crop.rect = None;
                crop.turns = 0;
            }
            if icon_button(
                ui,
                Icon::RefreshCw,
                18.0,
                palette.secondary,
                palette.text,
                "Turn right",
            )
            .clicked()
            {
                crop.turns = (crop.turns + 1) % 4;
                crop.rect = None;
            }
            if icon_button(
                ui,
                Icon::ArrowLeft,
                18.0,
                palette.secondary,
                palette.text,
                "Turn left",
            )
            .clicked()
            {
                crop.turns = (crop.turns + 3) % 4;
                crop.rect = None;
            }
        },
    );
}

/// `region` with `edge` moved by `delta`, kept inside `bounds` and no
/// smaller than [`MIN_CROP`].
fn drag_edge(region: Rect, edge: Edge, delta: Vec2, bounds: Rect) -> Rect {
    let mut out = region;
    let (left, right, up, down) = match edge {
        Edge::TopLeft => (true, false, true, false),
        Edge::Top => (false, false, true, false),
        Edge::TopRight => (false, true, true, false),
        Edge::Right => (false, true, false, false),
        Edge::BottomRight => (false, true, false, true),
        Edge::Bottom => (false, false, false, true),
        Edge::BottomLeft => (true, false, false, true),
        Edge::Left => (true, false, false, false),
    };
    if left {
        out.min.x = (out.min.x + delta.x).clamp(bounds.min.x, out.max.x - MIN_CROP);
    }
    if right {
        out.max.x = (out.max.x + delta.x).clamp(out.min.x + MIN_CROP, bounds.max.x);
    }
    if up {
        out.min.y = (out.min.y + delta.y).clamp(bounds.min.y, out.max.y - MIN_CROP);
    }
    if down {
        out.max.y = (out.max.y + delta.y).clamp(out.min.y + MIN_CROP, bounds.max.y);
    }
    out
}

/// Draws the picture into `rect` turned by whole quarter turns clockwise,
/// taken out of the texture's own corners so no pixels are copied.
fn paint_turned(ui: &egui::Ui, texture: egui::TextureId, rect: Rect, turns: u8) {
    let quarter = usize::from(turns % 4);
    let corners = [
        pos2(0.0, 0.0),
        pos2(1.0, 0.0),
        pos2(1.0, 1.0),
        pos2(0.0, 1.0),
    ];
    let places = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    let mut mesh = egui::epaint::Mesh::with_texture(texture);
    for (index, place) in places.into_iter().enumerate() {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: place,
            uv: corners[(index + 4 - quarter) % 4],
            color: Color32::WHITE,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    ui.painter().add(egui::Shape::mesh(mesh));
}

fn handles(crop: Rect) -> [(Edge, egui::Pos2); 8] {
    [
        (Edge::TopLeft, crop.left_top()),
        (Edge::Top, crop.center_top()),
        (Edge::TopRight, crop.right_top()),
        (Edge::Right, crop.right_center()),
        (Edge::BottomRight, crop.right_bottom()),
        (Edge::Bottom, crop.center_bottom()),
        (Edge::BottomLeft, crop.left_bottom()),
        (Edge::Left, crop.left_center()),
    ]
}

fn cursor(edge: Edge) -> egui::CursorIcon {
    match edge {
        Edge::Left | Edge::Right => egui::CursorIcon::ResizeHorizontal,
        Edge::Top | Edge::Bottom => egui::CursorIcon::ResizeVertical,
        Edge::TopLeft | Edge::BottomRight => egui::CursorIcon::ResizeNwSe,
        Edge::TopRight | Edge::BottomLeft => egui::CursorIcon::ResizeNeSw,
    }
}

/// Fades what the crop leaves out toward the window, and marks its border
/// and handles in the accent.
fn shade_outside(ui: &egui::Ui, palette: &Palette, picture: Rect, crop: Rect) {
    let shade = palette.window.gamma_multiply(0.7);
    for outside in [
        Rect::from_min_max(picture.min, pos2(picture.max.x, crop.min.y)),
        Rect::from_min_max(pos2(picture.min.x, crop.max.y), picture.max),
        Rect::from_min_max(
            pos2(picture.min.x, crop.min.y),
            pos2(crop.min.x, crop.max.y),
        ),
        Rect::from_min_max(
            pos2(crop.max.x, crop.min.y),
            pos2(picture.max.x, crop.max.y),
        ),
    ] {
        if outside.is_positive() {
            ui.painter().rect_filled(outside, 0.0, shade);
        }
    }
    ui.painter().rect_stroke(
        crop,
        0.0,
        Stroke::new(2.0, palette.accent),
        StrokeKind::Inside,
    );
    for (_, at) in handles(crop) {
        let handle = Rect::from_center_size(at, Vec2::splat(HANDLE));
        ui.painter().rect_filled(handle, 2.0, palette.accent);
        ui.painter().rect_stroke(
            handle,
            2.0,
            Stroke::new(1.0, palette.on_accent),
            StrokeKind::Inside,
        );
    }
}

// --- QR code ---------------------------------------------------------------

/// A made-up pairing string's code, from `qrencode`: one row a line, `1`
/// for a dark module.
const QR: [&str; 29] = [
    "11111110001001010011001111111",
    "10000010111000010110101000001",
    "10111010101101100101101011101",
    "10111010001111001010001011101",
    "10111010000100010111101011101",
    "10000010110001110011101000001",
    "11111110101010101010101111111",
    "00000000110110111100100000000",
    "11111011011001011111011111001",
    "11001001010100100110010110110",
    "00110111010100000101110110000",
    "00000000101101111001001010011",
    "10100011111101000011010010010",
    "10010001101110101001001001101",
    "11011011010110101101101011010",
    "11101101101000101001111100011",
    "10110111100101110010000010101",
    "01110000111011000000110100011",
    "10100111011011011111100001110",
    "10001100100110110100011101101",
    "10010111110110011001111110010",
    "00000000101011110111100010001",
    "11111110101011010100101011100",
    "10000010111110101101100011010",
    "10111010110010111111111111111",
    "10111010011100011110110000101",
    "10111010110011100001011100111",
    "10000010101011000100100111101",
    "11111110111100001100110101011",
];

/// Paints the largest centred code that fits `rect`, with its quiet zone,
/// in whole device pixels per module.
fn paint_qr(ui: &egui::Ui, rect: Rect, dark: Color32, light: Color32) {
    const QUIET: usize = 4;
    let width = QR.len();
    let total = width + 2 * QUIET;
    let ppp = ui.ctx().pixels_per_point();
    let module = ((rect.width().min(rect.height()) / total as f32) * ppp).floor() / ppp;
    if module <= 0.0 {
        return;
    }
    let side = module * total as f32;
    let origin = rect.center() - vec2(side, side) / 2.0;
    let painter = ui.painter();
    painter.rect_filled(Rect::from_min_size(origin, vec2(side, side)), 4.0, light);
    let content = origin + vec2(module, module) * QUIET as f32;
    for (y, row) in QR.iter().enumerate() {
        let row = row.as_bytes();
        let mut x = 0;
        while x < width {
            if row[x] != b'1' {
                x += 1;
                continue;
            }
            let start = x;
            while x < width && row[x] == b'1' {
                x += 1;
            }
            let min = content + vec2(start as f32 * module, y as f32 * module);
            let max = pos2(min.x + (x - start) as f32 * module, min.y + module);
            painter.rect_filled(Rect::from_min_max(min, max), 0.0, dark);
        }
    }
}

fn show_qr(ui: &mut egui::Ui, _state: &mut Gallery) {
    let palette = Palette::of(ui);
    section(ui, "Sizes", |ui| {
        for side in [96.0, 160.0, 240.0] {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            paint_qr(ui, rect, Color32::BLACK, Color32::WHITE);
        }
    });
    section(ui, "On the pairing screen", |ui| {
        ui.vertical(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(220.0), Sense::hover());
            paint_qr(ui, rect, Color32::BLACK, Color32::WHITE);
            ui.add_space(6.0);
            text(
                ui,
                "Scan with your phone to link this computer",
                medium(13.0),
                palette.text,
            );
        });
    });
    section(ui, "In the theme's colours", |ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(160.0), Sense::hover());
        paint_qr(ui, rect, palette.text, palette.surface);
    });
}

// --- Link preview ----------------------------------------------------------

struct Preview {
    url: &'static str,
    title: Option<&'static str>,
    description: Option<&'static str>,
    picture: Option<usize>,
}

const PREVIEWS: [Preview; 3] = [
    Preview {
        url: "https://trails.example.org/routes/ridge-loop",
        title: Some("Ridge loop: 14 km above the lakes"),
        description: Some(
            "A half-day walk along the ridge with two huts on the way, best from June to September. Bring water; the second hut closes early.",
        ),
        picture: Some(0),
    },
    Preview {
        url: "https://blog.example.com/2026/notes-on-slow-mornings",
        title: Some(
            "Notes on slow mornings, and why the kettle is the best alarm clock we never bought",
        ),
        description: Some("Short."),
        picture: Some(4),
    },
    Preview {
        url: "https://docs.example.net/handbook",
        title: Some("Team handbook"),
        description: None,
        picture: None,
    },
];

fn show_link_preview(ui: &mut egui::Ui, state: &mut Gallery) {
    let zapfast = &mut state.specimens.zapfast;
    let palette = Palette::of(ui);
    let pictures: Vec<egui::TextureId> = zapfast
        .pictures
        .get(ui.ctx())
        .iter()
        .map(egui::TextureHandle::id)
        .collect();
    let opened = &mut zapfast.media.previews_opened;
    section(ui, "In messages", |ui| {
        ui.vertical(|ui| {
            for (index, preview) in PREVIEWS.iter().enumerate() {
                let own = index == 1;
                let fill = if own {
                    palette.bubble_out
                } else {
                    palette.bubble_in
                };
                let layout = if own {
                    Layout::right_to_left(Align::Min)
                } else {
                    Layout::left_to_right(Align::Min)
                };
                ui.allocate_ui_with_layout(vec2(560.0, 0.0), layout, |ui| {
                    ui.add_space(10.0);
                    let backdrop = ui.painter().add(egui::Shape::Noop);
                    let rect = egui::Frame::new()
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width(300.0);
                                if preview_card(ui, &palette, preview, &pictures, 300.0) {
                                    *opened += 1;
                                }
                                ui.add_space(4.0);
                                text(ui, preview.url, regular(13.5), palette.link);
                            });
                        })
                        .response
                        .rect;
                    ui.painter().set(
                        backdrop,
                        super::bubble_shape(&palette, rect, fill, Some(!own)),
                    );
                });
                ui.add_space(10.0);
            }
            text(
                ui,
                format!("Cards opened: {opened}"),
                regular(12.5),
                palette.secondary,
            );
        });
    });
}

/// The card: `width` wide in all, a 64-point thumbnail when there is one,
/// then the title, two lines of description and the domain. True when
/// clicked.
fn preview_card(
    ui: &mut egui::Ui,
    palette: &Palette,
    preview: &Preview,
    pictures: &[egui::TextureId],
    width: f32,
) -> bool {
    let domain = preview
        .url
        .split("://")
        .nth(1)
        .unwrap_or(preview.url)
        .split('/')
        .next()
        .unwrap_or_default();
    let response = egui::Frame::new()
        .fill(palette.window.gamma_multiply(0.35))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            let card = (width - 16.0).max(0.0);
            ui.set_width(card);
            let picture = preview.picture.and_then(|index| pictures.get(index));
            let column = (card - if picture.is_some() { 72.0 } else { 0.0 }).max(0.0);
            ui.horizontal(|ui| {
                if let Some(texture) = picture {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                    egui::Image::from_texture((*texture, rect.size()))
                        .uv(Rect::from_center_size(pos2(0.5, 0.5), vec2(2.0 / 3.0, 1.0)))
                        .corner_radius(4.0)
                        .paint_at(ui, rect);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.set_width(column);
                    if let Some(title) = preview.title {
                        let galley = line(ui, title, semibold(13.5), palette.text, column, 1);
                        ui.label(galley);
                    }
                    if let Some(description) = preview.description {
                        let galley =
                            line(ui, description, regular(12.5), palette.secondary, column, 2);
                        ui.label(galley);
                    }
                    text(ui, domain, regular(12.0), palette.dim);
                });
            });
        })
        .response;
    ui.interact(
        response.rect,
        ui.scope_id().with(("preview", preview.url)),
        Sense::click(),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
    .clicked()
}
