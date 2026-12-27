//! The heavier faces of a fallback's family, so bold text in a script the
//! interface face lacks is bold too.

use std::path::{Path, PathBuf};

use skrifa::MetadataProvider as _;

use super::interface::{Candidate, choose_weights};
use super::{Heavier, draws, map, map_for_life};
use crate::Weight;

/// An installed upright face, with what tells it from the rest of its family.
#[derive(Clone, Debug)]
pub(crate) struct Cut {
    /// The typographic family name, else the family name. `Noto Sans Arabic
    /// SemiBold` is of typographic family `Noto Sans Arabic`.
    family: String,
    /// The width, so a condensed bold never stands in for a normal one.
    stretch: f32,
    face: Candidate,
}

impl Cut {
    /// Reads a face's family, width and weight. `None` for a slanted face and
    /// for one without a name.
    pub(crate) fn read(path: &Path, index: u32, font: &skrifa::FontRef<'_>) -> Option<Self> {
        use skrifa::string::StringId;

        let attributes = font.attributes();
        if attributes.style != skrifa::attribute::Style::Normal {
            return None;
        }
        let family = [StringId::TYPOGRAPHIC_FAMILY_NAME, StringId::FAMILY_NAME]
            .into_iter()
            .find_map(|id| font.localized_strings(id).english_or_first())?
            .to_string();
        let variable = font
            .axes()
            .iter()
            .any(|axis| axis.tag().to_be_bytes() == *b"wght");
        Some(Self {
            family,
            stretch: attributes.stretch.ratio(),
            face: Candidate {
                path: path.to_path_buf(),
                index,
                weight: attributes.weight.value(),
                variable,
            },
        })
    }
}

