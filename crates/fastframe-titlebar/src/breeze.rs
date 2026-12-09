//! What Breeze, KDE Plasma's window decoration, draws around a window, read
//! from the user's settings: the shadow's size, strength and colour
//! (`breezerc`), the outline and its colour (`breezerc` and the colour
//! scheme in `kdeglobals`), and the corner radius, which Breeze scales with
//! the window title font (`kdeglobals`, `kcmfonts`).
//!
//! Plain parsing, tested on every platform; `kwin_shadow` reads the files.

#![cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]

/// A colour, red, green and blue.
pub(crate) type Rgb = [u8; 3];

/// One of Breeze's two shadow layers: how far it is blurred, how dark it
/// is, and how far it sits below the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layer {
    pub(crate) sigma: f32,
    pub(crate) opacity: f32,
    pub(crate) drop: f32,
}

/// Everything Breeze draws outside the window.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) layers: [Layer; 2],
    pub(crate) color: Rgb,
    /// The 1-pixel outline just outside the window, while active and while
    /// inactive, or none when the user turned it off.
    pub(crate) outline: Option<[Rgb; 2]>,
    /// The corner radius in points.
    pub(crate) radius: f32,
}

impl Default for Frame {
    /// Breeze's defaults, with Plasma's default colours and font.
    fn default() -> Self {
        Self::from_settings("", "", "")
    }
}

/// A layer as Breeze lists it: its own drop, blur radius and opacity.
type BreezeLayer = (f32, f32, f32);

/// Breeze's shadow sizes (`ShadowSize`): an overall drop, then each layer,
/// from `breezedecoration.cpp`.
const SIZES: [(&str, f32, [BreezeLayer; 2]); 4] = [
    ("ShadowSmall", 4.0, [(0.0, 16.0, 1.0), (-2.0, 8.0, 0.4)]),
    ("ShadowMedium", 8.0, [(0.0, 32.0, 0.9), (-4.0, 16.0, 0.3)]),
    ("ShadowLarge", 12.0, [(0.0, 48.0, 0.8), (-6.0, 24.0, 0.2)]),
    (
        "ShadowVeryLarge",
        16.0,
        [(0.0, 64.0, 0.7), (-8.0, 32.0, 0.1)],
    ),
];

/// Breeze's layers are drawn by Qt's box shadow, whose blur radius is about
/// two standard deviations and which comes out lighter than a Gaussian of
/// the same opacity: measured against a Breeze window on Plasma 6.8.
const BLUR_PER_SIGMA: f32 = 2.0;
const OPACITY: f32 = 0.75;

impl Frame {
    /// The frame `breezerc`, `kdeglobals` and `kcmfonts` describe, each the
    /// text of the file (empty when missing), Breeze's defaults otherwise.
    pub(crate) fn from_settings(breezerc: &str, kdeglobals: &str, kcmfonts: &str) -> Self {
        let common = |key| entry(breezerc, "Common", key);
        let strength = common("ShadowStrength")
            .and_then(|value| value.parse::<f32>().ok())
            .map_or(1.0, |value| value.clamp(25.0, 255.0) / 255.0);
        let size = common("ShadowSize").unwrap_or("ShadowLarge");
        let layers = SIZES.iter().find(|(name, ..)| *name == size).map_or(
            [Layer::NONE; 2],
            |(_, drop, layers)| {
                layers.map(|(own_drop, blur, opacity)| Layer {
                    sigma: blur / BLUR_PER_SIGMA,
                    opacity: opacity * OPACITY * strength,
                    drop: drop + own_drop,
                })
            },
        );
        let color = common("ShadowColor").and_then(rgb).unwrap_or([0, 0, 0]);
        let outline = (common("OutlineEnabled") != Some("false")).then(|| outline(kdeglobals));
        Self {
            layers,
            color,
            outline,
            radius: radius(kdeglobals, kcmfonts),
        }
    }
}

impl Layer {
    const NONE: Self = Self {
        sigma: 1.0,
        opacity: 0.0,
        drop: 0.0,
    };
}

