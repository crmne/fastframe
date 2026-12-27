//! The apps' interface font, and system fonts for every other script.
//!
//! [`INTER`] is Inter 4.001 as a variable font, with its tabular figures
//! frozen into the character map so numbers that change keep their width.
//! [`FontSetup`] registers the interface face (the platform's own by
//! default, or Inter with [`Primary::Inter`]) at the weights an app uses, adds the system
//! fonts that draw scripts it lacks ([`system`]), and returns egui's
//! [`FontDefinitions`]:
//!
//! ```
//! let ctx = egui::Context::default();
//! let fonts = fastframe_fonts::FontSetup::default().definitions();
//! // fastframe_text::detect().apply_to(&mut fonts), if the app follows the
//! // desktop's hinting, then:
//! ctx.set_fonts(fonts);
//!
//! let title = fastframe_fonts::Weight::SemiBold.font_id(16.0);
//! # let _ = title;
//! ```
//!
//! The default is the platform's interface face, or Inter where there is
//! none, at 400 (egui's proportional family) and 500, 600
//! and 700 (named families), with system fallbacks. Apps choose the
//! interface face, the weights, the monospace face, and any face of their
//! own that should come right after it (Spotifast's monochrome emoji, for
//! one).
//!
//! Inter is bundled by the default `inter` feature. An app that draws with
//! the system's face can turn it off and leave the 880 KB out; without
//! either, egui's own fonts draw the interface.

#![warn(missing_debug_implementations)]

use std::sync::{Arc, LazyLock};

use egui::epaint::text::VariationCoords;
use egui::{FontData, FontDefinitions, FontFamily, FontId};
use skrifa::MetadataProvider as _;

mod local;
pub use local::{FontError, LocalFont, MAX_FONT_BYTES};

pub mod system;

/// Inter 4.001, the variable font with `wght` and `opsz` axes, with the
/// `tnum` feature frozen into its character map (see `fonts/README.md`).
///
/// SIL Open Font License 1.1: apps ship `fonts/Inter-LICENSE.txt` with it.
#[cfg(feature = "inter")]
pub const INTER: &[u8] = include_bytes!("../fonts/InterVariable.ttf");

/// The font data key the regular weight of the interface face is registered
/// under, whichever face that is. The keys and family names keep Inter's
/// name so apps that name them keep working.
pub const INTER_REGULAR: &str = "inter";

/// The font data key [`Monospace::System`] registers the platform's
/// monospace face under.
pub const SYSTEM_MONOSPACE: &str = "fastframe-monospace";

/// Which face draws the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Primary {
    /// The bundled Inter, the same on every machine (feature `inter`),
    /// drawn at its display optical size.
    #[cfg(feature = "inter")]
    Inter,
    /// The face the platform draws its own interface with: San Francisco on
    /// macOS, Segoe UI (Variable, on Windows 11) on Windows, and on Linux
    /// fontconfig's `system-ui` (GNOME's Adwaita Sans, or whatever the
    /// desktop prefers). Found once per process; when it cannot be found
    /// or read, Inter draws instead, or egui's own fonts without the
    /// `inter` feature.
    ///
    /// Unlike Inter, these faces draw proportional figures, so a counting
    /// timer changes width as it counts.
    ///
    /// The default.
    #[default]
    System,
}

/// A weight of the interface face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Weight {
    /// 400: body text. egui's [`FontFamily::Proportional`].
    Regular,
    /// 500: the family `inter-medium`.
    Medium,
    /// 600: the family `inter-semibold`.
    SemiBold,
    /// 700: the family `inter-bold`.
    Bold,
}

impl Weight {
    /// Every weight, lightest first.
    pub const ALL: [Self; 4] = [Self::Regular, Self::Medium, Self::SemiBold, Self::Bold];

    /// The `wght` axis value.
    #[must_use]
    pub const fn value(self) -> f32 {
        match self {
            Self::Regular => 400.0,
            Self::Medium => 500.0,
            Self::SemiBold => 600.0,
            Self::Bold => 700.0,
        }
    }

    /// The font data key and, except for regular, the family name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Regular => INTER_REGULAR,
            Self::Medium => "inter-medium",
            Self::SemiBold => "inter-semibold",
            Self::Bold => "inter-bold",
        }
    }

    /// The egui family that draws this weight. Only registered weights
    /// exist: asking egui for a family [`FontSetup`] did not add panics.
    ///
    /// The families are made once, so asking every frame costs a reference
    /// count rather than an allocation.
    #[must_use]
    pub fn family(self) -> FontFamily {
        static FAMILIES: LazyLock<[FontFamily; 4]> = LazyLock::new(|| {
            Weight::ALL.map(|weight| match weight {
                Weight::Regular => FontFamily::Proportional,
                other => FontFamily::Name(other.name().into()),
            })
        });
        let index = match self {
            Self::Regular => 0,
            Self::Medium => 1,
            Self::SemiBold => 2,
            Self::Bold => 3,
        };
        FAMILIES[index].clone()
    }

    /// A font at `size` points in this weight.
    #[must_use]
    pub fn font_id(self, size: f32) -> FontId {
        FontId::new(size, self.family())
    }
}