/// The faces that draw the weights above regular beside the face `index` of
/// `path`, whose bytes are `bytes`. A face that varies in weight serves them
/// all. A static one hands each to the nearest weight of its family among
/// `cuts` that draws `probe`, and a weight nearest to the face itself is left
/// out: the face already draws it.
pub(crate) fn heavier(
    path: &Path,
    index: u32,
    bytes: &'static [u8],
    probe: char,
    cuts: &[Cut],
) -> Vec<Heavier> {
    let Some(own) = cuts
        .iter()
        .find(|cut| cut.face.path == path && cut.face.index == index)
    else {
        return Vec::new();
    };
    let mut family = vec![own.face.clone()];
    if !own.face.variable {
        family.extend(
            cuts.iter()
                .filter(|cut| {
                    !cut.face.variable
                        && cut.face.weight > own.face.weight
                        && (cut.stretch - own.stretch).abs() < f32::EPSILON
                        && cut.family == own.family
                        && covers(&cut.face, probe)
                })
                .map(|cut| cut.face.clone()),
        );
    }
    let mut mapped: Vec<(PathBuf, &'static [u8])> = vec![(path.to_path_buf(), bytes)];
    Weight::ALL
        .into_iter()
        .zip(choose_weights(&family).unwrap_or_default())
        .filter(|(weight, choice)| {
            *weight != Weight::Regular
                && (own.face.variable || choice.path != path || choice.index != index)
        })
        .filter_map(|(weight, choice)| {
            let known = mapped.iter().find(|(known, _)| *known == choice.path);
            let bytes = if let Some((_, bytes)) = known {
                *bytes
            } else {
                let bytes = map_for_life(&choice.path)?;
                mapped.push((choice.path, bytes));
                bytes
            };
            Some(Heavier {
                weight,
                bytes,
                index: choice.index,
            })
        })
        .collect()
}

/// Whether a face draws `probe`. A family can be split into files by script,
/// so one of its weights can lack a script another draws.
fn covers(face: &Candidate, probe: char) -> bool {
    map(&face.path).is_some_and(|data| {
        skrifa::FontRef::from_index(&data, face.index).is_ok_and(|font| draws(&font, probe))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::faces;

    const YI: char = '\u{a248}';

    /// A copy of the Yi fixture that says it weighs `weight` and is `width`
    /// wide (5 is normal), as the `OS/2` table counts them.
    fn write(dir: &Path, name: &str, weight: u16, width: u16) -> PathBuf {
        let mut bytes = include_bytes!("../../tests/fixtures/yi/YiTest.ttf").to_vec();
        let tables = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
        let record = (0..tables)
            .map(|table| 12 + table * 16)
            .find(|record| bytes[*record..record + 4] == *b"OS/2")
            .unwrap();
        let offset = u32::from_be_bytes(bytes[record + 8..record + 12].try_into().unwrap());
        let offset = offset as usize;
        bytes[offset + 4..offset + 6].copy_from_slice(&weight.to_be_bytes());
        bytes[offset + 6..offset + 8].copy_from_slice(&width.to_be_bytes());
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn cuts(paths: &[&PathBuf]) -> Vec<Cut> {
        paths
            .iter()
            .flat_map(|path| {
                let data = std::fs::read(path).unwrap();
                faces(&data)
                    .iter()
                    .filter_map(|(index, font)| Cut::read(path, *index, font))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The weight each heavier face says it has, beside the one it draws.
    fn drawn(found: &[Heavier]) -> Vec<(Weight, f32)> {
        found
            .iter()
            .map(|face| {
                let font = skrifa::FontRef::from_index(face.bytes, face.index).unwrap();
                (face.weight, font.attributes().weight.value())
            })
            .collect()
    }

    #[test]
    fn a_static_family_draws_heavier_weights_with_its_nearest_face() {
        let dir = tempfile::tempdir().unwrap();
        let regular = write(dir.path(), "Regular.ttf", 400, 5);
        let bold = write(dir.path(), "Bold.ttf", 700, 5);
        let bytes = map_for_life(&regular).unwrap();
        let found = heavier(&regular, 0, bytes, YI, &cuts(&[&bold, &regular]));
        // Medium is nearest regular, which the fallback itself draws.
        assert_eq!(
            drawn(&found),
            [(Weight::SemiBold, 700.0), (Weight::Bold, 700.0)]
        );
    }

    #[test]
    fn a_face_that_does_not_belong_is_never_the_bold() {
        let dir = tempfile::tempdir().unwrap();
        let regular = write(dir.path(), "Regular.ttf", 400, 5);
        let condensed = write(dir.path(), "CondensedBold.ttf", 700, 3);
        let light = write(dir.path(), "Light.ttf", 300, 5);
        let bytes = map_for_life(&regular).unwrap();
        let mut installed = cuts(&[&regular, &condensed, &light]);
        assert!(heavier(&regular, 0, bytes, YI, &installed).is_empty());

        // Another family's bold, and one that lacks the script.
        let bold = write(dir.path(), "Bold.ttf", 700, 5);
        let mut other = cuts(&[&bold]);
        other[0].family = "Another family".into();
        installed.extend(other);
        assert!(heavier(&regular, 0, bytes, YI, &installed).is_empty());
        let installed = cuts(&[&regular, &bold]);
        assert!(heavier(&regular, 0, bytes, '\u{0627}', &installed).is_empty());
    }

    /// The nearest weight can be a file of the family that lacks the script,
    /// beside a farther one that draws it.
    #[test]
    fn a_nearer_face_without_the_script_does_not_hide_one_that_draws_it() {
        let dir = tempfile::tempdir().unwrap();
        let regular = write(dir.path(), "Regular.ttf", 400, 5);
        let black = write(dir.path(), "Black.ttf", 900, 5);
        let lacking = dir.path().join("Bold.ttf");
        let limbu = include_bytes!("../../tests/fixtures/tai-le/LimbuTest.ttf");
        std::fs::write(&lacking, limbu).unwrap();
        let mut installed = cuts(&[&regular, &lacking, &black]);
        installed[1].family = installed[0].family.clone();
        installed[1].stretch = installed[0].stretch;
        installed[1].face.weight = 700.0;
        let bytes = map_for_life(&regular).unwrap();
        let found = heavier(&regular, 0, bytes, YI, &installed);
        assert_eq!(drawn(&found), [(Weight::Bold, 900.0)]);
    }

    #[test]
    fn a_variable_face_draws_every_heavier_weight_itself() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cjk/CjkCollectionTest.ttc");
        let bytes = map_for_life(&path).unwrap();
        let found = heavier(&path, 1, bytes, '中', &cuts(&[&path]));
        let weights: Vec<_> = found.iter().map(|face| face.weight).collect();
        assert_eq!(weights, [Weight::Medium, Weight::SemiBold, Weight::Bold]);
        assert!(found.iter().all(|face| face.index == 1));
        assert!(found.iter().all(|face| std::ptr::eq(face.bytes, bytes)));
    }
}
