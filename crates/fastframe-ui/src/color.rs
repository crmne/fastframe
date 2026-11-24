//! Parsing theme colours and the colour arithmetic gpui-kit's theme
//! fallbacks use, so a theme file resolves to the same colours here.

use egui::Color32;

use crate::tailwind;

/// Parses a theme colour: `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`, a named
/// colour (`white`, `black`, `transparent`, `neutral-200`), any of those with
/// an opacity (`neutral-200/60`, in percent), or a `linear-gradient(...)`,
/// which resolves to its first colour as gpui-kit's solid fallback does.
pub(crate) fn parse(value: &str) -> Option<Color32> {
    let value = value.trim();
    if let Some(inner) = value
        .strip_prefix("linear-gradient(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        // The first part is the direction; the first colour stop follows.
        let stop = inner.split(',').nth(1)?.split_whitespace().next()?;
        return parse(stop);
    }
    if let Some(hex) = value.strip_prefix('#') {
        return parse_hex(hex);
    }
    let (name, opacity) = match value.split_once('/') {
        Some((name, opacity)) => (name, Some(opacity.trim().parse::<f32>().ok()?)),
        None => (value, None),
    };
    let color = named(name.trim())?;
    Some(match opacity {
        Some(percent) => with_opacity(color, (percent / 100.0).clamp(0.0, 1.0)),
        None => color,
    })
}

fn named(name: &str) -> Option<Color32> {
    match name {
        "white" => return Some(Color32::WHITE),
        "black" => return Some(Color32::BLACK),
        "transparent" => return Some(Color32::TRANSPARENT),
        _ => {}
    }
    let (family, scale) = name.rsplit_once('-')?;
    let rgb = tailwind::lookup(family, scale.parse().ok()?)?;
    Some(from_rgb(rgb))
}

fn parse_hex(hex: &str) -> Option<Color32> {
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digit = |i: usize| u8::from_str_radix(&hex[i..=i], 16).ok().map(|d| d * 17);
    let pair = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    match hex.len() {
        3 => Some(Color32::from_rgb(digit(0)?, digit(1)?, digit(2)?)),
        4 => Some(Color32::from_rgba_unmultiplied(
            digit(0)?,
            digit(1)?,
            digit(2)?,
            digit(3)?,
        )),
        6 => Some(Color32::from_rgb(pair(0)?, pair(2)?, pair(4)?)),
        8 => Some(Color32::from_rgba_unmultiplied(
            pair(0)?,
            pair(2)?,
            pair(4)?,
            pair(6)?,
        )),
        _ => None,
    }
}

pub(crate) fn from_rgb(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

/// The colour with its alpha multiplied by `factor` (gpui's `opacity`, and
/// its `mix_oklab` with transparent black, which comes to the same).
pub(crate) fn with_opacity(color: Color32, factor: f32) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let alpha = (f32::from(a) * factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

/// `top` painted over `bottom` (gpui's `blend`).
pub(crate) fn blend(bottom: Color32, top: Color32) -> Color32 {
    let [br, bg, bb, ba] = bottom.to_srgba_unmultiplied().map(f32::from);
    let [tr, tg, tb, ta] = top.to_srgba_unmultiplied().map(f32::from);
    let (ba, ta) = (ba / 255.0, ta / 255.0);
    let alpha = ta + ba * (1.0 - ta);
    if alpha <= 0.0 {
        return Color32::TRANSPARENT;
    }
    let channel = |b: f32, t: f32| ((t * ta + b * ba * (1.0 - ta)) / alpha).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(br, tr),
        channel(bg, tg),
        channel(bb, tb),
        (alpha * 255.0).round() as u8,
    )
}

/// The colour with its HSL lightness multiplied by `1 - factor` (gpui's
/// `darken`).
pub(crate) fn darken(color: Color32, factor: f32) -> Color32 {
    scale_lightness(color, 1.0 - factor.clamp(0.0, 1.0))
}

/// The colour with its HSL lightness multiplied by `1 + factor` (gpui's
/// `lighten`).
pub(crate) fn lighten(color: Color32, factor: f32) -> Color32 {
    scale_lightness(color, 1.0 + factor.clamp(0.0, 1.0))
}

fn scale_lightness(color: Color32, scale: f32) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let (h, s, l) = to_hsl(r, g, b);
    let (r, g, b) = from_hsl(h, s, (l * scale).clamp(0.0, 1.0));
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let [r, g, b] = [r, g, b].map(|c| f32::from(c) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if max == min {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let to_byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    if s == 0.0 {
        let v = to_byte(l);
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue = |mut t: f32| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (
        to_byte(hue(h + 1.0 / 3.0)),
        to_byte(hue(h)),
        to_byte(hue(h - 1.0 / 3.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_forms() {
        assert_eq!(parse("#fff"), Some(Color32::WHITE));
        assert_eq!(parse("#102030"), Some(Color32::from_rgb(0x10, 0x20, 0x30)));
        assert_eq!(
            parse("#3b82f640"),
            Some(Color32::from_rgba_unmultiplied(0x3b, 0x82, 0xf6, 0x40))
        );
        assert_eq!(parse("#12345"), None);
        assert_eq!(parse("#gggggg"), None);
    }

    #[test]
    fn parses_named_colours_and_opacity() {
        assert_eq!(parse("neutral-200"), Some(from_rgb(0xe5e5e5)));
        assert_eq!(parse("blue-600"), Some(from_rgb(0x2563eb)));
        assert_eq!(
            parse("neutral-200/60"),
            Some(Color32::from_rgba_unmultiplied(0xe5, 0xe5, 0xe5, 153))
        );
        assert_eq!(parse("white"), Some(Color32::WHITE));
        assert_eq!(parse("neutral-201"), None);
        assert_eq!(parse("plaid-500"), None);
    }

    #[test]
    fn a_gradient_resolves_to_its_first_stop() {
        assert_eq!(
            parse("linear-gradient(135deg, #4F46E5, #06B6D4)"),
            Some(from_rgb(0x4f46e5))
        );
        assert_eq!(
            parse("linear-gradient(to right, red-500 25%, blue-600 75%)"),
            parse("red-500")
        );
    }

    #[test]
    fn blending_opaque_over_opaque_is_the_top() {
        let top = from_rgb(0x336699);
        assert_eq!(blend(Color32::WHITE, top), top);
        let half = with_opacity(Color32::BLACK, 0.5);
        assert_eq!(
            blend(Color32::WHITE, half),
            Color32::from_rgb(127, 127, 127)
        );
    }

    #[test]
    fn darken_and_lighten_scale_lightness() {
        assert_eq!(
            darken(Color32::WHITE, 0.1),
            Color32::from_rgb(230, 230, 230)
        );
        assert_eq!(
            lighten(Color32::from_rgb(100, 100, 100), 0.5),
            Color32::from_rgb(150, 150, 150)
        );
        let red = from_rgb(0xff0000);
        assert_eq!(darken(red, 0.5), Color32::from_rgb(128, 0, 0));
    }
}