/// What egui's [`FontFamily::Monospace`] draws with.
#[derive(Clone, Debug)]
pub enum Monospace {
    /// egui's own monospace font (Hack, with the `default_fonts` feature),
    /// as ZapFast and Spotifast use.
    EguiDefault,
    /// The interface face at regular weight: with Inter, whose figures are
    /// tabular, readings keep their width without a second face (Solco).
    Inter,
    /// The face the platform draws fixed-pitch text with: the user's
    /// fixed-pitch font on macOS (Menlo, unless they chose another), Cascadia
    /// Mono on Windows 11 or else Consolas, and on Linux fontconfig's
    /// `monospace` (the terminal font a desktop such as Omarchy sets).
    /// Registered under [`SYSTEM_MONOSPACE`] ahead of egui's. Found once per
    /// process; when it cannot be found or read, egui's own draws instead.
    System,
    /// A face of the app's own, registered under `name`, ahead of egui's.
    Font {
        /// The font data key.
        name: String,
        /// The face.
        data: Arc<FontData>,
    },
}

/// Which fonts an app registers with egui. See the [crate] documentation.
#[derive(Clone, Debug)]
pub struct FontSetup {
    primary: Primary,
    local_font: Option<LocalFont>,
    weights: Vec<Weight>,
    monospace: Monospace,
    companions: Vec<(String, Arc<FontData>)>,
    system_fallbacks: bool,
}

impl Default for FontSetup {
    /// The platform's face at every [`Weight`], egui's monospace, and
    /// system fallbacks.
    fn default() -> Self {
        Self {
            primary: Primary::default(),
            local_font: None,
            weights: Weight::ALL.to_vec(),
            monospace: Monospace::EguiDefault,
            companions: Vec::new(),
            system_fallbacks: true,
        }
    }
}

impl FontSetup {
    /// Chooses the interface face: the platform's by default, or Inter.
    #[must_use]
    pub fn primary(mut self, primary: Primary) -> Self {
        self.primary = primary;
        self
    }

    /// Leads the interface families with a validated local font. The chosen
    /// [`Primary`] stays behind it for missing glyphs; monospace is unchanged.
    #[must_use]
    pub fn local_font(mut self, font: LocalFont) -> Self {
        self.local_font = Some(font);
        self
    }

    /// Registers only these weights. Regular is always registered, since
    /// it is egui's proportional family.
    #[must_use]
    pub fn weights(mut self, weights: &[Weight]) -> Self {
        self.weights = weights.to_vec();
        self
    }

    /// Chooses the monospace face.
    #[must_use]
    pub fn monospace(mut self, monospace: Monospace) -> Self {
        self.monospace = monospace;
        self
    }

    /// Adds a face right after the interface face in every family, ahead of egui's own
    /// fallbacks and the system ones, such as a bundled emoji font. Added in
    /// call order.
    #[must_use]
    pub fn companion(mut self, name: impl Into<String>, data: Arc<FontData>) -> Self {
        self.companions.push((name.into(), data));
        self
    }

    /// Whether to add installed fonts for scripts the interface face does
    /// not draw
    /// ([`system::fallbacks`]). On by default; demos and screenshot tests
    /// turn it off so the machine's fonts do not change the result.
    #[must_use]
    pub fn system_fallbacks(mut self, enabled: bool) -> Self {
        self.system_fallbacks = enabled;
        self
    }

    /// The font definitions, starting from egui's defaults.
    ///
    /// Each family lists, in order: its weight of the interface face, the
    /// companions, egui's own fonts, and the system fallbacks, each at that
    /// weight where its family has it. The first call with system fallbacks
    /// on scans the installed fonts (see [`system::fallbacks`]), and the
    /// first with [`Primary::System`] looks for the platform's face; later
    /// calls reuse both.
    #[must_use]
    pub fn definitions(&self) -> FontDefinitions {
        let fallbacks: &[system::Fallback] = if self.system_fallbacks {
            system::fallbacks()
        } else {
            &[]
        };
        let interface = match self.primary {
            Primary::System => system::interface(),
            #[cfg(feature = "inter")]
            Primary::Inter => None,
        };
        let monospace = match self.monospace {
            Monospace::System => system::monospace(),
            Monospace::EguiDefault | Monospace::Inter | Monospace::Font { .. } => None,
        };
        self.definitions_with(fallbacks, interface, monospace)
    }

