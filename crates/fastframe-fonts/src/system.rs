//! Installed fonts for the scripts Inter does not draw.
//!
//! Inter covers Latin, Greek and Cyrillic. Bundling a font for every other
//! script would add hundreds of megabytes, so one suitable face per script
//! is borrowed from what the desktop already has.
//!
//! - macOS answers per script itself, in the language the user reads:
//!   CoreText names the face it would draw with, and its cascade behind it.
//! - Linux and Windows offer nothing equivalent, so every installed font is
//!   probed (a memory map touches only the header, names and character map)
//!   and the best regular sans face per script is kept. On Linux the
//!   directories come from fontconfig's configuration (NixOS lists its store
//!   paths only there), the XDG data directories, Flatpak's host fonts and
//!   the per-user directories.
//!
//! Each chosen face then sits with Inter: epaint puts every fallback glyph on
//! the primary face's baseline, whatever the fallback's own vertical metrics,
//! and Arabic is enlarged so it reads as large as Latin text beside it.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use skrifa::MetadataProvider as _;

#[cfg(any(target_os = "macos", test))]
mod han;
mod heavier;
mod interface;
#[cfg(target_os = "macos")]
mod macos;
mod monospace;

#[cfg(test)]
pub(crate) use interface::{Choice, assemble as assemble_interface};
pub(crate) use interface::{Interface, interface};
pub(crate) use monospace::monospace;

/// A choice of the first face of `path` for an interface weight, for tests.
#[cfg(test)]
pub(crate) fn interface_choice(path: PathBuf) -> Choice {
    Choice { path, index: 0 }
}

/// An installed face registered as a fallback.
#[derive(Clone, Debug, PartialEq)]
pub struct Fallback {
    /// The font data key: `fallback-<script>`, after the first script that
    /// chose the face.
    pub name: String,
    /// The font file, memory-mapped for the life of the process.
    pub bytes: &'static [u8],
    /// The face within a collection.
    pub index: u32,
    /// Size relative to Inter, so the script reads as large as Latin text
    /// (above 1 only for small Arabic faces).
    pub scale: f32,
    /// What draws the weights above regular, lightest first. A weight left
    /// out is drawn by the face itself.
    pub heavier: Vec<Heavier>,
}

/// The face that draws one weight of a [`Fallback`]: its family's own face
/// for that weight, or the same face where it varies in weight.
#[derive(Clone, Debug, PartialEq)]
pub struct Heavier {
    /// The weight it draws.
    pub weight: crate::Weight,
    /// The font file, memory-mapped for the life of the process.
    pub bytes: &'static [u8],
    /// The face within a collection.
    pub index: u32,
}

/// A script Inter does not cover: its name, a character to probe for, and a
/// fragment of the family names drawn for it.
///
/// One face is chosen per entry, in this order. A face covering several
/// scripts (a pan-CJK collection covers three) is registered once, under
/// the first. Glyphs are rasterized only when used.
pub(crate) const SCRIPTS: &[(&str, char, &str)] = &[
    ("han", '\u{4e2d}', "cjk"),
    // 们, a simplified character a Japanese face lacks. Where the Han face
    // is Japanese (macOS answers Hiragino Sans on an English desktop), this
    // registers a Chinese face behind it, so 们, 谢 and 联 do not draw as
    // boxes. Where the Han face already draws it, nothing is added.
    ("hans", '\u{4eec}', "cjk"),
    ("kana", '\u{3042}', "cjk"),
    ("hangul", '\u{d55c}', "cjk"),
    ("arabic", '\u{0627}', "arabic"),
    ("hebrew", '\u{05d0}', "hebrew"),
    ("thai", '\u{0e01}', "thai"),
    ("lao", '\u{0e81}', "lao"),
    ("khmer", '\u{1780}', "khmer"),
    ("myanmar", '\u{1000}', "myanmar"),
    ("devanagari", '\u{0915}', "devanagari"),
    ("bengali", '\u{0995}', "bengali"),
    ("gurmukhi", '\u{0a15}', "gurmukhi"),
    ("gujarati", '\u{0a95}', "gujarati"),
    ("tamil", '\u{0ba4}', "tamil"),
    ("telugu", '\u{0c15}', "telugu"),
    ("kannada", '\u{0c95}', "kannada"),
    ("malayalam", '\u{0d15}', "malayalam"),
    ("sinhala", '\u{0d9a}', "sinhala"),
    ("armenian", '\u{0531}', "armenian"),
    ("georgian", '\u{10d0}', "georgian"),
    ("ethiopic", '\u{1200}', "ethiopic"),
    ("cherokee", '\u{13a0}', "cherokee"),
    ("yi", '\u{a248}', "yi"),
    // Scripts people write their names in, each with a face Windows ships
    // or one from Noto's main set, and some borrowed as Latin look-alikes:
    // `Jᥱ́᥉᥉ιᥴᥲ` (ZapFast #1159) writes Tai Le and a Limbu digit, and Lisu
    // capitals pass for Latin ones.
    ("tibetan", '\u{0f40}', "tibetan"),
    ("mongolian", '\u{1820}', "mongolian"),
    ("thaana", '\u{0780}', "thaana"),
    ("syriac", '\u{0710}', "syriac"),
    ("oriya", '\u{0b15}', "oriya"),
    ("ol-chiki", '\u{1c5a}', "ol chiki"),
    ("chakma", '\u{11107}', "chakma"),
    ("meetei-mayek", '\u{abc0}', "meetei mayek"),
    ("limbu", '\u{1901}', "limbu"),
    ("tai-le", '\u{1950}', "tai le"),
    ("new-tai-lue", '\u{1980}', "new tai lue"),
    ("nko", '\u{07ca}', "nko"),
    ("tifinagh", '\u{2d30}', "tifinagh"),
    ("vai", '\u{a500}', "vai"),
    ("adlam", '\u{1e900}', "adlam"),
    ("canadian-syllabics", '\u{1401}', "canadian aboriginal"),
    ("osage", '\u{104b0}', "osage"),
    ("lisu", '\u{a4d0}', "lisu"),
    // Ornamental and styled characters people put in display names.
    ("javanese", '\u{a9c1}', "javanese"),
    ("math", '\u{1d4d0}', "math"),
    ("enclosed", '\u{24b6}', "symbol"),
    ("symbols", '\u{2605}', "symbol"),
    ("suits", '\u{2661}', "symbol"),
];

/// How deep to walk each font directory. Distributions nest a level or two
/// (`/usr/share/fonts/truetype/noto`); the bound also ends symlink loops.
const FONT_SCAN_DEPTH: usize = 4;

/// A collection says how many faces it holds, and a corrupt file can say
/// billions. No real one holds more than a few dozen.
pub(crate) const MAX_FACES: u32 = 64;

/// One installed face per script Inter does not draw.
///
/// Found once per process (a walk of every installed font, or a question per
/// script to CoreText) and reused by every window the app creates. The
/// result depends on the machine and may be empty.
pub fn fallbacks() -> &'static [Fallback] {
    static FONTS: OnceLock<Vec<Fallback>> = OnceLock::new();
    FONTS.get_or_init(|| {
        #[cfg(target_os = "macos")]
        let found = macos::load();
        #[cfg(not(target_os = "macos"))]
        let found = scan();
        found.into_iter().map(adjusted).collect()
    })
}

/// A face found for `script`, before adjusting it to Inter.
pub(crate) struct Found {
    pub(crate) script: &'static str,
    pub(crate) bytes: &'static [u8],
    pub(crate) index: u32,
    /// The file it was read from, for the log.
    pub(crate) path: std::path::PathBuf,
    pub(crate) heavier: Vec<Heavier>,
}

