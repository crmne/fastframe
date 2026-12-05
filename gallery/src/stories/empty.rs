use eframe::egui;
use fastframe_ui::{Avatar, AvatarGroup, Button, Empty, tokens};

use super::avatar::portrait;
use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Empty",
    slug: "empty",
    description: "Stands in for content that is not there yet: media, a title, a description and the actions that fill it.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    project: Option<&'static str>,
    query: String,
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.empty;

    section(ui, "Default", |ui| {
        // docs:begin default
        if let Some(project) = state.project {
            ui.vertical_centered(|ui| {
                ui.set_min_height(288.0);
                ui.add_space(120.0);
                ui.label(project);
                if ui.add(Button::new("Reset example")).clicked() {
                    state.project = None;
                }
            });
        } else {
            Empty::new()
                .icon(glyph(ui.ctx(), "folder"))
                .title("No projects yet")
                .description("You haven't created any projects yet. Get started by creating your first project.")
                .min_height(288.0)
                .show(ui, |ui| {
                    if ui.add(Button::primary("Create project")).clicked() {
                        state.project = Some("Untitled project");
                    }
                    if ui.add(Button::new("Import sample")).clicked() {
                        state.project = Some("Starter project");
                    }
                });
        }
        // docs:end
    });

    section(ui, "Outline", |ui| {
        // docs:begin outline
        Empty::new()
            .outline()
            .icon(glyph(ui.ctx(), "hard-drive"))
            .title("Cloud storage is empty")
            .description("Upload files to your cloud storage to access them anywhere.")
            .show(ui, |ui| ui.add(Button::new("Upload files…").small()));
        // docs:end
    });

    section(ui, "Background", |ui| {
        // docs:begin background
        let muted = tokens(ui.ctx()).muted.gamma_multiply(0.3);
        Empty::new()
            .fill(muted)
            .min_height(256.0)
            .icon(glyph(ui.ctx(), "bell"))
            .title("No notifications")
            .description("You're all caught up. New notifications will appear here.")
            .show(ui, |ui| {
                ui.add(Button::new("Refresh").icon(glyph(ui.ctx(), "refresh")))
            });
        // docs:end
    });

    section(ui, "Avatar", |ui| {
        // docs:begin avatar
        Empty::new()
            .media(|ui| {
                ui.add(
                    Avatar::new()
                        .name("Alex Morgan")
                        .image(portrait(ui.ctx(), 1)),
                );
            })
            .title("Alex is offline")
            .description("You can leave a message for Alex to read when they're back.")
            .show(ui, |ui| ui.add(Button::primary("Leave a message…").small()));
        // docs:end
    });

    section(ui, "Avatar group", |ui| {
        // docs:begin avatar-group
        Empty::new()
            .media(|ui| {
                ui.add(
                    AvatarGroup::new()
                        .child(
                            Avatar::new()
                                .name("Alex Morgan")
                                .image(portrait(ui.ctx(), 1)),
                        )
                        .child(
                            Avatar::new()
                                .name("Taylor Lee")
                                .image(portrait(ui.ctx(), 3)),
                        )
                        .child(Avatar::new().name("Sam Chen").image(portrait(ui.ctx(), 2))),
                );
            })
            .title("No team members")
            .description("Invite your team to collaborate on this project.")
            .show(ui, |ui| {
                ui.add(
                    Button::primary("Invite members…")
                        .small()
                        .icon(glyph(ui.ctx(), "plus")),
                )
            });
        // docs:end
    });

    section(ui, "Search", |ui| {
        ui.vertical(|ui| {
            // docs:begin search
            ui.add(egui::TextEdit::singleline(&mut state.query).hint_text("Search projects"));
            let query = state.query.to_lowercase();
            let found: Vec<&str> = ["Design system", "Website", "Mobile app"]
                .into_iter()
                .filter(|name| name.to_lowercase().contains(&query))
                .collect();
            if found.is_empty() {
                Empty::new()
                    .icon(glyph(ui.ctx(), "search"))
                    .title("No projects found")
                    .description(format!(
                        "Nothing matches \"{}\". Try another search.",
                        state.query
                    ))
                    .show(ui, |ui| {
                        if ui.add(Button::new("Clear search")).clicked() {
                            state.query.clear();
                        }
                    });
            } else {
                for name in found {
                    ui.label(name);
                }
            }
            // docs:end
        });
    });
}