    /// [`Self::definitions`] with the system fallbacks and the platform's
    /// interface and monospace faces given, for tests.
    fn definitions_with(
        &self,
        fallbacks: &'static [system::Fallback],
        interface: Option<&'static system::Interface>,
        system_monospace: Option<&'static system::Interface>,
    ) -> FontDefinitions {
        let mut fonts = FontDefinitions::default();
        let face = |weight: Weight| primary_face(interface, weight).map(Arc::new);
        let regular = face(Weight::Regular);
        let has_primary = regular.is_some();
        if let Some(regular) = regular {
            fonts.font_data.insert(INTER_REGULAR.to_owned(), regular);
        }
        for (name, data) in &self.companions {
            fonts.font_data.insert(name.clone(), data.clone());
        }

        let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
        let lead = usize::from(has_primary);
        if has_primary {
            proportional.insert(0, INTER_REGULAR.to_owned());
        }
        for (position, (name, _)) in self.companions.iter().enumerate() {
            proportional.insert(lead + position, name.clone());
        }

        let monospace_primary = match &self.monospace {
            Monospace::EguiDefault => None,
            Monospace::Inter => has_primary.then(|| INTER_REGULAR.to_owned()),
            Monospace::System => system_monospace.map(|face| {
                let data = system_face(face, Weight::Regular);
                fonts
                    .font_data
                    .insert(SYSTEM_MONOSPACE.to_owned(), Arc::new(data));
                SYSTEM_MONOSPACE.to_owned()
            }),
            Monospace::Font { name, data } => {
                fonts.font_data.insert(name.clone(), data.clone());
                Some(name.clone())
            }
        };
        let monospace = fonts.families.entry(FontFamily::Monospace).or_default();
        // Companions sit right behind the primary face, which for egui's
        // default monospace is its first entry.
        let primary = if let Some(name) = monospace_primary {
            monospace.insert(0, name);
            1
        } else {
            usize::from(!monospace.is_empty())
        };
        for (position, (name, _)) in self.companions.iter().enumerate() {
            monospace.insert(primary + position, name.clone());
        }

        // Each named weight falls back like the regular one.
        let behind: Vec<String> = fonts.families[&FontFamily::Proportional]
            .iter()
            .skip(lead)
            .cloned()
            .collect();
        for weight in &self.weights {
            if *weight == Weight::Regular {
                continue;
            }
            let mut family = Vec::new();
            if let Some(data) = face(*weight) {
                fonts.font_data.insert(weight.name().to_owned(), data);
                family.push(weight.name().to_owned());
            }
            family.extend(behind.iter().cloned());
            fonts.families.insert(weight.family(), family);
        }

        // Installed fonts come last, so they never replace the interface
        // face's Latin or the companions' glyphs.
        for fallback in fallbacks {
            // A heavier weight's own face goes right ahead of the regular
            // one, which still draws whatever that face lacks.
            for heavier in &fallback.heavier {
                if !self.weights.contains(&heavier.weight) {
                    continue;
                }
                // Scripts of one face can have different faces at a weight,
                // and an app can have named a face of its own like this.
                let base = format!("{}-{}", fallback.name, heavier.weight.value());
                let mut name = base.clone();
                let mut copy = 2;
                while fonts.font_data.contains_key(&name) {
                    name = format!("{base}-{copy}");
                    copy += 1;
                }
                let data =
                    fallback_face(heavier.bytes, heavier.index, fallback.scale, heavier.weight);
                fonts.font_data.insert(name.clone(), Arc::new(data));
                if let Some(family) = fonts.families.get_mut(&heavier.weight.family()) {
                    family.push(name);
                }
            }
            let data = fallback_face(
                fallback.bytes,
                fallback.index,
                fallback.scale,
                Weight::Regular,
            );
            fonts
                .font_data
                .insert(fallback.name.clone(), Arc::new(data));
            for family in fonts.families.values_mut() {
                family.push(fallback.name.clone());
            }
        }
        // epaint puts every fallback glyph on the leading face's baseline,
        // so the fallbacks follow a local face as they follow the interface
        // face, without a shift of their own.
        if let Some(font) = &self.local_font {
            font.lead(&mut fonts);
        }
        fonts
    }

    /// Builds the definitions and hands them to egui.
    pub fn install(&self, ctx: &egui::Context) {
        ctx.set_fonts(self.definitions());
    }
}