fn adjusted(found: Found) -> Fallback {
    let scale = if found.script == "arabic" {
        arabic_scale(found.bytes, found.index)
    } else {
        1.0
    };
    // At info, so a user's ordinary log says which face draws each script
    // when one looks wrong.
    log::info!(
        "{} fallback: {} ({}, face {}), scale {scale:.2}",
        found.script,
        family_name(found.bytes, found.index).unwrap_or_else(|| "unnamed".into()),
        found.path.display(),
        found.index,
    );
    Fallback {
        name: format!("fallback-{}", found.script),
        bytes: found.bytes,
        index: found.index,
        scale,
        heavier: found.heavier,
    }
}

/// A face's family name, as the font names it in English if it can.
fn family_name(bytes: &[u8], index: u32) -> Option<String> {
    skrifa::FontRef::from_index(bytes, index)
        .ok()?
        .localized_strings(skrifa::string::StringId::FAMILY_NAME)
        .english_or_first()
        .map(|name| name.to_string())
}

/// Whether a face belongs to `family`, under its typographic family name
/// or its family name, ignoring case. A family with more than four styles
/// writes the shared name only in the typographic one (`Segoe UI Semibold`
/// is typographic family `Segoe UI`).
#[cfg_attr(
    not(windows),
    allow(dead_code, reason = "only Windows looks faces up by family")
)]
pub(crate) fn named(font: &skrifa::FontRef<'_>, family: &str) -> bool {
    [
        skrifa::string::StringId::TYPOGRAPHIC_FAMILY_NAME,
        skrifa::string::StringId::FAMILY_NAME,
    ]
    .iter()
    .any(|id| {
        font.localized_strings(*id)
            .english_or_first()
            .is_some_and(|name| name.to_string().eq_ignore_ascii_case(family))
    })
}

/// Whether a registered face already provides a usable outline.
fn already_draws(found: &[Found], probe: char) -> bool {
    found.iter().any(|face| {
        skrifa::FontRef::from_index(face.bytes, face.index).is_ok_and(|font| draws(&font, probe))
    })
}

/// Every face in a font file, up to [`MAX_FACES`].
pub(crate) fn faces(data: &[u8]) -> Vec<(u32, skrifa::FontRef<'_>)> {
    match skrifa::raw::FileRef::new(data) {
        Ok(skrifa::raw::FileRef::Font(font)) => vec![(0, font)],
        Ok(skrifa::raw::FileRef::Collection(collection)) => (0..collection.len().min(MAX_FACES))
            .filter_map(|index| collection.get(index).ok().map(|font| (index, font)))
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Whether a face draws `character`: a character map entry alone is not
/// enough, since bitmap and colour-only fonts map characters and draw
/// nothing epaint can rasterize.
pub(crate) fn draws(font: &skrifa::FontRef<'_>, character: char) -> bool {
    let outlines = font.outline_glyphs();
    font.charmap()
        .map(character)
        .is_some_and(|glyph| outlines.get(glyph).is_some())
}

/// Reads a font file through a read-only memory map, so probing touches only
/// the pages holding its header, names and character map. Reading every
/// font on a normal Linux tree whole costs half a second; mapping them costs
/// a tenth of that.
#[allow(
    unsafe_code,
    reason = "memory mapping is the only way to probe fonts without reading them whole"
)]
pub(crate) fn map(path: &Path) -> Option<memmap2::Mmap> {
    let file = std::fs::File::open(path).ok()?;
    // SAFETY: the mapping is read-only. Probing drops it before returning;
    // `map_for_life` keeps it. A font file rewritten underneath it while it is
    // held could fault, the same bet every font enumerator on the platform
    // makes.
    unsafe { memmap2::Mmap::map(&file) }.ok()
}

/// Maps a font file and keeps the mapping for the life of the process.
///
/// epaint borrows a face's bytes for as long as the fonts are installed, and
/// every window installs them. Mapping instead of reading means the process
/// holds only the pages it draws from, as clean file-backed memory the system
/// can drop and reload: a Hangul fallback is a 55 MB collection on macOS.
/// A font file truncated in place while the app runs could fault on a later
/// glyph; package managers and font installers replace files instead.
pub(crate) fn map_for_life(path: &Path) -> Option<&'static [u8]> {
    Some(Box::leak(Box::new(map(path)?)))
}

/// Inter's x-height in ems (the top of `x`, 1118 units of 2048), which
/// Arabic faces are measured against.
const INTER_X_HEIGHT: f32 = 1118.0 / 2048.0;

/// Whether a face has the vertical metrics epaint lays a line out with: units
/// per em and a line box of some height.
pub(crate) fn has_line_metrics(bytes: &[u8], index: u32) -> bool {
    let Ok(font) = skrifa::FontRef::from_index(bytes, index) else {
        return false;
    };
    let metrics = font.metrics(
        skrifa::instance::Size::unscaled(),
        skrifa::instance::LocationRef::default(),
    );
    metrics.units_per_em > 0 && metrics.ascent - metrics.descent + metrics.leading > 0.0
}

/// How much to enlarge an Arabic face so it reads as large as Inter.
///
/// Arabic letters sit lower than Latin ones, and many system faces draw them
/// small beside Inter. The body of heh (ه), a letter without ascenders or
/// descenders, plays the part of the x-height. Faces already drawn to match
/// Latin text are left alone.
fn arabic_scale(bytes: &[u8], index: u32) -> f32 {
    let height = |bytes: &[u8], index: u32, probe: char| -> Option<f32> {
        let font = skrifa::FontRef::from_index(bytes, index).ok()?;
        let glyph = font.charmap().map(probe)?;
        let bounds = font
            .glyph_metrics(
                skrifa::instance::Size::unscaled(),
                skrifa::instance::LocationRef::default(),
            )
            .bounds(glyph)?;
        let units = f32::from(
            font.metrics(
                skrifa::instance::Size::unscaled(),
                skrifa::instance::LocationRef::default(),
            )
            .units_per_em,
        );
        Some((bounds.y_max - bounds.y_min.max(0.0)) / units)
    };
    match height(bytes, index, '\u{0647}') {
        Some(arabic) if arabic > 0.0 => scale_for(INTER_X_HEIGHT, arabic),
        _ => 1.0,
    }
}

/// The scale that brings `arabic` to `latin`: never smaller, at most 25%
/// larger so Arabic stays in proportion, and 1 for differences too small to
/// see.
fn scale_for(latin: f32, arabic: f32) -> f32 {
    let scale = (latin / arabic).clamp(1.0, 1.25);
    if scale < 1.04 {
        1.0
    } else {
        (scale * 100.0).round() / 100.0
    }
}

/// Whether a path names a font file this can open.
fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "ttf" | "otf" | "ttc" | "otc"
            )
        })
}

#[cfg(not(target_os = "macos"))]
pub(crate) use scan::scan;

