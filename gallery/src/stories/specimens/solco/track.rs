//! A made-up house track for the waveform specimens: four-on-the-floor at
//! 124 BPM with an intro, a groove, a breakdown with a riser, a drop and an
//! outro, analysed into Solco's 150-point-per-second band levels, plus its
//! cues. Nothing here is real audio.

use std::sync::OnceLock;

use eframe::egui::Color32;

pub(super) const BPM: f64 = 124.0;
pub(super) const BEAT: f64 = 60.0 / BPM;
pub(super) const BARS: usize = 176;
pub(super) const DURATION: f64 = BARS as f64 * 4.0 * BEAT;
const POINTS_PER_SECOND: f64 = 150.0;

/// One analysis point: overall level and the three bands, each 0 to 1.
#[derive(Clone, Copy, Default)]
pub(super) struct Point {
    pub rms: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

/// A deterministic grain of noise for index `i`, 0 to 1.
fn grain(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65_535.0
}

fn point_at(index: u32) -> Point {
    let t = f64::from(index) / POINTS_PER_SECOND;
    let beats = t / BEAT;
    let bar = (beats / 4.0) as usize;
    let beat_in_bar = (beats as usize) % 4;
    let since_beat = (beats.fract() * BEAT) as f32;
    let since_eighth = ((beats * 2.0).fract() * BEAT / 2.0) as f32;
    let since_sixteenth = ((beats * 4.0).fract() * BEAT / 4.0) as f32;
    let offbeat = (beats * 2.0) as usize % 2 == 1;
    let (kick, bass, clap, hats, sixteenths, pad) = match bar {
        0..16 => (1.0, 0.0, 0.0, 0.6, 0.0, 0.0),
        16..32 => (1.0, 0.8, 0.8, 0.7, 0.0, 0.0),
        32..64 => (1.0, 1.0, 1.0, 0.8, 0.6, 0.0),
        64..80 => (0.0, 0.0, 0.0, 0.25, 0.0, 1.0),
        80..144 => (1.0, 1.0, 1.0, 1.0, 0.9, 0.4),
        144..160 => (1.0, 1.0, 0.0, 0.8, 0.5, 0.0),
        _ => {
            let fade = 1.0 - (bar - 160) as f32 / 16.0;
            (fade, 0.0, 0.0, 0.6 * fade, 0.0, 0.0)
        }
    };
    let riser = if (72..80).contains(&bar) {
        ((beats - 288.0) / 32.0) as f32
    } else {
        0.0
    };
    let noise = grain(index);
    let low = kick * 0.95 * (-since_beat / 0.09).exp()
        + if offbeat {
            bass * 0.42 * (-since_eighth / 0.12).exp()
        } else {
            0.0
        };
    let mid = if beat_in_bar % 2 == 1 {
        clap * 0.72 * (-since_beat / 0.07).exp()
    } else {
        0.0
    } + pad * (0.3 + 0.06 * (t as f32 * 0.9).sin())
        + bass * 0.1
        + 0.03 * noise;
    let high = if offbeat {
        hats * 0.5 * (-since_eighth / 0.03).exp()
    } else {
        0.0
    } + sixteenths * 0.2 * (-since_sixteenth / 0.02).exp()
        + riser * (0.35 + 0.15 * noise)
        + 0.04 * noise;
    let rms = ((low * low + mid * mid + high * high).sqrt() * 0.8).clamp(0.0, 1.0);
    Point {
        rms,
        low,
        mid,
        high,
    }
}

/// The analysed points, made once.
pub(super) fn points() -> &'static [Point] {
    static POINTS: OnceLock<Vec<Point>> = OnceLock::new();
    POINTS.get_or_init(|| {
        let count = (DURATION * POINTS_PER_SECOND) as u32;
        (0..count).map(point_at).collect()
    })
}

/// The column of `seconds` to `seconds + span`: power averaged over the
/// points under it, or the nearest point when the column is finer.
pub(super) fn column(seconds: f64, span: f64) -> Option<Point> {
    let points = points();
    if seconds < 0.0 || seconds >= DURATION {
        return None;
    }
    let first = (seconds * POINTS_PER_SECOND) as usize;
    let last = (((seconds + span) * POINTS_PER_SECOND) as usize)
        .max(first + 1)
        .min(points.len());
    let under = points.get(first..last)?;
    let n = under.len() as f32;
    let power =
        |value: fn(&Point) -> f32| (under.iter().map(|p| value(p).powi(2)).sum::<f32>() / n).sqrt();
    Some(Point {
        rms: power(|p| p.rms),
        low: power(|p| p.low),
        mid: power(|p| p.mid),
        high: power(|p| p.high),
    })
}