/// The interface face at `weight`: the platform's when one was found, else
/// Inter (with the `inter` feature), else none.
fn primary_face(interface: Option<&system::Interface>, weight: Weight) -> Option<FontData> {
    match interface {
        Some(interface) => Some(system_face(interface, weight)),
        None => inter_face(weight),
    }
}

/// A fallback face at `scale`. A variable one is drawn at `weight`, within
/// its range: a CJK face can default to Thin (100).
fn fallback_face(bytes: &'static [u8], index: u32, scale: f32, weight: Weight) -> FontData {
    let mut data = FontData::from_static(bytes);
    data.index = index;
    data.tweak.scale = scale;
    if let Ok(font) = skrifa::FontRef::from_index(bytes, index)
        && let Some(axis) = font
            .axes()
            .iter()
            .find(|axis| axis.tag().to_be_bytes() == *b"wght")
    {
        let value = weight.value().clamp(axis.min_value(), axis.max_value());
        data.tweak.coords = VariationCoords::new([(b"wght", value)]);
    }
    data
}

/// A system face at `weight`, with its variation coordinates.
fn system_face(found: &system::Interface, weight: Weight) -> FontData {
    let face = found.face(weight);
    let mut data = FontData::from_static(face.bytes);
    data.index = face.index;
    data.tweak.coords = VariationCoords::new(face.coords.iter().map(|(tag, value)| (tag, *value)));
    data
}

/// The optical size Inter is drawn at: its display cut, the top of its
/// `opsz` axis, whose tighter spacing and narrower letters read better in
/// an interface than the looser text cut at 14.
#[cfg(feature = "inter")]
const INTER_OPSZ: f32 = 32.0;

#[cfg(feature = "inter")]
#[allow(
    clippy::unnecessary_wraps,
    reason = "without the feature there is no face"
)]
fn inter_face(weight: Weight) -> Option<FontData> {
    let mut data = FontData::from_static(INTER);
    data.tweak.coords = VariationCoords::new([(b"wght", weight.value()), (b"opsz", INTER_OPSZ)]);
    Some(data)
}

#[cfg(not(feature = "inter"))]
fn inter_face(_weight: Weight) -> Option<FontData> {
    None
}

/// The face tests that run with and without the `inter` feature draw
/// with: Inter when it is bundled, so they do not depend on the machine.
#[cfg(all(test, feature = "inter"))]
const TESTED_PRIMARY: Primary = Primary::Inter;
#[cfg(all(test, not(feature = "inter")))]
const TESTED_PRIMARY: Primary = Primary::System;

#[cfg(test)]
mod system_primary_tests {
    use super::*;

    /// Each weight names its family, and asking again shares the name
    /// rather than allocating it: styles ask every frame.
    #[test]
    fn each_weight_has_one_family() {
        assert_eq!(Weight::Regular.family(), FontFamily::Proportional);
        for weight in [Weight::Medium, Weight::SemiBold, Weight::Bold] {
            let (FontFamily::Name(first), FontFamily::Name(again)) =
                (weight.family(), weight.family())
            else {
                panic!("{weight:?} draws with a named family");
            };
            assert_eq!(&*first, weight.name());
            assert!(Arc::ptr_eq(&first, &again), "{weight:?}");
        }
    }