/// The ranking that serves platforms with no answer of their own. Compiled
/// everywhere so its tests run on every platform; only Linux and Windows
/// call it.
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod scan {
    use super::heavier::{Cut, heavier};
    use super::{FONT_SCAN_DEPTH, Found, SCRIPTS, draws, faces, is_font_file, map, map_for_life};
    use skrifa::MetadataProvider as _;
    use skrifa::raw::TableProvider as _;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    /// The regional cut of a pan-CJK font a locale reads, longest prefix
    /// first.
    const HAN_REGIONS: &[(&str, &str)] = &[
        ("zh_tw", "tc"),
        ("zh_hant", "tc"),
        ("zh_hk", "hk"),
        ("zh_mo", "hk"),
        ("zh", "sc"),
        ("ja", "jp"),
        ("ko", "kr"),
    ];

    /// Windows' interface faces whose names say neither "sans" nor "UI".
    const WINDOWS_INTERFACE: &[&str] = &["malgun gothic"];

    /// The face Windows itself draws a script with, by the script's hint,
    /// where the face's name says neither the script nor "UI" (Nirmala UI
    /// and Leelawadee UI already count as interface faces). Each counts as
    /// drawn for that script and as an interface face, one point behind a
    /// face that names the script and calls itself sans, so an installed
    /// Noto face still wins and any other face that maps the script loses.
    ///
    /// The Chinese, Japanese and Korean faces end in "UI" too, but any
    /// installed font that calls itself sans would tie with them and could
    /// win on its file name, as TI-Nspire Sans did (Spotifast #1675).
    const WINDOWS_SCRIPT_FACES: &[(&str, &str)] = &[
        ("cjk", "microsoft yahei ui"),
        ("cjk", "microsoft jhenghei ui"),
        ("cjk", "yu gothic ui"),
        ("cjk", "meiryo ui"),
        ("cjk", "malgun gothic"),
        ("tai le", "microsoft tai le"),
        ("new tai lue", "microsoft new tai lue"),
        ("tibetan", "microsoft himalaya"),
        ("mongolian", "mongolian baiti"),
        ("thaana", "mv boli"),
        ("syriac", "estrangelo edessa"),
        ("ethiopic", "ebrima"),
        ("nko", "ebrima"),
        ("tifinagh", "ebrima"),
        ("vai", "ebrima"),
        ("adlam", "ebrima"),
        ("cherokee", "gadugi"),
        ("canadian aboriginal", "gadugi"),
        ("osage", "gadugi"),
        ("javanese", "javanese text"),
        ("myanmar", "myanmar text"),
        ("yi", "microsoft yi baiti"),
    ];

    /// A face that covers a script, and how well it suits the interface.
    pub(super) struct Candidate {
        /// Drawn for another Han region than the locale's. A Japanese face
        /// draws 中 and passes the probe, but every simplified character it
        /// lacks would come from whatever fallback follows, at another size
        /// and baseline, so it serves only when nothing else covers Han.
        pub(super) foreign: bool,
        pub(super) score: u32,
        pub(super) path: PathBuf,
        pub(super) index: u32,
    }

    /// Finds the best face for each script and reads the files they live in.
    pub(crate) fn scan() -> Vec<Found> {
        let han = han_region(&locale());
        let started = std::time::Instant::now();
        let mut best: BTreeMap<&'static str, Candidate> = BTreeMap::new();
        let mut cuts: Vec<Cut> = Vec::new();
        for dir in super::font_directories() {
            probe_dir(&dir, 0, han, &mut best, &mut cuts);
        }
        log::debug!(
            "probed the system fonts in {:.1} ms, {} of {} scripts covered",
            started.elapsed().as_secs_f32() * 1e3,
            best.len(),
            SCRIPTS.len()
        );
        let mut found: Vec<Found> = Vec::new();
        let mut taken: Vec<(PathBuf, u32)> = Vec::new();
        // The scripts each registered face was chosen for, by position in
        // SCRIPTS: a face winning several is registered once.
        let mut serves: Vec<Vec<usize>> = Vec::new();
        for (position, (script, probe, _)) in SCRIPTS.iter().enumerate() {
            if *script == "hans" && super::already_draws(&found, *probe) {
                continue;
            }
            let Some(candidate) = best.get(script) else {
                log::debug!("no fallback face covers {script}");
                continue;
            };
            if let Some(face) = taken
                .iter()
                .position(|(path, index)| *path == candidate.path && *index == candidate.index)
            {
                serves[face].push(position);
                continue;
            }
            let Some(bytes) = map_for_life(&candidate.path) else {
                log::warn!("cannot map {}", candidate.path.display());
                continue;
            };
            taken.push((candidate.path.clone(), candidate.index));
            serves.push(vec![position]);
            found.push(Found {
                script,
                bytes,
                index: candidate.index,
                path: candidate.path.clone(),
                heavier: Vec::new(),
            });
        }
        for (face, serves) in found.iter_mut().zip(&serves) {
            let probes: Vec<char> = serves.iter().map(|script| SCRIPTS[*script].1).collect();
            face.heavier = heavier(&face.path, face.index, face.bytes, &probes, &cuts);
        }
        in_coverage_order(found, &serves)
    }

    /// `found` reordered by [`coverage_order`], given the scripts (by
    /// position in [`SCRIPTS`]) each face was chosen for.
    pub(super) fn in_coverage_order(found: Vec<Found>, serves: &[Vec<usize>]) -> Vec<Found> {
        // Each face is asked once per script, not once per comparison.
        let coverage: Vec<Vec<bool>> = found
            .iter()
            .map(|face| {
                let font = skrifa::FontRef::from_index(face.bytes, face.index).ok();
                SCRIPTS
                    .iter()
                    .map(|(_, probe, _)| font.as_ref().is_some_and(|font| draws(font, *probe)))
                    .collect()
            })
            .collect();
        let order = coverage_order(serves, |face, script| coverage[face][script]);
        let mut found: Vec<Option<Found>> = found.into_iter().map(Some).collect();
        order
            .into_iter()
            .filter_map(|face| found[face].take())
            .collect()
    }

    /// The order to register faces in, so each script is drawn by the face
    /// chosen for it.
    ///
    /// epaint draws a grapheme cluster with the first face in the family
    /// that maps its first character, so a face chosen for one script
    /// shadows the face chosen for any other script it also maps. On
    /// Windows, Arial Unicode MS, chosen for Hangul, mapped Bengali and drew
    /// it ahead of Noto Sans Bengali, and the conjuncts of a Bengali message
    /// fell apart (ZapFast #1264). A face therefore moves behind every face
    /// chosen for a script it maps but was not chosen for.
    ///
    /// `serves[face]` lists the scripts `face` was chosen for, and
    /// `draws(face, script)` says whether it draws that script's probe.
    /// Otherwise the registration order is kept, and where faces each draw
    /// another's script in a cycle, the one registered first goes first.
    pub(super) fn coverage_order(
        serves: &[Vec<usize>],
        draws: impl Fn(usize, usize) -> bool,
    ) -> Vec<usize> {
        // Whether `face` must follow `other`, which was chosen for a script
        // `face` also draws. Each script has one face chosen for it.
        let follows = |face: usize, other: usize| {
            face != other && serves[other].iter().any(|script| draws(face, *script))
        };
        let mut remaining: Vec<usize> = (0..serves.len()).collect();
        let mut order = Vec::with_capacity(remaining.len());
        while !remaining.is_empty() {
            let next = remaining
                .iter()
                .position(|&face| !remaining.iter().any(|&other| follows(face, other)))
                .unwrap_or(0);
            order.push(remaining.remove(next));
        }
        order
    }

    /// Probes every font file below `dir`, keeping the best face per script.
    fn probe_dir(
        dir: &Path,
        depth: usize,
        han: &str,
        best: &mut BTreeMap<&'static str, Candidate>,
        cuts: &mut Vec<Cut>,
    ) {
        if depth >= FONT_SCAN_DEPTH {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            // The kind comes with the listing; only a symlink (Debian nests
            // its tree behind them, as does Flatpak's /run/host/fonts) costs
            // a look at the target.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() || (kind.is_symlink() && path.is_dir()) {
                probe_dir(&path, depth + 1, han, best, cuts);
            } else if is_font_file(&path) {
                probe_file(&path, han, best, cuts);
            }
        }
    }

    /// Offers every face in one font file to every script, and keeps each
    /// that draws one in `cuts`, for the weights of the faces chosen.
    pub(super) fn probe_file(
        path: &Path,
        han: &str,
        best: &mut BTreeMap<&'static str, Candidate>,
        cuts: &mut Vec<Cut>,
    ) {
        let Some(data) = map(path) else {
            return;
        };
        for (index, font) in faces(&data) {
            let attributes = font.attributes();
            if attributes.style != skrifa::attribute::Style::Normal {
                continue;
            }
            let family = font
                .localized_strings(skrifa::string::StringId::FAMILY_NAME)
                .english_or_first()
                .map(|name| name.to_string())
                .unwrap_or_default()
                .to_lowercase();
            // What `draws` asks, with the tables read once per face rather
            // than once per script.
            let (charmap, outlines) = (font.charmap(), font.outline_glyphs());
            let mut covers = false;
            for (script, probe, hint) in SCRIPTS {
                if !charmap
                    .map(*probe)
                    .is_some_and(|glyph| outlines.get(glyph).is_some())
                {
                    continue;
                }
                covers = true;
                let score = face_score(&family, attributes.weight.value(), han, hint);
                let foreign = *script == "han" && {
                    let code_pages = font.os2().ok().and_then(|os2| os2.ul_code_page_range_1());
                    !covers_han_region(code_pages, han)
                };
                // Ties break on the path, so two machines with the same fonts
                // choose the same face whatever order their directories list.
                if best.get(script).is_none_or(|held| {
                    (foreign, score, path) < (held.foreign, held.score, held.path.as_path())
                }) {
                    best.insert(
                        script,
                        Candidate {
                            foreign,
                            score,
                            path: path.to_path_buf(),
                            index,
                        },
                    );
                }
            }
            if covers {
                cuts.extend(Cut::read(path, index, &font));
            }
        }
    }

    /// Ranks a face as interface text for the script named by `hint`,
    /// lowest first.
    ///
    /// Serif, monospace and display cuts lose to a plain sans, and anything
    /// far from regular weight loses to something near it, so the fallback
    /// sits beside Inter rather than shouting over it.
    pub(super) fn face_score(family: &str, weight: f32, han: &str, hint: &str) -> u32 {
        let mut score = ((weight - 400.0).abs() / 25.0) as u32;
        let windows_own = WINDOWS_SCRIPT_FACES.contains(&(hint, family));
        if windows_own {
            score += 1;
        }
        // A face that names the script was drawn for it: Liberation Sans
        // carries enough Hebrew to pass the probe, but Noto Sans Hebrew is
        // the one a reader wants.
        if !family.contains(hint) && !windows_own {
            score += 25;
        }
        // A family that calls itself sans is meant for interface sizes; the
        // rest of a Noto set are specialised cuts (Nastaliq, Rashi, Kufi).
        // The system's own interface faces end in "UI" instead (Segoe UI,
        // Nirmala UI, Leelawadee UI): they are what Windows itself draws
        // these scripts with. Symbol faces rarely say "sans".
        // Malgun Gothic, Windows' Korean interface face, says neither.
        let interface = family.contains("sans")
            || family.ends_with(" ui")
            || WINDOWS_INTERFACE.contains(&family)
            || windows_own;
        if !interface && hint != "emoji" && hint != "symbol" {
            score += 50;
        }
        for (fragment, penalty) in [
            ("serif", 200),
            ("mono", 120),
            ("kufi", 80),
            ("naskh", 80),
            ("looped", 80),
            ("display", 80),
            // Windows' Arabic print and calligraphy faces, whose letters sit
            // far smaller than their neighbours at interface sizes.
            ("typesetting", 80),
            ("traditional", 80),
            ("simplified", 80),
            ("fixed", 80),
            ("uighur", 80),
            ("condensed", 60),
            ("caption", 40),
            // Novelty and handwriting faces: Comic Sans MS calls itself sans
            // and maps Armenian, but is no interface face.
            ("comic", 80),
            ("script", 80),
            ("print", 80),
            ("handwriting", 80),
            // Faces mapping many scripts thinly (Arial Unicode MS, Lucida
            // Sans Unicode), often without the shaping complex scripts need,
            // serve only where nothing better covers the script.
            ("unicode", 60),
        ] {
            if family.contains(fragment) {
                score += penalty;
            }
        }
        // Han characters are unified in Unicode, so 直 has a Japanese shape
        // and a Chinese one and the font decides which a reader sees. A
        // pan-CJK family names its regional cut last ("Noto Sans CJK SC").
        if let Some(region) = family
            .rsplit(' ')
            .next()
            .filter(|region| han_code_page(region).is_some())
            && region != han
        {
            score += 40;
        }
        score
    }

    /// The OS/2 `ulCodePageRange1` bit a face sets to declare a region's
    /// legacy character set: Shift JIS, GB 2312, Wansung, or Big5.
    pub(super) fn han_code_page(region: &str) -> Option<u32> {
        match region {
            "jp" => Some(17),
            "sc" => Some(18),
            "kr" => Some(19),
            "tc" | "hk" => Some(20),
            _ => None,
        }
    }

    /// Whether a face's declared code pages include the region's character
    /// set. A face too old to declare any is taken at its word: none.
    pub(super) fn covers_han_region(code_pages: Option<u32>, han: &str) -> bool {
        han_code_page(han)
            .zip(code_pages)
            .is_some_and(|(bit, pages)| pages & (1 << bit) != 0)
    }

    /// The user's locale as [`han_region`] matches it, or an empty string.
    /// A variable that is set but empty does not count, as POSIX has it.
    fn locale() -> String {
        let named = ["LC_ALL", "LC_CTYPE", "LANG"]
            .iter()
            .find_map(|key| std::env::var(key).ok().filter(|value| !value.is_empty()));
        // A Windows desktop sets none of those; the variables still win when
        // someone sets one.
        #[cfg(windows)]
        let named = named.or_else(super::windows::language);
        normalise(named.unwrap_or_default())
    }

    /// Lowercase, with `_` between language and region: Windows and BCP 47
    /// hyphenate.
    pub(super) fn normalise(name: String) -> String {
        name.to_lowercase().replace('-', "_")
    }

    /// The pan-CJK cut a locale reads, defaulting to Simplified Chinese,
    /// the most widely read.
    pub(super) fn han_region(locale: &str) -> &'static str {
        HAN_REGIONS
            .iter()
            .find(|(prefix, _)| locale.starts_with(prefix))
            .map_or("sc", |(_, region)| *region)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_font_that_draws_a_yi_name_is_chosen() {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/yi/YiTest.ttf");
            let mut best = BTreeMap::new();
            probe_file(&path, "sc", &mut best, &mut Vec::new());
            let chosen = best.get("yi").expect("the Yi face covers Yi");
            let bytes = std::fs::read(&chosen.path).unwrap();
            let font = skrifa::FontRef::from_index(&bytes, chosen.index).unwrap();
            for character in "ꉈꀧ꒒꒒ꁄꍈꍈꀧ꒦ꉈꉣꅔꎡꅔꁕꁄ".chars() {
                assert!(draws(&font, character), "{character}");
            }
            assert!(!best.contains_key("han"));
        }

        #[test]
        fn inter_covers_none_of_the_fallback_scripts() {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts/InterVariable.ttf");
            let mut best = BTreeMap::new();
            probe_file(&path, "sc", &mut best, &mut Vec::new());
            let covered: Vec<_> = best.keys().collect();
            assert!(
                covered
                    .iter()
                    .all(|script| ["symbols", "suits", "enclosed", "math"].contains(script)),
                "Inter should not claim a script it lacks: {covered:?}"
            );
        }

        #[test]
        fn locales_choose_a_pan_cjk_cut() {
            assert_eq!(han_region("zh_cn.utf-8"), "sc");
            assert_eq!(han_region("zh_tw.utf-8"), "tc");
            assert_eq!(han_region("zh_hk.utf-8"), "hk");
            assert_eq!(han_region("ja_jp.utf-8"), "jp");
            assert_eq!(han_region("ko_kr.utf-8"), "kr");
            assert_eq!(han_region("en_us.utf-8"), "sc", "the default");
            assert_eq!(han_region(""), "sc", "no locale set");
        }

        #[test]
        fn hyphenated_language_names_choose_a_cut_too() {
            let cut = |name: &str| han_region(&normalise(name.to_owned()));
            assert_eq!(cut("ko-KR"), "kr");
            assert_eq!(cut("ja-JP"), "jp");
            assert_eq!(cut("zh-Hant-TW"), "tc");
            assert_eq!(cut("zh-HK"), "hk");
            assert_eq!(cut("en-US"), "sc");
        }

        #[test]
        fn a_face_declares_the_regions_it_covers() {
            // Hiragino Sans covers 中 but declares only Shift JIS.
            let japanese = Some(1 << 17);
            assert!(covers_han_region(japanese, "jp"));
            assert!(!covers_han_region(japanese, "sc"));
            assert!(!covers_han_region(None, "sc"), "no OS/2 table, no claim");
            for (_, region) in HAN_REGIONS {
                assert!(han_code_page(region).is_some(), "{region}");
            }
        }

        #[test]
        fn interface_faces_outrank_display_ones() {
            let sans = face_score("noto sans arabic", 400.0, "sc", "arabic");
            for other in [
                "noto naskh arabic",
                "noto kufi arabic",
                "noto nastaliq urdu",
                "noto serif arabic",
            ] {
                assert!(sans < face_score(other, 400.0, "sc", "arabic"), "{other}");
            }
            assert!(sans < face_score("noto sans arabic", 700.0, "sc", "arabic"));
        }

        #[test]
        fn a_face_drawn_for_the_script_wins() {
            assert!(
                face_score("noto sans hebrew", 400.0, "sc", "hebrew")
                    < face_score("liberation sans", 400.0, "sc", "hebrew")
            );
        }

        #[test]
        fn the_locale_picks_between_regional_cuts() {
            let simplified = face_score("noto sans cjk sc", 400.0, "sc", "cjk");
            assert!(simplified < face_score("noto sans cjk jp", 400.0, "sc", "cjk"));
            assert_eq!(
                face_score("noto sans cjk tc", 400.0, "tc", "cjk"),
                simplified
            );
        }

        #[test]
        fn symbol_faces_need_not_call_themselves_sans() {
            assert!(
                face_score("noto sans symbols", 400.0, "sc", "symbol")
                    < face_score("noto sans arabic", 400.0, "sc", "symbol")
            );
            assert_eq!(
                face_score("dejavu", 400.0, "sc", "symbol"),
                25,
                "only the missing hint counts against it, not a missing \"sans\""
            );
        }

        /// The script positions the coverage tests name.
        fn position(name: &str) -> usize {
            SCRIPTS
                .iter()
                .position(|(script, _, _)| *script == name)
                .unwrap()
        }

        /// ZapFast #1264: Arial Unicode MS, chosen for Hangul, and Nirmala
        /// UI, chosen for Devanagari, both map Bengali. Registered in script
        /// order they drew Bengali ahead of Noto Sans Bengali.
        #[test]
        fn each_script_is_drawn_by_the_face_chosen_for_it() {
            let (hangul, devanagari, bengali) = (
                position("hangul"),
                position("devanagari"),
                position("bengali"),
            );
            // Arial Unicode MS, Nirmala UI, Noto Sans Bengali.
            let serves = [vec![hangul], vec![devanagari], vec![bengali]];
            let draws = |face: usize, script: usize| match face {
                0 => true,
                1 => script == devanagari || script == bengali,
                _ => script == bengali,
            };
            assert_eq!(coverage_order(&serves, draws), [2, 1, 0]);
        }

        #[test]
        fn faces_that_do_not_overlap_keep_their_order() {
            let serves = [
                vec![position("han")],
                vec![position("arabic")],
                vec![position("thai")],
            ];
            let draws = |face: usize, script: usize| serves[face].contains(&script);
            assert_eq!(coverage_order(&serves, draws), [0, 1, 2]);
            assert!(coverage_order(&[], |_, _| true).is_empty());
        }

        /// Every script a face was chosen for counts, not only the one it
        /// is registered under: Segoe UI, registered for Arabic, was also
        /// chosen for Hebrew, so a face drawing Hebrew follows it.
        #[test]
        fn a_face_chosen_for_several_scripts_is_honoured_for_each() {
            let (arabic, hebrew, armenian) =
                (position("arabic"), position("hebrew"), position("armenian"));
            let serves = [vec![armenian], vec![arabic, hebrew]];
            let draws = |face: usize, script: usize| face == 0 || serves[face].contains(&script);
            assert_eq!(coverage_order(&serves, draws), [1, 0]);
        }

        #[test]
        fn faces_drawing_each_others_scripts_keep_the_registration_order() {
            let serves = [vec![position("arabic")], vec![position("hebrew")]];
            assert_eq!(coverage_order(&serves, |_, _| true), [0, 1]);
            // A face moves ahead only of a face that shadows it.
            let serves = [
                vec![position("arabic")],
                vec![position("hebrew")],
                vec![position("armenian")],
            ];
            let draws = |face: usize, script: usize| face == 0 || serves[face].contains(&script);
            assert_eq!(coverage_order(&serves, draws), [1, 2, 0]);
        }

        /// ZapFast #1159: `Jᥱ́᥉᥉ιᥴᥲ` writes Tai Le letters and a Limbu
        /// digit, which no face was probed for, so they drew as boxes.
        #[test]
        fn a_tai_le_name_finds_a_face_for_every_letter() {
            let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tai-le");
            let mut best = BTreeMap::new();
            probe_file(
                &fixtures.join("TaiLeTest.ttf"),
                "sc",
                &mut best,
                &mut Vec::new(),
            );
            probe_file(
                &fixtures.join("LimbuTest.ttf"),
                "sc",
                &mut best,
                &mut Vec::new(),
            );
            let chosen: Vec<Vec<u8>> = ["tai-le", "limbu"]
                .iter()
                .map(|script| {
                    let candidate = best.get(script).unwrap_or_else(|| panic!("{script}"));
                    std::fs::read(&candidate.path).unwrap()
                })
                .collect();
            for character in "ᥱ᥉᥉ᥴᥲ".chars() {
                assert!(
                    chosen
                        .iter()
                        .any(|bytes| draws(&skrifa::FontRef::new(bytes).unwrap(), character)),
                    "U+{:04X}",
                    u32::from(character)
                );
            }
            assert_eq!(
                best.keys().copied().collect::<Vec<_>>(),
                ["limbu", "tai-le"],
                "neither face claims another script"
            );
        }

        #[test]
        fn tai_le_is_drawn_by_a_tai_le_face() {
            let score = |family: &str| face_score(family, 400.0, "sc", "tai le");
            // Linux's Noto face first, then Windows' own.
            assert!(score("noto sans tai le") < score("microsoft tai le"));
            for other in [
                "segoe ui",
                "segoe ui historic",
                "arial unicode ms",
                "code2000",
                "microsoft new tai lue",
                "noto sans new tai lue",
            ] {
                assert!(score("microsoft tai le") < score(other), "{other}");
            }
            // New Tai Lue is another script, whose faces name it too.
            let lue = |family: &str| face_score(family, 400.0, "sc", "new tai lue");
            assert!(lue("microsoft new tai lue") < lue("microsoft tai le"));
            assert!(lue("noto sans new tai lue") < lue("noto sans tai le"));
        }

        /// Each script's own Windows face beats a face that only maps it,
        /// and loses only to a sans face named for the script.
        #[test]
        fn windows_own_script_faces_win_over_incidental_ones() {
            for (hint, face) in WINDOWS_SCRIPT_FACES {
                assert!(
                    SCRIPTS.iter().any(|(_, _, script)| script == hint),
                    "{hint} is no script's hint"
                );
                let score = |family: &str| face_score(family, 400.0, "sc", hint);
                assert!(
                    score(&format!("noto sans {hint}")) < score(face),
                    "noto sans {hint} over {face}"
                );
                for other in [
                    "segoe ui",
                    "segoe ui historic",
                    "segoe ui symbol",
                    "arial unicode ms",
                    "code2000",
                    "nyala",
                    "noto serif tibetan",
                ] {
                    assert!(score(face) < score(other), "{face} over {other} for {hint}");
                }
            }
            // Gadugi, Windows' Cherokee face since Windows 8, beats the
            // older Plantagenet Cherokee.
            assert!(
                face_score("gadugi", 400.0, "sc", "cherokee")
                    < face_score("plantagenet cherokee", 400.0, "sc", "cherokee")
            );
            // Only for its own scripts: Ebrima is no Tai Le face.
            assert_eq!(
                face_score("ebrima", 400.0, "sc", "tai le"),
                face_score("ebrima", 400.0, "sc", "thai")
            );
        }

        /// Ebrima, chosen on Windows for N'Ko and Vai, also maps Tifinagh;
        /// where a Tifinagh face was chosen too, Ebrima goes behind it.
        /// Gadugi, chosen for Cherokee and the syllabics, keeps its place
        /// ahead of faces for scripts it does not map.
        #[test]
        fn a_windows_face_chosen_for_several_scripts_follows_their_own_faces() {
            let (nko, vai, tifinagh) = (position("nko"), position("vai"), position("tifinagh"));
            let (cherokee, syllabics, tai_le) = (
                position("cherokee"),
                position("canadian-syllabics"),
                position("tai-le"),
            );
            // Gadugi, Ebrima, Noto Sans Tifinagh, Microsoft Tai Le.
            let serves = [
                vec![cherokee, syllabics],
                vec![nko, vai],
                vec![tifinagh],
                vec![tai_le],
            ];
            let draws = |face: usize, script: usize| {
                serves[face].contains(&script) || (face == 1 && script == tifinagh)
            };
            assert_eq!(coverage_order(&serves, draws), [0, 2, 1, 3]);
        }
    }

    /// On Windows, whose Arabic faces are print and calligraphy cuts with
    /// small letters, the interface face wins (ZapFast #72), and Hebrew,
    /// Indic and Thai land on Windows' own interface faces too.
    #[test]
    fn windows_interface_faces_win_over_its_print_faces() {
        let score = |family: &str, hint: &str| face_score(family, 400.0, "sc", hint);
        for print in [
            "arabic typesetting",
            "traditional arabic",
            "simplified arabic",
            "simplified arabic fixed",
            "microsoft uighur",
        ] {
            assert!(
                score("segoe ui", "arabic") < score(print, "arabic"),
                "{print}"
            );
        }
        for (interface, others, hint) in [
            ("segoe ui", &["arial", "david", "miriam"][..], "hebrew"),
            ("nirmala ui", &["mangal", "aparajita"][..], "devanagari"),
            ("leelawadee ui", &["tahoma", "angsana new"][..], "thai"),
        ] {
            for other in others {
                assert!(
                    score(interface, hint) < score(other, hint),
                    "{interface} over {other}"
                );
            }
        }
        // A face drawn for the script and calling itself sans still wins.
        assert!(score("noto sans arabic", "arabic") < score("segoe ui", "arabic"));
    }

    /// ZapFast #1264 drew Armenian with Comic Sans MS, Hebrew with Lucida
    /// Sans Unicode and Hangul with Arial Unicode MS: each tied with
    /// Windows' own face and won on its file name.
    #[test]
    fn windows_own_faces_win_over_novelty_and_pan_unicode_ones() {
        let score = |family: &str, hint: &str| face_score(family, 400.0, "sc", hint);
        for (interface, others, hint) in [
            (
                "segoe ui",
                &["comic sans ms", "segoe print", "segoe script", "arial"][..],
                "armenian",
            ),
            ("segoe ui", &["lucida sans unicode"][..], "hebrew"),
            ("segoe ui", &["comic sans ms", "sylfaen"][..], "georgian"),
            (
                "malgun gothic",
                &["arial unicode ms", "gulim", "batang"][..],
                "cjk",
            ),
            ("nirmala ui", &["arial unicode ms"][..], "bengali"),
            ("leelawadee ui", &["arial unicode ms"][..], "thai"),
        ] {
            for other in others {
                assert!(
                    score(interface, hint) < score(other, hint),
                    "{interface} over {other} for {hint}"
                );
            }
        }
        // TI-Nspire Sans, installed with a calculator's software, maps Han
        // characters it draws as blanks (Spotifast #1675).
        for interface in [
            "microsoft yahei ui",
            "microsoft jhenghei ui",
            "yu gothic ui",
            "meiryo ui",
            "malgun gothic",
        ] {
            assert!(
                score(interface, "cjk") < score("ti-nspire sans", "cjk"),
                "{interface} over TI-Nspire Sans"
            );
        }
        // A novelty face loses even to a plain face that is not sans.
        assert!(score("arial", "armenian") < score("comic sans ms", "armenian"));
        // A face drawn for the script still beats Windows' own.
        assert!(score("noto sans bengali", "bengali") < score("nirmala ui", "bengali"));
        assert!(score("noto sans cjk sc", "cjk") < score("malgun gothic", "cjk"));
    }
}

