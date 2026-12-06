use eframe::egui;
use fastframe_ui::{
    AudioWaveform, Button, Size, SpeechButton, SpeechIndicator, SpeechLevels, SpeechStatus,
    SpeechWaveform, tokens, waveform_peaks,
};

use super::{Story, section};

pub(crate) const STORY: Story = Story {
    name: "Speech",
    slug: "speech",
    description: "Dictation controls: a button that shows the voice's level while it listens, a scrolling waveform, and a voice note's waveform with a scrubber. The app supplies the audio.",
    show,
};

pub(crate) struct State {
    status: SpeechStatus,
    levels: SpeechLevels,
    /// When the synthetic voice last spoke a level, in seconds.
    next_level: f64,
    /// When a stopping session goes idle.
    idle_at: f64,
    peaks: Vec<f32>,
    position: f32,
    playing: bool,
    small_status: SpeechStatus,
}

impl Default for State {
    fn default() -> Self {
        // A clip of a few syllables, for the voice note.
        let samples: Vec<f32> = (0..48_000)
            .map(|i| {
                let t = i as f32 / 48_000.0;
                let envelope = (t * 9.0).sin().abs() * (1.0 - t * 0.6);
                envelope * (t * 2_000.0).sin()
            })
            .collect();
        Self {
            // Listening by default, so the story shows the moving level.
            status: SpeechStatus::Recording,
            levels: SpeechLevels::new(),
            next_level: 0.0,
            idle_at: 0.0,
            peaks: waveform_peaks(&samples, 64),
            position: 0.35,
            playing: true,
            small_status: SpeechStatus::Idle,
        }
    }
}

/// A synthetic voice: syllables of varying loudness, one level every 80 ms.
fn synthetic_level(time: f64) -> f32 {
    let syllable = (time * 4.3).sin().abs() as f32;
    let phrase = (0.5 + 0.5 * (time * 0.9).sin()) as f32;
    (syllable * phrase * 1.1).min(1.0)
}

fn show(ui: &mut egui::Ui, state: &mut super::State) {
    let state = &mut state.speech;
    let time = ui.input(|input| input.time);

    // The app's side: feed levels while capturing, and finish stopping.
    if state.status.is_capturing() {
        if state.status == SpeechStatus::Connecting {
            state.status = SpeechStatus::Recording;
        }
        while state.next_level <= time {
            state
                .levels
                .push_level(synthetic_level(state.next_level), state.next_level);
            state.next_level = state.next_level.max(time - 1.0) + 0.08;
        }
    } else {
        state.next_level = time;
    }
    if state.status == SpeechStatus::Stopping && time >= state.idle_at {
        state.status = SpeechStatus::Idle;
    }
    if state.status == SpeechStatus::Stopping {
        ui.ctx().request_repaint();
    }

    section(ui, "Dictation", |ui| {
        ui.vertical(|ui| {
            // docs:begin dictation
            ui.horizontal(|ui| {
                ui.add(
                    SpeechWaveform::new(&state.levels)
                        .capturing(state.status.is_capturing())
                        .size(Size::XSmall)
                        .width(48.0),
                );
                if ui
                    .add(SpeechButton::new(state.status, &state.levels).xsmall())
                    .clicked()
                {
                    state.status = state.status.toggled();
                    if state.status == SpeechStatus::Stopping {
                        state.idle_at = time + 1.0;
                    } else {
                        state.levels.reset();
                    }
                }
            });
            if state.status.is_capturing() {
                ui.add(
                    SpeechWaveform::new(&state.levels)
                        .capturing(true)
                        .size(Size::Large)
                        .width(ui.available_width().min(480.0)),
                );
            }
            // docs:end
        });
    });

    section(ui, "Button sizes and states", |ui| {
        // docs:begin states
        for size in [Size::XSmall, Size::Small, Size::Medium] {
            ui.add(SpeechButton::new(SpeechStatus::Idle, &state.levels).size(size));
        }
        ui.add(SpeechButton::new(SpeechStatus::Recording, &state.levels));
        ui.add(SpeechButton::new(SpeechStatus::Stopping, &state.levels));
        ui.add(SpeechButton::new(SpeechStatus::Idle, &state.levels).available(false));
        ui.add(SpeechButton::new(SpeechStatus::Idle, &state.levels).disabled(true));
        if ui
            .add(SpeechButton::new(state.small_status, &state.levels).small())
            .clicked()
        {
            state.small_status = match state.small_status {
                SpeechStatus::Idle => SpeechStatus::Recording,
                _ => SpeechStatus::Idle,
            };
        }
        // docs:end
    });

    section(ui, "Indicator", |ui| {
        // docs:begin indicator
        let primary = tokens(ui.ctx()).primary.background;
        ui.add(SpeechIndicator::new(&state.levels).size(Size::Small));
        ui.add(SpeechIndicator::new(&state.levels));
        ui.add(SpeechIndicator::new(&state.levels).color(primary));
        // docs:end
    });

    section(ui, "Waveform sizes", |ui| {
        ui.vertical(|ui| {
            // docs:begin waveform
            for size in [Size::XSmall, Size::Small, Size::Medium, Size::Large] {
                ui.add(
                    SpeechWaveform::new(&state.levels)
                        .capturing(state.status.is_capturing())
                        .size(size)
                        .width(160.0),
                );
            }
            // docs:end
        });
    });

    section(ui, "Voice note", |ui| {
        // docs:begin voice-note
        let label = if state.playing { "Pause" } else { "Play" };
        if ui.add(Button::new(label).small()).clicked() {
            state.playing = !state.playing;
        }
        let knob = state.playing || state.position > 0.0;
        ui.add(
            AudioWaveform::new(&state.peaks, &mut state.position)
                .width(220.0)
                .knob(knob),
        );
        let seconds = (state.position * 12.0).round() as u32;
        ui.label(format!("0:{seconds:02} / 0:12"));
        // docs:end
    });
    if state.playing {
        let dt = ui.input(|input| input.stable_dt).min(0.1);
        state.position += dt / 12.0;
        if state.position >= 1.0 {
            state.position = 0.0;
            state.playing = false;
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }
}