    /// Inter's file, read as a system face would be, standing in for San
    /// Francisco or Segoe UI.
    fn stand_in() -> &'static system::Interface {
        let inter =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts/InterVariable.ttf");
        let choices = vec![system::interface_choice(inter); Weight::ALL.len()];
        Box::leak(Box::new(
            system::assemble_interface("Stand-in".into(), &choices).expect("a face"),
        ))
    }

    #[test]
    fn the_system_monospace_face_leads_the_monospace_family() {
        let emoji = stand_in().face(Weight::Regular).bytes;
        let fonts = FontSetup::default()
            .primary(TESTED_PRIMARY)
            .monospace(Monospace::System)
            .companion("emoji", Arc::new(FontData::from_static(emoji)))
            .definitions_with(&[], None, Some(stand_in()));
        assert_eq!(
            fonts.families[&FontFamily::Monospace][..2],
            [SYSTEM_MONOSPACE, "emoji"]
        );
        assert!(fonts.font_data.contains_key(SYSTEM_MONOSPACE));
        assert!(
            !fonts.families[&FontFamily::Proportional].contains(&SYSTEM_MONOSPACE.to_owned()),
            "the interface families are untouched"
        );
    }

    /// Without a face found, egui's own monospace draws, not the interface
    /// face.
    #[test]
    fn without_a_system_monospace_face_eguis_stays() {
        let egui = FontSetup::default()
            .primary(TESTED_PRIMARY)
            .system_fallbacks(false)
            .definitions_with(&[], None, None);
        let fonts = FontSetup::default()
            .primary(TESTED_PRIMARY)
            .monospace(Monospace::System)
            .definitions_with(&[], None, None);
        assert_eq!(
            fonts.families[&FontFamily::Monospace],
            egui.families[&FontFamily::Monospace]
        );
        assert!(!fonts.font_data.contains_key(SYSTEM_MONOSPACE));
    }

    #[test]
    fn the_system_face_leads_every_family_at_its_weight() {
        let fonts = FontSetup::default()
            .primary(Primary::System)
            .definitions_with(&[], Some(stand_in()), None);
        assert_eq!(fonts.families[&FontFamily::Proportional][0], INTER_REGULAR);
        for weight in Weight::ALL {
            let data = &fonts.font_data[weight.name()];
            let coords = data.tweak.coords.as_ref();
            assert!(
                coords
                    .iter()
                    .any(|(tag, value)| tag.to_be_bytes() == *b"wght" && *value == weight.value()),
                "{weight:?}"
            );
            assert!(coords.iter().any(|(tag, _)| tag.to_be_bytes() == *b"opsz"));
            assert_eq!(fonts.families[&weight.family()][0], weight.name());
        }
    }

    /// epaint puts fallback glyphs on the leading face's baseline itself, so
    /// a system interface face leaves the fallbacks' data as it was.
    #[test]
    fn fallbacks_follow_the_system_face_without_a_shift() {
        let fallbacks = system::tests_support::tall_yi_fallback();
        let before = FontSetup::default().definitions_with(fallbacks, None, None);
        let after = FontSetup::default().definitions_with(fallbacks, Some(stand_in()), None);
        let name = &fallbacks[0].name;
        assert_eq!(after.font_data[name].tweak, before.font_data[name].tweak);
        assert!(after.font_data[name].tweak.y_offset_factor.abs() < f32::EPSILON);
    }

    /// How epaint lays out `text` with `fallbacks`: each glyph's character,
    /// position, advance and drawn size.
    fn laid_out(
        fallbacks: &'static [system::Fallback],
        text: &str,
    ) -> Vec<(char, f32, f32, egui::Vec2)> {
        let definitions = FontSetup::default().definitions_with(fallbacks, None, None);
        let mut fonts = egui::epaint::text::Fonts::new(Default::default(), definitions);
        let galley = fonts.with_pixels_per_point(1.0).layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(14.0),
            egui::Color32::WHITE,
        );
        galley
            .rows
            .iter()
            .flat_map(|row| row.glyphs.iter())
            .map(|glyph| {
                (
                    glyph.chr,
                    glyph.pos.x,
                    glyph.advance_width,
                    glyph.uv_rect.size,
                )
            })
            .collect()
    }

    /// ZapFast #1264: a face chosen for another script that maps Bengali
    /// without its shaping drew the message ahead of the Bengali face, so
    /// its conjuncts fell apart. Registered in coverage order, every
    /// Bengali glyph comes from the Bengali face, shaped.
    #[test]
    fn bengali_is_shaped_by_the_bengali_face() {
        let text = "ম্যানেজার চেঞ্জ হবে কবে";
        let alone = laid_out(system::tests_support::bengali_fallback(), text);
        assert_eq!(
            laid_out(system::tests_support::bengali_fallbacks(true), text),
            alone
        );
        assert_ne!(
            laid_out(system::tests_support::bengali_fallbacks(false), text),
            alone,
            "the face without Bengali shaping draws it when registered first"
        );
        // The Bengali face joins ম্য into a consonant and a ya-phala: a
        // character with nothing of its own to draw.
        let joined = alone
            .iter()
            .filter(|(chr, _, advance, _)| *chr != ' ' && *advance == 0.0)
            .count();
        assert!(joined > 0, "{alone:?}");
    }

    #[test]
    fn without_any_interface_face_egui_draws_and_every_family_exists() {
        if cfg!(feature = "inter") {
            return;
        }
        let fonts = FontSetup::default()
            .primary(TESTED_PRIMARY)
            .monospace(Monospace::Inter)
            .definitions_with(&[], None, None);
        assert!(!fonts.font_data.contains_key(INTER_REGULAR));
        for weight in Weight::ALL {
            assert!(fonts.families.contains_key(&weight.family()), "{weight:?}");
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label(egui::RichText::new("Bold").font(Weight::Bold.font_id(14.0)));
        });
        output.textures_delta.clear();
    }
}

#[cfg(all(test, feature = "inter"))]
mod tests {
    use super::*;