/// Where the platform keeps installed fonts, in the order they are probed.
///
/// On Linux: the directories fontconfig's configuration names, the XDG data
/// directories' `fonts`, Flatpak's `/run/host/fonts`, `~/.fonts` and
/// `$XDG_DATA_HOME/fonts`. For an app that looks for a particular family
/// itself (Spotifast's playlist face).
pub fn font_directories() -> Vec<PathBuf> {
    let user = directories::UserDirs::new();
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut add = |dir: PathBuf| {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    };
    if cfg!(target_os = "macos") {
        add(PathBuf::from("/System/Library/Fonts"));
        add(PathBuf::from("/Library/Fonts"));
    } else if cfg!(target_os = "windows") {
        add(std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
            .join("Fonts"));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            add(PathBuf::from(local).join(r"Microsoft\Windows\Fonts"));
        }
    } else {
        let home = user.as_ref().map(|user| user.home_dir().to_path_buf());
        for dir in fontconfig_dirs(&fontconfig_root(), home.as_deref()) {
            add(dir);
        }
        // Every data directory fontconfig looks in, in its order (Guix keeps
        // its fonts outside the usual two).
        let data_dirs = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".to_owned());
        for dir in data_dirs.split(':').filter(|dir| !dir.is_empty()) {
            add(PathBuf::from(dir).join("fonts"));
        }
        // What a Flatpak sees of the host's fonts.
        add(PathBuf::from("/run/host/fonts"));
        // The pre-XDG per-user directory, which fontconfig still honours.
        if let Some(home) = home {
            add(home.join(".fonts"));
        }
    }
    // ~/Library/Fonts on macOS, $XDG_DATA_HOME/fonts on Linux.
    if let Some(font_dir) = user.as_ref().and_then(|user| user.font_dir()) {
        add(font_dir.to_path_buf());
    }
    dirs
}