/// The outline's colours, active and inactive, as KWin's decoration
/// palette and Breeze mix them: the frame colour (the header's background,
/// or the legacy `[WM]` frame, or the window's background) moved towards
/// the text colour by the scheme's frame contrast.
fn outline(kdeglobals: &str) -> [Rgb; 2] {
    let color = |group, key| entry(kdeglobals, group, key).and_then(rgb);
    let has = |group: &str| {
        kdeglobals
            .lines()
            .any(|line| line.trim() == format!("[{group}]"))
    };
    let window = color("Colors:Window", "BackgroundNormal").unwrap_or([239, 240, 241]);
    let (active, inactive) = if has("Colors:Header") {
        let active = color("Colors:Header", "BackgroundNormal").unwrap_or([222, 224, 226]);
        let inactive = color("Colors:Header][Inactive", "BackgroundNormal").unwrap_or(active);
        (active, inactive)
    } else if has("WM") {
        let active = color("WM", "frame").unwrap_or(window);
        (active, color("WM", "inactiveFrame").unwrap_or(active))
    } else {
        (window, window)
    };
    let text = color("Colors:View", "ForegroundNormal").unwrap_or([35, 38, 41]);
    let inactive_text = color("Colors:View][Inactive", "ForegroundNormal").unwrap_or(text);
    let contrast = entry(kdeglobals, "KDE", "frameContrast")
        .and_then(|value| value.parse::<f32>().ok())
        .map_or(0.2, |value| value.clamp(0.0, 1.0));
    let mix = |from: Rgb, to: Rgb| {
        std::array::from_fn(|i| {
            let (from, to) = (f32::from(from[i]), f32::from(to[i]));
            (from + (to - from) * contrast).round() as u8
        })
    };
    [mix(active, text), mix(inactive, inactive_text)]
}

/// Breeze's corner radius: 2.5 small spacings, a small spacing being a
/// quarter of the height of an "M" in the title font (rounded up to even),
/// and at least 2.
fn radius(kdeglobals: &str, kcmfonts: &str) -> f32 {
    let font = entry(kdeglobals, "WM", "activeFont").unwrap_or("Noto Sans,10");
    let mut fields = font
        .split(',')
        .skip(1)
        .map(|field| field.trim().parse::<f32>().ok());
    let points = fields.next().flatten().filter(|&size| size > 0.0);
    let pixels = fields.next().flatten().filter(|&size| size > 0.0);
    let dpi = entry(kcmfonts, "General", "forceFontDPI")
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|&dpi| dpi > 0.0)
        .unwrap_or(96.0);
    let height = points
        .map(|points| points * dpi / 72.0)
        .or(pixels)
        .unwrap_or(13.0);
    // shortcut: an "M" is taken as 0.72 of the font's size, typical of
    // interface fonts, instead of measuring the font; a title font whose
    // capitals are much taller or shorter can land a step off near 11 points.
    let mut grid = (height * 0.72).ceil() as u32;
    grid += grid % 2;
    2.5 * (grid / 4).max(2) as f32
}

/// Whether KWin decorates windows with Breeze (`kwinrc`, Breeze unless
/// another decoration is named). Others, such as Aurorae themes, draw their
/// own shadows and corners, which this does not imitate.
pub(crate) fn is_breeze(kwinrc: &str) -> bool {
    entry(kwinrc, "org.kde.kdecoration2", "library")
        .is_none_or(|library| library.is_empty() || library == "org.kde.breeze")
}

/// The value of `key` in `[group]` of a KDE configuration file, the last
/// one when it repeats.
fn entry<'a>(text: &'a str, group: &str, key: &str) -> Option<&'a str> {
    let mut current = "";
    let mut found = None;
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = name;
        } else if current == group
            && let Some((name, value)) = line.split_once('=')
            && name.trim() == key
        {
            found = Some(value.trim());
        }
    }
    found
}