    fn family(fonts: &FontDefinitions, family: &FontFamily) -> Vec<String> {
        fonts.families[family].clone()
    }

    #[test]
    fn the_platform_face_is_the_default() {
        assert_eq!(Primary::default(), Primary::System);
    }

    #[test]
    fn inter_leads_every_family_at_its_weight() {
        let fonts = FontSetup::default()
            .primary(Primary::Inter)
            .system_fallbacks(false)
            .definitions();
        assert_eq!(family(&fonts, &FontFamily::Proportional)[0], "inter");
        for weight in [Weight::Medium, Weight::SemiBold, Weight::Bold] {
            let names = family(&fonts, &weight.family());
            assert_eq!(names[0], weight.name());
            assert_eq!(
                names[1..],
                family(&fonts, &FontFamily::Proportional)[1..],
                "{weight:?} falls back like regular"
            );
            let coords = &fonts.font_data[weight.name()].tweak.coords;
            assert_eq!(
                coords,
                &VariationCoords::new([(b"wght", weight.value()), (b"opsz", INTER_OPSZ)])
            );
        }
        assert_ne!(
            family(&fonts, &FontFamily::Monospace)
                .first()
                .map(String::as_str),
            Some("inter"),
            "egui's monospace stays by default"
        );
    }

    #[test]
    fn only_chosen_weights_are_registered() {
        let fonts = FontSetup::default()
            .primary(Primary::Inter)
            .weights(&[Weight::SemiBold])
            .system_fallbacks(false)
            .definitions();
        assert!(fonts.families.contains_key(&Weight::SemiBold.family()));
        assert!(!fonts.families.contains_key(&Weight::Bold.family()));
        assert!(!fonts.font_data.contains_key(Weight::Medium.name()));
        assert!(fonts.font_data.contains_key(INTER_REGULAR));
    }

    #[test]
    fn companions_follow_inter_everywhere() {
        let emoji = Arc::new(FontData::from_static(INTER));
        let fonts = FontSetup::default()
            .primary(Primary::Inter)
            .companion("emoji", emoji)
            .system_fallbacks(false)
            .definitions();
        assert_eq!(
            family(&fonts, &FontFamily::Proportional)[..2],
            ["inter", "emoji"]
        );
        assert_eq!(
            family(&fonts, &Weight::Bold.family())[..2],
            ["inter-bold", "emoji"]
        );
        let monospace = family(&fonts, &FontFamily::Monospace);
        assert_eq!(monospace.iter().position(|name| name == "emoji"), Some(1));
    }

    #[test]
    fn the_monospace_face_is_the_apps_choice() {
        let fonts = FontSetup::default()
            .primary(Primary::Inter)
            .monospace(Monospace::Inter)
            .system_fallbacks(false)
            .definitions();
        assert_eq!(family(&fonts, &FontFamily::Monospace)[0], "inter");
        let plex = Arc::new(FontData::from_static(INTER));
        let fonts = FontSetup::default()
            .primary(Primary::Inter)
            .monospace(Monospace::Font {
                name: "plex-mono".into(),
                data: plex,
            })
            .companion("emoji", Arc::new(FontData::from_static(INTER)))
            .system_fallbacks(false)
            .definitions();
        assert_eq!(
            family(&fonts, &FontFamily::Monospace)[..2],
            ["plex-mono", "emoji"]
        );
        assert!(fonts.font_data.contains_key("plex-mono"));
    }

    #[test]
    fn variable_fallbacks_use_regular_instead_of_the_fonts_thin_default() {
        let bytes = include_bytes!("../tests/fixtures/cjk/CjkVariableTest.otf");
        let font = skrifa::FontRef::new(bytes).expect("CJK fixture");
        let axis = font
            .axes()
            .iter()
            .find(|axis| axis.tag().to_be_bytes() == *b"wght")
            .expect("weight axis");
        assert_eq!(axis.default_value(), 100.0);
        let fallbacks = Box::leak(Box::new([system::Fallback {
            name: "fallback-han".into(),
            bytes,
            index: 0,
            scale: 1.0,
            heavier: Vec::new(),
        }]));
        let fonts = FontSetup::default().definitions_with(fallbacks, None, None);
        assert_eq!(
            fonts.font_data["fallback-han"].tweak.coords,
            VariationCoords::new([(b"wght", 400.0)])
        );
        for family in fonts.families.values() {
            assert_eq!(family.last().map(String::as_str), Some("fallback-han"));
        }
    }