/// fontconfig's main configuration file: `FONTCONFIG_FILE` when absolute,
/// else `fonts.conf` in `FONTCONFIG_PATH` or `/etc/fonts`.
fn fontconfig_root() -> PathBuf {
    std::env::var_os("FONTCONFIG_FILE")
        .map(PathBuf::from)
        .filter(|file| file.is_absolute())
        .unwrap_or_else(|| {
            std::env::var_os("FONTCONFIG_PATH")
                .map_or_else(|| PathBuf::from("/etc/fonts"), PathBuf::from)
                .join("fonts.conf")
        })
}

/// How deeply configuration files may include one another.
const FONTCONFIG_INCLUDE_DEPTH: usize = 8;

/// The font directories fontconfig's own configuration names. NixOS keeps
/// each font package in its own store path and lists those paths only
/// there, so the data directories alone find none of them.
fn fontconfig_dirs(root: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut read = Vec::new();
    read_fontconfig(root, home, 0, &mut read, &mut dirs);
    dirs
}

/// Collects the `<dir>` entries of one configuration file and of the files
/// and directories it includes. Paths relative to a file are relative to its
/// directory; `prefix="xdg"` entries are left out, because the data
/// directories are asked for separately.
fn read_fontconfig(
    path: &Path,
    home: Option<&Path>,
    depth: usize,
    read: &mut Vec<PathBuf>,
    dirs: &mut Vec<PathBuf>,
) {
    if depth > FONTCONFIG_INCLUDE_DEPTH || read.iter().any(|seen| seen == path) {
        return;
    }
    read.push(path.to_path_buf());
    if path.is_dir() {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|file| {
                file.extension()
                    .is_some_and(|extension| extension == "conf")
            })
            .collect();
        files.sort();
        for file in files {
            read_fontconfig(&file, home, depth + 1, read, dirs);
        }
        return;
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let base = path.parent().unwrap_or(Path::new("/"));
    for (tag, attributes, value) in fontconfig_elements(&text) {
        if attributes.contains("prefix=\"xdg\"") {
            continue;
        }
        let Some(resolved) = fontconfig_path(&value, base, home) else {
            continue;
        };
        if tag == "dir" {
            if !dirs.contains(&resolved) {
                dirs.push(resolved);
            }
        } else {
            read_fontconfig(&resolved, home, depth + 1, read, dirs);
        }
    }
}