/// A KDE colour, `r,g,b` (or `r,g,b,a`) or `#rrggbb`.
fn rgb(value: &str) -> Option<Rgb> {
    if let Some(hex) = value.strip_prefix('#') {
        let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        return Some([byte(0)?, byte(2)?, byte(4)?]);
    }
    let mut parts = value.split(',').map(|part| part.trim().parse::<u8>().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_breezes() {
        let frame = Frame::default();
        // Large: blur radii 48 and 24, drops 12 and 6.
        assert_eq!(frame.layers[0].sigma, 24.0);
        assert_eq!(frame.layers[1].sigma, 12.0);
        assert_eq!(frame.layers[0].drop, 12.0);
        assert_eq!(frame.layers[1].drop, 6.0);
        assert!((frame.layers[0].opacity - 0.6).abs() < 1e-6);
        assert!((frame.layers[1].opacity - 0.15).abs() < 1e-6);
        assert_eq!(frame.color, [0, 0, 0]);
        assert_eq!(frame.radius, 5.0);
        // The window's background towards the text by 0.2.
        assert_eq!(frame.outline, Some([[198, 200, 201]; 2]));
    }

    #[test]
    fn the_shadow_follows_breezerc() {
        let breezerc = "[Common]\nShadowSize=ShadowSmall\nShadowStrength=51\n\
                        ShadowColor=10,20,30\nOutlineEnabled=false\n";
        let frame = Frame::from_settings(breezerc, "", "");
        assert_eq!(frame.layers[0].sigma, 8.0);
        assert_eq!(frame.layers[0].drop, 4.0);
        assert_eq!(frame.layers[1].drop, 2.0);
        assert!((frame.layers[0].opacity - 0.75 * 0.2).abs() < 1e-6);
        assert_eq!(frame.color, [10, 20, 30]);
        assert_eq!(frame.outline, None);
        let none = Frame::from_settings("[Common]\nShadowSize=ShadowNone\n", "", "");
        assert!(none.layers.iter().all(|layer| layer.opacity == 0.0));
    }

    #[test]
    fn the_outline_mixes_the_schemes_colours() {
        let kdeglobals = "[Colors:Header]\nBackgroundNormal=222,224,226\n\
                          [Colors:Header][Inactive]\nBackgroundNormal=239,240,241\n\
                          [Colors:View]\nForegroundNormal=35,38,41\n\
                          [KDE]\nframeContrast=0.5\n";
        let [active, inactive] = Frame::from_settings("", kdeglobals, "").outline.unwrap();
        assert_eq!(active, [129, 131, 134]);
        assert_eq!(inactive, [137, 139, 141]);
        // Without a header colour, the legacy [WM] frame.
        let legacy = "[WM]\nframe=#ff0000\n[Colors:View]\nForegroundNormal=0,0,0\n";
        let [active, inactive] = Frame::from_settings("", legacy, "").outline.unwrap();
        assert_eq!(active, [204, 0, 0]);
        assert_eq!(inactive, active);
    }

    #[test]
    fn the_radius_grows_with_the_title_font() {
        let font = |font: &str| format!("[WM]\nactiveFont={font}\n");
        let radius = |kdeglobals: &str, kcmfonts: &str| {
            Frame::from_settings("", kdeglobals, kcmfonts).radius
        };
        assert_eq!(
            radius(
                &font("Inter Display,10,-1,5,500,0,0,0,0,0,0,0,0,0,0,1,Medium"),
                ""
            ),
            5.0
        );
        assert_eq!(radius(&font("Noto Sans,12,-1,5,400"), ""), 7.5);
        assert_eq!(radius(&font("Noto Sans,16,-1,5,400"), ""), 10.0);
        // A size in pixels, and a forced font DPI.
        assert_eq!(radius(&font("Noto Sans,-1,22,5,400"), ""), 10.0);
        let dpi = "[General]\nforceFontDPI=120\n";
        assert_eq!(radius(&font("Noto Sans,10,-1,5,400"), dpi), 7.5);
    }

    #[test]
    fn colours_and_entries_are_read() {
        assert_eq!(rgb("1,2,3"), Some([1, 2, 3]));
        assert_eq!(rgb("1,2,3,255"), Some([1, 2, 3]));
        assert_eq!(rgb("#0a0b0c"), Some([10, 11, 12]));
        assert_eq!(rgb("red"), None);
        let text = "[A]\nkey=1\n[B]\nkey=2\n[A]\nkey = 3\n";
        assert_eq!(entry(text, "A", "key"), Some("3"));
        assert_eq!(entry(text, "B", "key"), Some("2"));
        assert_eq!(entry(text, "C", "key"), None);
    }

    #[test]
    fn only_breeze_is_imitated() {
        let library = |name: &str| format!("[org.kde.kdecoration2]\nlibrary={name}\n");
        assert!(is_breeze(""));
        assert!(is_breeze("[org.kde.kdecoration2]\nButtonsOnRight=IAX\n"));
        assert!(is_breeze(&library("org.kde.breeze")));
        assert!(!is_breeze(&library("org.kde.kwin.aurorae")));
        assert!(!is_breeze(&library("org.kde.oxygen")));
    }
}