    /// Bold Arabic in a bold label was drawn at regular weight, since every
    /// weight fell back to the one regular face.
    #[test]
    fn heavier_weights_fall_back_to_their_own_faces_first() {
        let bytes = include_bytes!("../tests/fixtures/cjk/CjkVariableTest.otf");
        let heavier = |weight| system::Heavier {
            weight,
            bytes,
            index: 0,
        };
        let fallbacks = Box::leak(Box::new([system::Fallback {
            name: "fallback-han".into(),
            bytes,
            index: 0,
            scale: 1.1,
            heavier: vec![heavier(Weight::SemiBold), heavier(Weight::Bold)],
        }]));
        let fonts = FontSetup::default().definitions_with(fallbacks, None, None);
        for (weight, own) in [
            (Weight::SemiBold, "fallback-han-600"),
            (Weight::Bold, "fallback-han-700"),
        ] {
            let names = family(&fonts, &weight.family());
            assert_eq!(names[names.len() - 2..], [own, "fallback-han"]);
            let tweak = &fonts.font_data[own].tweak;
            assert_eq!(
                tweak.coords,
                VariationCoords::new([(b"wght", weight.value())])
            );
            assert!((tweak.scale - 1.1).abs() < f32::EPSILON);
        }
        // Weights without a face of their own, and monospace, stay regular.
        for other in [
            Weight::Regular.family(),
            Weight::Medium.family(),
            FontFamily::Monospace,
        ] {
            let names = family(&fonts, &other);
            assert_eq!(names.last().map(String::as_str), Some("fallback-han"));
            assert!(!names.iter().any(|name| name.starts_with("fallback-han-")));
        }
        // Only the weights an app registers are loaded.
        let fonts = FontSetup::default()
            .weights(&[Weight::SemiBold])
            .definitions_with(fallbacks, None, None);
        assert!(!fonts.font_data.contains_key("fallback-han-700"));
    }

    #[test]
    fn heavier_faces_never_replace_a_face_of_the_same_name() {
        let bytes = include_bytes!("../tests/fixtures/yi/YiTest.ttf");
        let bold = |bytes| system::Heavier {
            weight: Weight::Bold,
            bytes,
            index: 0,
        };
        let other = include_bytes!("../tests/fixtures/tai-le/TaiLeTest.ttf");
        let fallbacks = Box::leak(Box::new([system::Fallback {
            name: "fallback-yi".into(),
            bytes,
            index: 0,
            scale: 1.0,
            heavier: vec![bold(bytes), bold(other)],
        }]));
        let own = Arc::new(FontData::from_static(include_bytes!(
            "../tests/fixtures/tai-le/LimbuTest.ttf"
        )));
        let fonts = FontSetup::default()
            .companion("fallback-yi-700", own.clone())
            .definitions_with(fallbacks, None, None);
        assert!(Arc::ptr_eq(&fonts.font_data["fallback-yi-700"], &own));
        let names = family(&fonts, &Weight::Bold.family());
        assert_eq!(
            names[names.len() - 3..],
            ["fallback-yi-700-2", "fallback-yi-700-3", "fallback-yi"]
        );
        let last: &[u8] = (*fonts.font_data["fallback-yi-700-3"].font).as_ref();
        assert_eq!(last, other);
    }

    #[test]
    fn variable_fallbacks_clamp_regular_to_the_supported_weight_range() {
        let fallbacks = Box::leak(Box::new([system::Fallback {
            name: "fallback-han".into(),
            bytes: include_bytes!("../tests/fixtures/cjk/CjkMediumToBlackTest.otf"),
            index: 0,
            scale: 1.0,
            heavier: Vec::new(),
        }]));
        let fonts = FontSetup::default().definitions_with(fallbacks, None, None);
        assert_eq!(
            fonts.font_data["fallback-han"].tweak.coords,
            VariationCoords::new([(b"wght", 500.0)])
        );
    }

    #[test]
    fn variable_fallbacks_read_the_selected_collection_face() {
        let bytes = include_bytes!("../tests/fixtures/cjk/CjkCollectionTest.ttc");
        for (index, expected) in [
            (0, VariationCoords::default()),
            (1, VariationCoords::new([(b"wght", 400.0)])),
        ] {
            let fallbacks = Box::leak(Box::new([system::Fallback {
                name: "fallback-han".into(),
                bytes,
                index,
                scale: 1.0,
                heavier: Vec::new(),
            }]));
            let fonts = FontSetup::default().definitions_with(fallbacks, None, None);
            let data = &fonts.font_data["fallback-han"];
            assert_eq!(data.index, index);
            assert_eq!(data.tweak.coords, expected, "face {index}");
        }
    }