/// The `<dir>` and `<include>` elements of a configuration file, with their
/// attributes and text, outside comments.
fn fontconfig_elements(text: &str) -> Vec<(&'static str, String, String)> {
    let mut elements = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        rest = &rest[open..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let tag = ["dir", "include"].into_iter().find(|tag| {
            rest[1..].starts_with(tag)
                && rest[1 + tag.len()..].starts_with(|c: char| c == '>' || c.is_whitespace())
        });
        let Some(tag) = tag else {
            rest = &rest[1..];
            continue;
        };
        let Some(head_end) = rest.find('>') else {
            break;
        };
        let attributes = rest[1 + tag.len()..head_end].trim().to_owned();
        let body = &rest[head_end + 1..];
        let close = format!("</{tag}>");
        let Some(body_end) = body.find(&close) else {
            break;
        };
        let value = body[..body_end]
            .trim()
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&amp;", "&");
        elements.push((tag, attributes, value));
        rest = &body[body_end + close.len()..];
    }
    elements
}

/// Resolves a path from a configuration file: `~` is the home directory and
/// a relative path is relative to the file's own directory. The files are
/// POSIX, so a leading `/` is absolute on every platform the parser is tested
/// on (Windows would otherwise put it on the base's drive).
fn fontconfig_path(value: &str, base: &Path, home: Option<&Path>) -> Option<PathBuf> {
    if value.is_empty() {
        return None;
    }
    if let Some(rest) = value.strip_prefix('~') {
        return Some(home?.join(rest.trim_start_matches('/')));
    }
    let path = PathBuf::from(value);
    Some(if path.is_absolute() || value.starts_with('/') {
        path
    } else {
        base.join(path)
    })
}