/// A white icon from a few Lucide-like strokes, rasterised once and kept
/// in egui's memory, for the examples to tint. The gallery has no icon
/// set of its own; an app passes its own icons' images.
pub(crate) fn glyph(ctx: &egui::Context, name: &'static str) -> egui::Image<'static> {
    let key = egui::Id::NULL.with(("fastframe-gallery-glyph", name));
    let texture = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(key));
    let texture = texture.unwrap_or_else(|| {
        let image = rasterise(&strokes(name));
        let texture =
            ctx.load_texture(format!("glyph-{name}"), image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|data| data.insert_temp(key, texture.clone()));
        texture
    });
    egui::Image::from_texture(egui::load::SizedTexture::from_handle(&texture))
}

/// Points along a circle's arc in a 24-unit icon, from `from` to `to`
/// degrees clockwise from three o'clock.
fn arc(center: (f32, f32), radius: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    (0..=24)
        .map(|i| {
            let angle = (from + (to - from) * i as f32 / 24.0).to_radians();
            (
                center.0 + radius * angle.cos(),
                center.1 + radius * angle.sin(),
            )
        })
        .collect()
}

/// A triangle pointing right, with its flat side at `top` to `bottom` and
/// its point at `tip`, as two-unit strokes packed half a unit apart from
/// the flat side to the point, so they fill it with rounded corners.
fn filled_triangle(top: (f32, f32), bottom: (f32, f32), tip: (f32, f32)) -> Vec<Vec<(f32, f32)>> {
    let steps = ((tip.0 - top.0) * 2.0).round().max(1.0) as usize;
    (0..=steps)
        .map(|step| {
            let t = step as f32 / steps as f32;
            let at = |(x, y): (f32, f32)| (x + (tip.0 - x) * t, y + (tip.1 - y) * t);
            vec![at(top), at(bottom)]
        })
        .collect()
}

