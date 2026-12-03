use eframe::egui;
use fastframe_ui::{Avatar, AvatarGroup, Button, Size, tokens};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Avatar",
    slug: "avatar",
    description: "A person's picture, or their initials on a colour picked from their name, or an icon. Groups overlap and count the rest.",
    show,
};

#[derive(Default)]
pub(crate) struct State {
    size: Size,
}

const PEOPLE: [&str; 7] = [
    "Jason Lee",
    "Alex Morgan",
    "Taylor Lee",
    "Sam Chen",
    "Kim Park",
    "Robin Diaz",
    "Ana Silva",
];

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.avatar;
    size_toolbar(ui, &mut state.size);
    let size = state.size;

    section(ui, "Image", |ui| {
        // docs:begin image
        ui.add(
            Avatar::new()
                .name("Jason Lee")
                .image(portrait(ui.ctx(), 0))
                .size(size),
        );
        ui.add(Avatar::new().image(portrait(ui.ctx(), 1)).size(size));
        // docs:end
    });

    section(ui, "Fallback", |ui| {
        // docs:begin fallback
        ui.add(Avatar::new().name("Jason Lee").size(size));
        ui.add(Avatar::new().name("huacnlee").size(size));
        ui.add(Avatar::new().size(size));
        ui.add(
            Avatar::new()
                .placeholder(super::empty::glyph(ui.ctx(), "building"))
                .size(size),
        );
        // docs:end
    });

    section(ui, "Initials", |ui| {
        // docs:begin initials
        for name in PEOPLE {
            ui.add(Avatar::new().name(name).size(size));
        }
        // docs:end
    });

    section(ui, "Group", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 20.0;
            // docs:begin group
            ui.add(
                AvatarGroup::new()
                    .size(size)
                    .children((0..6).map(|i| Avatar::new().image(portrait(ui.ctx(), i)))),
            );
            ui.add(
                AvatarGroup::new()
                    .size(size)
                    .limit(5)
                    .ellipsis()
                    .children(PEOPLE.map(|name| Avatar::new().name(name))),
            );
            // docs:end
        });
    });

    section(ui, "Custom shape", |ui| {
        // docs:begin shape
        ui.add(
            Avatar::new()
                .image(portrait(ui.ctx(), 0))
                .diameter(100.0)
                .rounded(20.0),
        );
        // docs:end
    });

    section(ui, "Custom style", |ui| {
        // docs:begin style
        let border = egui::Stroke::new(3.0, tokens(ui.ctx()).foreground);
        ui.add(
            Avatar::new()
                .image(portrait(ui.ctx(), 2))
                .diameter(100.0)
                .stroke(border),
        );
        // docs:end
    });
}

/// Buttons choosing the size the story's examples draw at, as gpui-kit's
/// story toolbar does.
pub(crate) fn size_toolbar(ui: &mut egui::Ui, size: &mut Size) {
    ui.horizontal(|ui| {
        for (label, choice) in [
            ("XSmall", Size::XSmall),
            ("Small", Size::Small),
            ("Medium", Size::Medium),
            ("Large", Size::Large),
        ] {
            if ui
                .add(Button::new(label).small().selected(*size == choice))
                .clicked()
            {
                *size = choice;
            }
        }
    });
}

/// A synthetic portrait for the examples: a head and shoulders on a
/// gradient, in one of a few palettes. No real photos ship with the
/// gallery.
pub(crate) fn portrait(ctx: &egui::Context, index: usize) -> egui::Image<'static> {
    const PALETTES: [([u8; 3], [u8; 3], [u8; 3]); 6] = [
        ([251, 191, 36], [234, 88, 12], [124, 45, 18]),
        ([96, 165, 250], [37, 99, 235], [30, 58, 138]),
        ([52, 211, 153], [5, 150, 105], [6, 78, 59]),
        ([244, 114, 182], [219, 39, 119], [131, 24, 67]),
        ([167, 139, 250], [124, 58, 237], [76, 29, 149]),
        ([148, 163, 184], [71, 85, 105], [30, 41, 59]),
    ];
    let index = index % PALETTES.len();
    let key = egui::Id::NULL.with(("fastframe-gallery-portrait", index));
    let texture = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(key));
    let texture = texture.unwrap_or_else(|| {
        let (top, bottom, figure) = PALETTES[index];
        let side = 96;
        let mut pixels = Vec::with_capacity(side * side * 4);
        for y in 0..side {
            for x in 0..side {
                let (u, v) = (
                    (x as f32 + 0.5) / side as f32,
                    (y as f32 + 0.5) / side as f32,
                );
                let head = ((u - 0.5).powi(2) + (v - 0.4).powi(2)).sqrt() < 0.17;
                let shoulders = ((u - 0.5).powi(2) / 0.12 + (v - 1.0).powi(2) / 0.1) < 1.0;
                let color = if head || shoulders {
                    figure
                } else {
                    let mix = |a: u8, b: u8| (f32::from(a) * (1.0 - v) + f32::from(b) * v) as u8;
                    [
                        mix(top[0], bottom[0]),
                        mix(top[1], bottom[1]),
                        mix(top[2], bottom[2]),
                    ]
                };
                pixels.extend_from_slice(&[color[0], color[1], color[2], 255]);
            }
        }
        let image = egui::ColorImage::from_rgba_unmultiplied([side, side], &pixels);
        let texture = ctx.load_texture(
            format!("portrait-{index}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        ctx.data_mut(|data| data.insert_temp(key, texture.clone()));
        texture
    });
    egui::Image::from_texture(egui::load::SizedTexture::from_handle(&texture))
}