/// The language a Windows desktop is read in.
#[cfg(windows)]
mod windows {
    /// `LOCALE_NAME_MAX_LENGTH`, which windows-sys does not carry.
    const NAME_LENGTH: usize = 85;

    /// The display language first, since that is what `LANG` names
    /// elsewhere, then the user locale, which carries the region.
    #[allow(
        unsafe_code,
        reason = "Windows reports its languages through Win32 calls"
    )]
    pub(super) fn language() -> Option<String> {
        use windows_sys::Win32::Globalization::{
            GetUserDefaultLocaleName, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME,
        };

        let mut names = [0u16; NAME_LENGTH * 8];
        let mut count = 0u32;
        let mut length = names.len() as u32;
        // SAFETY: the call writes at most `length` units into `names`, which
        // is the buffer's own length.
        let preferred = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                names.as_mut_ptr(),
                &mut length,
            )
        };
        if preferred != 0
            && count > 0
            && let Some(first) = first_name(&names)
        {
            return Some(first);
        }
        let mut name = [0u16; NAME_LENGTH];
        // SAFETY: the call writes at most `name.len()` units into `name`.
        let read = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        (read > 0).then(|| first_name(&name)).flatten()
    }

    /// The font the display settings name for message boxes, which Windows
    /// draws its own interface text with: Segoe UI unless a user changed it.
    #[allow(
        unsafe_code,
        reason = "Windows reports its interface fonts through a Win32 call"
    )]
    pub(super) fn message_font() -> Option<String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS, SystemParametersInfoW,
        };

        // SAFETY: an all-zero NONCLIENTMETRICSW is a valid value of the
        // plain C struct, and the call writes at most `cbSize` bytes into it.
        let mut metrics: NONCLIENTMETRICSW = unsafe { std::mem::zeroed() };
        metrics.cbSize = std::mem::size_of::<NONCLIENTMETRICSW>() as u32;
        // SAFETY: as above; the pointer is to a live local of that size.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETNONCLIENTMETRICS,
                metrics.cbSize,
                (&raw mut metrics).cast(),
                0,
            )
        };
        if read == 0 {
            return None;
        }
        first_name(&metrics.lfMessageFont.lfFaceName)
    }

    /// The first string of a null-terminated list of them.
    fn first_name(names: &[u16]) -> Option<String> {
        let end = names.iter().position(|unit| *unit == 0)?;
        (end > 0).then(|| String::from_utf16_lossy(&names[..end]))
    }
}

/// Fixtures shared with the crate's other tests.
#[cfg(test)]
pub(crate) mod tests_support {
    use super::{Fallback, Found, adjusted};