/// The polylines of an icon in a 24-unit square.
fn strokes(name: &str) -> Vec<Vec<(f32, f32)>> {
    match name {
        "check" => vec![vec![(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)]],
        "download" => vec![
            vec![
                (21.0, 15.0),
                (21.0, 19.0),
                (19.0, 21.0),
                (5.0, 21.0),
                (3.0, 19.0),
                (3.0, 15.0),
            ],
            vec![(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)],
            vec![(12.0, 15.0), (12.0, 3.0)],
        ],
        "plus" => vec![
            vec![(12.0, 5.0), (12.0, 19.0)],
            vec![(5.0, 12.0), (19.0, 12.0)],
        ],
        "star" => {
            let mut points: Vec<(f32, f32)> = (0..=10)
                .map(|i| {
                    let radius = if i % 2 == 0 { 10.0 } else { 4.2 };
                    let angle = (-90.0 + 36.0 * i as f32).to_radians();
                    (12.0 + radius * angle.cos(), 12.5 + radius * angle.sin())
                })
                .collect();
            points.push(points[0]);
            vec![points]
        }
        "folder" => vec![vec![
            (4.0, 20.0),
            (20.0, 20.0),
            (22.0, 18.0),
            (22.0, 8.0),
            (20.0, 6.0),
            (12.0, 6.0),
            (10.0, 3.0),
            (4.0, 3.0),
            (2.0, 5.0),
            (2.0, 18.0),
            (4.0, 20.0),
        ]],
        "hard-drive" => vec![
            vec![(2.0, 12.0), (22.0, 12.0)],
            vec![
                (5.5, 5.0),
                (2.0, 12.0),
                (2.0, 18.0),
                (4.0, 20.0),
                (20.0, 20.0),
                (22.0, 18.0),
                (22.0, 12.0),
                (18.5, 5.0),
                (5.5, 5.0),
            ],
            vec![(6.0, 16.0), (6.01, 16.0)],
            vec![(10.0, 16.0), (10.01, 16.0)],
        ],
        "bell" => {
            let mut dome = vec![(3.0, 17.0), (5.0, 15.0), (6.0, 13.0)];
            dome.extend(arc((12.0, 9.0), 6.0, 180.0, 360.0));
            dome.extend([(18.0, 13.0), (19.0, 15.0), (21.0, 17.0), (3.0, 17.0)]);
            vec![dome, vec![(10.0, 21.0), (14.0, 21.0)]]
        }
        "inbox" => vec![
            vec![
                (22.0, 12.0),
                (16.0, 12.0),
                (14.0, 15.0),
                (10.0, 15.0),
                (8.0, 12.0),
                (2.0, 12.0),
            ],
            vec![
                (5.5, 5.0),
                (2.0, 12.0),
                (2.0, 18.0),
                (4.0, 20.0),
                (20.0, 20.0),
                (22.0, 18.0),
                (22.0, 12.0),
                (18.5, 5.0),
                (5.5, 5.0),
            ],
        ],
        "sun" => {
            let mut lines = vec![arc((12.0, 12.0), 4.0, 0.0, 360.0)];
            for i in 0..8 {
                let angle = (45.0 * i as f32).to_radians();
                let (sin, cos) = angle.sin_cos();
                lines.push(vec![
                    (12.0 + 7.0 * cos, 12.0 + 7.0 * sin),
                    (12.0 + 9.5 * cos, 12.0 + 9.5 * sin),
                ]);
            }
            lines
        }
        "building" => vec![
            vec![
                (6.0, 22.0),
                (6.0, 4.0),
                (8.0, 2.0),
                (16.0, 2.0),
                (18.0, 4.0),
                (18.0, 22.0),
                (6.0, 22.0),
            ],
            vec![(10.0, 22.0), (10.0, 18.0), (14.0, 18.0), (14.0, 22.0)],
            vec![(10.0, 6.0), (10.01, 6.0)],
            vec![(14.0, 6.0), (14.01, 6.0)],
            vec![(10.0, 10.0), (10.01, 10.0)],
            vec![(14.0, 10.0), (14.01, 10.0)],
            vec![(10.0, 14.0), (10.01, 14.0)],
            vec![(14.0, 14.0), (14.01, 14.0)],
        ],
        "search" => vec![
            arc((11.0, 11.0), 8.0, 0.0, 360.0),
            vec![(21.0, 21.0), (16.7, 16.7)],
        ],
        "refresh" => vec![
            arc((12.0, 12.0), 9.0, -60.0, 250.0),
            vec![(21.0, 3.0), (21.0, 8.0), (16.0, 8.0)],
        ],
        "loader-circle" => vec![arc((12.0, 12.0), 9.0, 0.0, 290.0)],
        // A media player's transport, filled as players draw it: strokes
        // packed a point apart cover the shape.
        "play" => filled_triangle((7.0, 4.0), (7.0, 20.0), (20.0, 12.0)),
        "pause" => [6.5, 7.5, 8.5, 15.5, 16.5, 17.5]
            .into_iter()
            .map(|x| vec![(x, 5.0), (x, 19.0)])
            .collect(),
        "skip-forward" => {
            let mut lines = filled_triangle((4.0, 5.0), (4.0, 19.0), (16.0, 12.0));
            lines.extend([
                vec![(19.0, 5.0), (19.0, 19.0)],
                vec![(20.0, 5.0), (20.0, 19.0)],
            ]);
            lines
        }
        "skip-back" => strokes("skip-forward")
            .into_iter()
            .map(|line| line.into_iter().map(|(x, y)| (24.0 - x, y)).collect())
            .collect(),
        "shuffle" => vec![
            vec![
                (2.0, 18.0),
                (3.4, 18.0),
                (6.7, 16.3),
                (12.8, 7.7),
                (16.1, 6.0),
                (22.0, 6.0),
            ],
            vec![(18.0, 2.0), (22.0, 6.0), (18.0, 10.0)],
            vec![(2.0, 6.0), (3.9, 6.0), (7.5, 8.2)],
            vec![(22.0, 18.0), (16.1, 18.0), (12.8, 16.2), (12.3, 15.4)],
            vec![(18.0, 14.0), (22.0, 18.0), (18.0, 22.0)],
        ],
        "repeat" => {
            let mut top = vec![(3.0, 11.0)];
            top.extend(arc((7.0, 10.0), 4.0, 180.0, 270.0));
            top.push((21.0, 6.0));
            let mut bottom = vec![(21.0, 13.0)];
            bottom.extend(arc((17.0, 14.0), 4.0, 0.0, 90.0));
            bottom.push((3.0, 18.0));
            vec![
                vec![(17.0, 2.0), (21.0, 6.0), (17.0, 10.0)],
                top,
                vec![(7.0, 22.0), (3.0, 18.0), (7.0, 14.0)],
                bottom,
            ]
        }
        "list-music" => vec![
            vec![(21.0, 15.0), (21.0, 6.0)],
            arc((18.5, 15.5), 2.5, 0.0, 360.0),
            vec![(12.0, 12.0), (3.0, 12.0)],
            vec![(16.0, 6.0), (3.0, 6.0)],
            vec![(12.0, 18.0), (3.0, 18.0)],
        ],
        "music" => vec![
            vec![(9.0, 18.0), (9.0, 5.0), (21.0, 3.0), (21.0, 16.0)],
            arc((6.0, 18.0), 3.0, 0.0, 360.0),
            arc((18.0, 16.0), 3.0, 0.0, 360.0),
        ],
        "mic" => {
            let mut capsule = arc((12.0, 5.0), 3.0, 180.0, 360.0);
            capsule.extend(arc((12.0, 12.0), 3.0, 0.0, 180.0));
            capsule.push((9.0, 5.0));
            let mut stand = vec![(19.0, 10.0)];
            stand.extend(arc((12.0, 12.0), 7.0, 0.0, 180.0));
            stand.push((5.0, 10.0));
            vec![capsule, stand, vec![(12.0, 19.0), (12.0, 22.0)]]
        }
        "book" => vec![vec![
            (12.0, 7.0),
            (8.0, 4.0),
            (2.0, 4.0),
            (2.0, 18.0),
            (8.0, 18.0),
            (12.0, 21.0),
            (16.0, 18.0),
            (22.0, 18.0),
            (22.0, 4.0),
            (16.0, 4.0),
            (12.0, 7.0),
            (12.0, 21.0),
        ]],
        "settings" => {
            let mut lines = vec![
                arc((12.0, 12.0), 3.0, 0.0, 360.0),
                arc((12.0, 12.0), 7.0, 0.0, 360.0),
            ];
            for i in 0..8 {
                let angle = (45.0 * i as f32).to_radians();
                let (sin, cos) = angle.sin_cos();
                lines.push(vec![
                    (12.0 + 7.0 * cos, 12.0 + 7.0 * sin),
                    (12.0 + 9.5 * cos, 12.0 + 9.5 * sin),
                ]);
            }
            lines
        }
        _ => Vec::new(),
    }
}

/// Draws polylines two units wide, with round ends, into a white image
/// whose alpha is the coverage.
fn rasterise(lines: &[Vec<(f32, f32)>]) -> egui::ColorImage {
    const SIDE: usize = 64;
    let scale = SIDE as f32 / 24.0;
    let distance = |p: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx * dx + dy * dy;
        let t = if length == 0.0 {
            0.0
        } else {
            (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
        };
        let (x, y) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
        (x * x + y * y).sqrt()
    };
    let mut pixels = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let p = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
            let nearest = lines
                .iter()
                .flat_map(|line| line.windows(2).map(|pair| distance(p, pair[0], pair[1])))
                .fold(f32::INFINITY, f32::min);
            let coverage = ((1.0 - nearest) * scale + 0.5).clamp(0.0, 1.0);
            pixels.extend_from_slice(&[255, 255, 255, (coverage * 255.0) as u8]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([SIDE, SIDE], &pixels)
}