    #[test]
    fn static_fallbacks_keep_their_original_coordinates() {
        let fallbacks = Box::leak(Box::new([system::Fallback {
            name: "fallback-yi".into(),
            bytes: include_bytes!("../tests/fixtures/yi/YiTest.ttf"),
            index: 0,
            scale: 1.0,
            heavier: Vec::new(),
        }]));
        let fonts = FontSetup::default().definitions_with(fallbacks, None, None);
        assert_eq!(
            fonts.font_data["fallback-yi"].tweak.coords,
            VariationCoords::default()
        );
    }

    #[test]
    fn system_fallbacks_come_last_with_their_adjustments() {
        let fallbacks: &'static [system::Fallback] = Box::leak(Box::new([system::Fallback {
            name: "fallback-arabic".into(),
            bytes: INTER,
            index: 0,
            scale: 1.1,
            heavier: Vec::new(),
        }]));
        let fonts = FontSetup::default().definitions_with(fallbacks, None, None);
        for names in fonts.families.values() {
            assert_eq!(names.last().map(String::as_str), Some("fallback-arabic"));
        }
        let tweak = &fonts.font_data["fallback-arabic"].tweak;
        assert!((tweak.scale - 1.1).abs() < f32::EPSILON);
        assert!(
            tweak.y_offset_factor.abs() < f32::EPSILON,
            "no shift of its own"
        );
    }

    #[test]
    fn figures_are_tabular() {
        let ctx = egui::Context::default();
        FontSetup::default()
            .primary(Primary::Inter)
            .system_fallbacks(false)
            .install(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let width = |text: &str| {
                ui.painter()
                    .layout_no_wrap(
                        text.to_owned(),
                        Weight::Regular.font_id(13.0),
                        egui::Color32::WHITE,
                    )
                    .rect
                    .width()
            };
            // With proportional figures "1:11" is far narrower than "8:88",
            // and timers jitter as they count.
            assert!((width("1:11") - width("8:88")).abs() < 0.01);
        });
        output.textures_delta.clear();
    }

    /// Compares each painted glyph, raster offset included, with the same
    /// glyph drawn by its untweaked face: `glyph.pos` alone misses the
    /// `FontTweak`, which moves the glyph's texture.
    #[test]
    fn fallback_glyphs_are_painted_on_the_latin_baseline() {
        // A 0.5 em line gap, as Hiragino Sans declares: egui 0.37 centred
        // such a face's line box on Inter's and drew it a quarter em low.
        let yi = system::tests_support::tall_yi_fallback();
        let character = '\u{a248}';
        for pixels_per_point in [1.0, 1.5, 2.0] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(pixels_per_point);
            let mut fonts = FontSetup::default().definitions_with(yi, None, None);
            let mut raw = (*fonts.font_data[&yi[0].name]).clone();
            raw.tweak.y_offset_factor = 0.0;
            fonts.font_data.insert("raw".into(), Arc::new(raw));
            fonts
                .families
                .insert(FontFamily::Name("raw".into()), vec!["raw".into()]);
            ctx.set_fonts(fonts);
            ctx.run_ui(egui::RawInput::default(), |_| {})
                .textures_delta
                .clear();
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                for weight in Weight::ALL {
                    for size in [14.0, 28.0] {
                        let layout = |text: String, family: FontFamily| {
                            ui.painter().layout_no_wrap(
                                text,
                                FontId::new(size, family),
                                egui::Color32::WHITE,
                            )
                        };
                        let raw = layout(character.to_string(), FontFamily::Name("raw".into()));
                        let galley = layout(format!("A{character}A"), weight.family());
                        let row = &galley.rows[0];
                        let glyph = row.glyphs.iter().find(|g| g.chr == character).unwrap();
                        let raw_row = &raw.rows[0];
                        let raw_glyph = &raw_row.glyphs[0];
                        let top = row.visuals.mesh.vertices[glyph.first_vertex as usize].pos.y;
                        let raw_top = raw_row.visuals.mesh.vertices
                            [raw_glyph.first_vertex as usize]
                            .pos
                            .y;
                        let baseline = top - raw_top + raw_glyph.pos.y;
                        let latin = row.glyphs[0].pos.y;
                        // Glyphs and their offsets snap to pixels separately.
                        let error = (baseline - latin).abs() * pixels_per_point;
                        assert!(
                            error <= 1.01,
                            "{weight:?} {size} pt at {pixels_per_point}x: {error} px apart"
                        );
                    }
                }
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn weights_name_their_families() {
        assert_eq!(Weight::Regular.family(), FontFamily::Proportional);
        assert_eq!(
            Weight::Bold.font_id(12.0),
            FontId::new(12.0, FontFamily::Name("inter-bold".into()))
        );
    }
}