/// How tall a column's level draws (waveform_look.rs:12).
pub(super) fn energy(rms: f32) -> f32 {
    rms.clamp(0.0, 1.0).powf(0.62)
}

/// Each band's height as a fraction of the column's (waveform_look.rs:32,
/// :56): the dominant band accentuated, lows 44 to 100%, mids 18 to 76%,
/// highs 3 to 32%.
pub(super) fn layer_fractions(point: Point) -> [f32; 3] {
    let energies = [point.low, point.mid, point.high].map(|level| level.max(0.0).powf(1.45));
    let total = energies.iter().sum::<f32>();
    let shares = if total > 0.0 {
        energies.map(|energy| energy / total)
    } else {
        [0.5, 0.32, 0.18]
    };
    let [low, mid, high] = shares.map(|share| share.clamp(0.0, 1.0).sqrt());
    [0.44 + 0.56 * low, 0.18 + 0.58 * mid, 0.03 + 0.29 * high]
}

pub(super) const LOW_WAVEFORM_COLOR: Color32 = Color32::from_rgb(24, 87, 232);
pub(super) const MID_WAVEFORM_COLOR: Color32 = Color32::from_rgb(244, 137, 24);
/// The dark ink on a hot cue's tag.
pub(super) const CUE_INK: Color32 = Color32::from_rgb(0x15, 0x14, 0x12);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CueKind {
    Hot,
    Memory,
}

#[derive(Clone, Copy)]
pub(super) struct Cue {
    pub kind: CueKind,
    pub slot: u8,
    pub seconds: f64,
    pub loop_end: Option<f64>,
    pub label: &'static str,
}

const fn bar(n: usize) -> f64 {
    (n - 1) as f64 * 4.0 * BEAT
}

pub(super) const CUES: [Cue; 7] = [
    Cue {
        kind: CueKind::Hot,
        slot: 0,
        seconds: bar(1),
        loop_end: None,
        label: "Intro",
    },
    Cue {
        kind: CueKind::Hot,
        slot: 1,
        seconds: bar(17),
        loop_end: None,
        label: "",
    },
    Cue {
        kind: CueKind::Hot,
        slot: 2,
        seconds: bar(33),
        loop_end: Some(bar(35)),
        label: "Groove",
    },
    Cue {
        kind: CueKind::Memory,
        slot: 0,
        seconds: bar(49),
        loop_end: None,
        label: "",
    },
    Cue {
        kind: CueKind::Hot,
        slot: 3,
        seconds: bar(65),
        loop_end: None,
        label: "Break",
    },
    Cue {
        kind: CueKind::Hot,
        slot: 4,
        seconds: bar(81),
        loop_end: None,
        label: "Drop",
    },
    Cue {
        kind: CueKind::Memory,
        slot: 0,
        seconds: bar(161),
        loop_end: None,
        label: "",
    },
];

/// A hot cue's colour by slot (cues.rs:109), a memory cue's amber.
pub(super) fn cue_color(cue: &Cue) -> Color32 {
    const PALETTE: [Color32; 8] = [
        Color32::from_rgb(0xf0, 0x39, 0x43),
        Color32::from_rgb(0x3c, 0x9b, 0xf4),
        Color32::from_rgb(0x5c, 0xcd, 0x8f),
        Color32::from_rgb(0xd8, 0x8c, 0xff),
        Color32::from_rgb(0x30, 0xc8, 0xb0),
        Color32::from_rgb(0xf2, 0x8b, 0x36),
        Color32::from_rgb(0x48, 0x70, 0xe8),
        Color32::from_rgb(0xef, 0xe3, 0x74),
    ];
    match cue.kind {
        CueKind::Hot => PALETTE[usize::from(cue.slot) % PALETTE.len()],
        CueKind::Memory => Color32::from_rgb(0xf2, 0xb8, 0x5c),
    }
}

/// A hot cue's letter.
pub(super) fn slot_letter(slot: u8) -> &'static str {
    const LETTERS: [&str; 8] = ["A", "B", "C", "D", "E", "F", "G", "H"];
    LETTERS[usize::from(slot) % LETTERS.len()]
}