    /// The Yi test face with a 0.5 em line gap (as Hiragino Sans declares)
    /// as a fallback, adjusted as a system one would be.
    pub(crate) fn tall_yi_fallback() -> &'static [Fallback] {
        Box::leak(Box::new([adjusted(Found {
            script: "yi",
            bytes: include_bytes!("../tests/fixtures/yi/YiTallLineGap.ttf"),
            index: 0,
            path: std::path::PathBuf::from("test.ttf"),
            heavier: Vec::new(),
        })]))
    }

    /// ZapFast #1264 in miniature: a face that maps Bengali without its
    /// shaping, chosen for Hangul, and a Bengali face. `ordered` puts them in
    /// the order the scan registers them; otherwise they stay in script
    /// order, as the scan registered them before.
    pub(crate) fn bengali_fallbacks(ordered: bool) -> &'static [Fallback] {
        let script = |name: &str| {
            super::SCRIPTS
                .iter()
                .position(|(script, _, _)| *script == name)
                .unwrap()
        };
        let found = vec![
            Found {
                script: "hangul",
                bytes: include_bytes!("../tests/fixtures/bengali/BengaliUnshapedTest.ttf"),
                index: 0,
                path: std::path::PathBuf::from("unshaped.ttf"),
                heavier: Vec::new(),
            },
            Found {
                script: "bengali",
                bytes: include_bytes!("../tests/fixtures/bengali/BengaliTest.ttf"),
                index: 0,
                path: std::path::PathBuf::from("bengali.ttf"),
                heavier: Vec::new(),
            },
        ];
        let found = if ordered {
            super::scan::in_coverage_order(
                found,
                &[vec![script("hangul")], vec![script("bengali")]],
            )
        } else {
            found
        };
        Box::leak(
            found
                .into_iter()
                .map(adjusted)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        )
    }

    /// The Bengali face alone, as the face every Bengali glyph should come
    /// from.
    pub(crate) fn bengali_fallback() -> &'static [Fallback] {
        Box::leak(Box::new([adjusted(Found {
            script: "bengali",
            bytes: include_bytes!("../tests/fixtures/bengali/BengaliTest.ttf"),
            index: 0,
            path: std::path::PathBuf::from("bengali.ttf"),
            heavier: Vec::new(),
        })]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registered_face_covers_only_characters_it_can_draw() {
        let found = Found {
            script: "yi",
            bytes: include_bytes!("../tests/fixtures/yi/YiTest.ttf"),
            index: 0,
            path: "fixture.ttf".into(),
            heavier: Vec::new(),
        };
        assert!(already_draws(&[found], '\u{a248}'));
        assert!(!already_draws(&[], '们'));
        let invalid = Found {
            script: "han",
            bytes: b"invalid",
            index: 0,
            path: "bad.ttf".into(),
            heavier: Vec::new(),
        };
        assert!(!already_draws(&[invalid], '们'));
    }

    /// A Japanese face passes the Han probe but lacks simplified characters,
    /// so a second probe that only a Chinese face draws follows it.
    #[test]
    fn simplified_han_has_a_probe_of_its_own_behind_han() {
        let position = |name: &str| SCRIPTS.iter().position(|(script, _, _)| *script == name);
        let han = position("han").unwrap();
        let hans = position("hans").unwrap();
        assert_eq!(hans, han + 1);
        assert_eq!(SCRIPTS[hans].1, '们');
        assert_ne!(SCRIPTS[han].1, SCRIPTS[hans].1);
    }

    #[test]
    fn only_font_files_are_probed() {
        assert!(is_font_file(Path::new("/x/NotoSans.ttf")));
        assert!(is_font_file(Path::new("/x/NotoSansCJK.TTC")));
        assert!(is_font_file(Path::new("/x/PingFang.otf")));
        assert!(!is_font_file(Path::new("/x/fonts.dir")));
        assert!(!is_font_file(Path::new("/x/README")));
    }

    #[test]
    fn a_face_mapped_for_life_reads_as_its_file() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/yi/YiTest.ttf");
        let bytes = map_for_life(&path).unwrap();
        assert_eq!(bytes, include_bytes!("../tests/fixtures/yi/YiTest.ttf"));
        assert!(map_for_life(Path::new("/no/such/font.ttf")).is_none());
    }

    #[test]
    fn arabic_is_enlarged_to_latin_size_within_limits() {
        assert!((scale_for(0.55, 0.50) - 1.1).abs() < 1e-6);
        assert!((scale_for(0.55, 0.54) - 1.0).abs() < 1e-6, "close enough");
        assert!((scale_for(0.55, 0.70) - 1.0).abs() < 1e-6, "never shrunk");
        assert!((scale_for(0.55, 0.30) - 1.25).abs() < 1e-6, "at most 25%");
    }

    #[cfg(feature = "inter")]
    #[test]
    fn inters_x_height_is_the_one_arabic_is_measured_against() {
        let font = skrifa::FontRef::new(crate::INTER).unwrap();
        let x = font.charmap().map('x').unwrap();
        let bounds = font
            .glyph_metrics(
                skrifa::instance::Size::unscaled(),
                skrifa::instance::LocationRef::default(),
            )
            .bounds(x)
            .unwrap();
        assert!((bounds.y_max / 2048.0 - INTER_X_HEIGHT).abs() < 1e-6);
    }

    #[test]
    fn a_face_without_heh_is_not_scaled_and_line_metrics_are_read() {
        let yi = include_bytes!("../tests/fixtures/yi/YiTest.ttf");
        let tall = include_bytes!("../tests/fixtures/yi/YiTallLineGap.ttf");
        assert!(
            (arabic_scale(yi, 0) - 1.0).abs() < f32::EPSILON,
            "no heh, no scaling"
        );
        assert!(has_line_metrics(yi, 0));
        assert!(has_line_metrics(tall, 0));
        assert!(!has_line_metrics(b"not a font", 0));
    }

    #[test]
    fn adjusting_names_the_first_script() {
        let fallback = adjusted(Found {
            script: "yi",
            bytes: include_bytes!("../tests/fixtures/yi/YiTest.ttf"),
            index: 0,
            path: std::path::PathBuf::from("test.ttf"),
            heavier: Vec::new(),
        });
        assert_eq!(fallback.name, "fallback-yi");
        assert!((fallback.scale - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn scripts_are_listed_once() {
        for (position, (script, _, _)) in SCRIPTS.iter().enumerate() {
            assert!(
                SCRIPTS[position + 1..]
                    .iter()
                    .all(|(other, _, _)| other != script),
                "{script}"
            );
        }
    }

    #[test]
    fn fontconfig_configuration_names_the_font_directories() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        std::fs::create_dir_all(root.join("conf.d")).unwrap();
        std::fs::write(
            root.join("fonts.conf"),
            r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <!-- <dir>/commented/out</dir> -->
  <dir>/nix/store/abc-noto-fonts-cjk-sans/share/fonts</dir>
  <dir prefix="xdg">fonts</dir>
  <dir>~/.local/fonts</dir>
  <include ignore_missing="yes">conf.d</include>
  <include ignore_missing="yes">missing.conf</include>
  <include>fonts.conf</include>
</fontconfig>"#,
        )
        .unwrap();
        std::fs::write(
            root.join("conf.d/10-extra.conf"),
            "<fontconfig><dir>relative/fonts</dir><dir>/a&amp;b</dir></fontconfig>",
        )
        .unwrap();
        std::fs::write(root.join("conf.d/README"), "<dir>/not/a/conf</dir>").unwrap();
        let home = Path::new("/home/reader");
        assert_eq!(
            fontconfig_dirs(&root.join("fonts.conf"), Some(home)),
            vec![
                PathBuf::from("/nix/store/abc-noto-fonts-cjk-sans/share/fonts"),
                home.join(".local/fonts"),
                root.join("conf.d/relative/fonts"),
                PathBuf::from("/a&b"),
            ]
        );
        assert_eq!(fontconfig_path("~/x", root, None), None, "no home");
        assert!(fontconfig_dirs(&root.join("absent.conf"), None).is_empty());
    }

    /// Lists the faces this machine offers:
    /// `cargo test -p fastframe-fonts -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads this machine's fonts"]
    fn which_scripts_have_faces_here() {
        for fallback in fallbacks() {
            println!(
                "{} ({} KB, scale {})",
                fallback.name,
                fallback.bytes.len() / 1024,
                fallback.scale
            );
            for heavier in &fallback.heavier {
                let font = skrifa::FontRef::from_index(heavier.bytes, heavier.index).unwrap();
                println!(
                    "  {:?}: a face of weight {}",
                    heavier.weight,
                    font.attributes().weight.value()
                );
            }
        }
    }
}
