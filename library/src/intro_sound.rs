use std::f32::consts::TAU;

use crate::intro::{EMBLEM_COMPLETE, LOGO_APPEARS, LOGO_SETTLES};

const GAIN: f32 = 0.5;
const SWELL_ENDS: f32 = 6.4;
const DRONE_NOTES: [f32; 5] = [36.71, 73.42, 110.0, 146.83, 220.0];
const DRONE_HARMONICS: usize = 5;
const EMBLEM_CHORD: [f32; 4] = [146.83, 220.0, 369.99, 554.37];
const SPARKLES: [f32; 6] = [1174.66, 1479.98, 1760.0, 2217.46, 2637.02, 2959.96];
const SPARKLE_SPACING: f32 = 0.09;
const LOGO_CHORD: [f32; 5] = [98.0, 293.66, 440.0, 587.33, 739.99];
const LOGO_NOTE_SPACING: f32 = 0.14;
const BELL_PARTIALS: [(f32, f32, f32); 4] = [
    (1.0, 1.0, 1.0),
    (2.0, 0.45, 1.6),
    (2.76, 0.25, 2.6),
    (5.4, 0.12, 4.5),
];

pub struct IntroSound {
    frame: u64,
    sample_rate: f32,
}

impl IntroSound {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            frame: 0,
            sample_rate,
        }
    }

    pub fn next_frame(&mut self) -> [f32; 2] {
        let seconds = self.frame as f32 / self.sample_rate;
        self.frame += 1;
        let [left, right] = [-1.0, 1.0].map(|side| {
            let mix = swell(seconds, side)
                + emblem_locks(seconds - EMBLEM_COMPLETE, side)
                + logo_chimes(seconds - LOGO_APPEARS, side)
                + mew(seconds - LOGO_SETTLES);
            (mix * GAIN).tanh()
        });
        [left, right]
    }
}

fn swell(seconds: f32, side: f32) -> f32 {
    if seconds > SWELL_ENDS {
        return 0.0;
    }
    let rising = (seconds / EMBLEM_COMPLETE).min(1.0).powi(2);
    let falling = ((SWELL_ENDS - seconds) / 1.8).clamp(0.0, 1.0);
    let brightness = 0.15 + 0.5 * rising;
    let drone: f32 = DRONE_NOTES
        .iter()
        .enumerate()
        .map(|(index, note)| {
            let detune = 1.0 + side * 0.002 * (index as f32 + 1.0);
            let mut level = 0.2;
            (1..=DRONE_HARMONICS)
                .map(|harmonic| {
                    let partial = tone(note * detune * harmonic as f32, seconds) * level;
                    level *= brightness;
                    partial
                })
                .sum::<f32>()
        })
        .sum();
    drone * rising * falling
}

fn emblem_locks(since: f32, side: f32) -> f32 {
    let chord: f32 = EMBLEM_CHORD
        .iter()
        .map(|note| bell(note * (1.0 + side * 0.0015), since, 0.9) * 0.22)
        .sum();
    let sparkles: f32 = SPARKLES
        .iter()
        .enumerate()
        .map(|(index, note)| {
            let pan = if index % 2 == 0 { side } else { -side };
            bell(*note, since - index as f32 * SPARKLE_SPACING, 2.2) * (0.05 + 0.025 * pan)
        })
        .sum();
    chord + sparkles
}

fn logo_chimes(since: f32, side: f32) -> f32 {
    LOGO_CHORD
        .iter()
        .enumerate()
        .map(|(index, note)| {
            let struck = since - index as f32 * LOGO_NOTE_SPACING;
            bell(note * (1.0 + side * 0.001), struck, 0.7) * 0.3
        })
        .sum()
}

fn mew(since: f32) -> f32 {
    const LENGTH: f32 = 0.42;
    if !(0.0..LENGTH).contains(&since) {
        return 0.0;
    }
    let position = since / LENGTH;
    let glide = LENGTH / std::f32::consts::PI * (1.0 - (position * std::f32::consts::PI).cos());
    let phase = 620.0 * since + 260.0 * glide;
    let envelope = (position * std::f32::consts::PI).sin().powi(2);
    let openness = envelope * 0.6;
    let voice = turn(phase) + openness * turn(phase * 2.0) + openness * 0.5 * turn(phase * 3.0);
    voice * envelope * 0.13
}

fn bell(note: f32, since: f32, decay: f32) -> f32 {
    if since < 0.0 {
        return 0.0;
    }
    let attack = (since * 200.0).min(1.0);
    BELL_PARTIALS
        .iter()
        .map(|(ratio, level, speed)| {
            tone(note * ratio, since) * level * (-since * decay * speed).exp()
        })
        .sum::<f32>()
        * attack
}

fn tone(frequency: f32, seconds: f32) -> f32 {
    turn(frequency * seconds)
}

fn turn(turns: f32) -> f32 {
    (turns.fract() * TAU).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: f32 = 48_000.0;

    fn render(seconds: f32) -> Vec<[f32; 2]> {
        let mut sound = IntroSound::new(SAMPLE_RATE);
        (0..(seconds * SAMPLE_RATE) as usize)
            .map(|_| sound.next_frame())
            .collect()
    }

    #[test]
    fn never_clips_and_never_clicks() {
        let sound = render(14.0);
        assert!(sound.iter().flatten().all(|sample| sample.abs() < 0.98));
        let largest_jump = sound
            .windows(2)
            .map(|pair| (pair[1][0] - pair[0][0]).abs())
            .fold(0.0, f32::max);
        assert!(largest_jump < 0.25, "jump of {largest_jump}");
    }

    #[test]
    fn rings_out_after_the_intro() {
        let sound = render(18.0);
        let tail = &sound[sound.len() - 4_800..];
        assert!(tail.iter().flatten().all(|sample| sample.abs() < 0.01));
    }
}
