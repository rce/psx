mod reverb;
mod voices;

use reverb::Reverb;
use voices::{Bell, Glide, Mew, StringSection, Swoosh, boom};

use crate::intro::{EMBLEM_COMPLETE, LOGO_APPEARS, LOGO_SETTLES};

const TENSION_CHORD: [f32; 7] = [98.0, 146.83, 196.0, 246.94, 293.66, 349.23, 392.0];
const TENSION_BASS: f32 = 49.0;
const RELEASE_ROOT: f32 = 32.7;
const PURE_RELEASE_CHORD: [f32; 9] = [4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0, 14.0, 16.0];
const RELEASE_DECAY: f32 = 0.17;
const TENSION_GLIDE: f32 = 1.15;
const RELEASE_GLIDE: f32 = EMBLEM_COMPLETE + 1.1;
const SWOOSH_LENGTH: f32 = 1.0;
const EMBLEM_BELL_NOTE: f32 = 3136.0;
const EMBLEM_BELL_TIMES: [f32; 4] = [-0.7, -0.2, 0.3, 0.8];
const TWINKLE_SPACING: f32 = 0.115;
const TWINKLES_BEGIN: f32 = LOGO_APPEARS + 0.25;
const STACKED_FOURTHS: [f32; 9] = [
    2093.0, 2793.83, 3729.31, 3135.96, 4186.01, 2793.83, 3729.31, 2349.32, 3135.96,
];
const LOGO_WARMTH_NOTE: f32 = 392.0;
const GAIN: f32 = 1.05;

pub struct IntroSound {
    frame: u64,
    sample_rate: f32,
    tension: StringSection,
    release: StringSection,
    glides: [Glide; 2],
    swoosh: Swoosh,
    bells: Vec<Bell>,
    mew: Mew,
    reverb: Reverb,
}

impl IntroSound {
    pub fn new(sample_rate: f32) -> Self {
        let release_chord = PURE_RELEASE_CHORD.map(|ratio| ratio * RELEASE_ROOT);
        Self {
            frame: 0,
            sample_rate,
            tension: StringSection::new(&TENSION_CHORD, sample_rate),
            release: StringSection::new(&release_chord, sample_rate),
            glides: [TENSION_GLIDE, RELEASE_GLIDE].map(|start| Glide::new(start, sample_rate)),
            swoosh: Swoosh::new(LOGO_APPEARS - SWOOSH_LENGTH, SWOOSH_LENGTH, sample_rate),
            bells: emblem_bells()
                .chain(logo_twinkles())
                .chain([logo_warmth()])
                .collect(),
            mew: Mew::new(LOGO_SETTLES, sample_rate),
            reverb: Reverb::new(sample_rate),
        }
    }

    pub fn next_frame(&mut self) -> [f32; 2] {
        let seconds = self.frame as f32 / self.sample_rate;
        self.frame += 1;

        let strings = self.next_strings(seconds);
        let bass = tension_bass(seconds) + boom(seconds - EMBLEM_COMPLETE, RELEASE_ROOT);
        let sparkle = self.next_sparkle(seconds);

        let echo = self.reverb.next_frame(
            [0, 1].map(|channel| strings[channel] * 0.35 + sparkle[channel] * 0.7 + bass * 0.05),
        );
        [0, 1].map(|channel| {
            let dry = strings[channel] + bass + sparkle[channel] * 0.6;
            ((dry + echo[channel]) * GAIN).tanh()
        })
    }

    fn next_strings(&mut self, seconds: f32) -> [f32; 2] {
        let since_release = seconds - EMBLEM_COMPLETE;
        let resolved = ((since_release + 0.05) / 0.1).clamp(0.0, 1.0);
        let mut strings = [0.0; 2];
        if resolved < 1.0 {
            let level = (seconds / 0.12).min(1.0) * (0.75 + 0.25 * seconds / EMBLEM_COMPLETE);
            add(
                &mut strings,
                self.tension.next_frame(seconds),
                level * (1.0 - resolved),
            );
        }
        if resolved > 0.0 {
            let level = 1.15 * (-since_release.max(0.0) * RELEASE_DECAY).exp();
            add(
                &mut strings,
                self.release.next_frame(seconds),
                level * resolved,
            );
        }
        strings
    }

    fn next_sparkle(&mut self, seconds: f32) -> [f32; 2] {
        let mut sparkle = self.swoosh.next_frame(seconds);
        for glide in &mut self.glides {
            add(&mut sparkle, glide.next_frame(seconds), 1.0);
        }
        for bell in &self.bells {
            add(&mut sparkle, bell.at(seconds), 1.0);
        }
        add(&mut sparkle, [self.mew.next_sample(seconds); 2], 1.0);
        sparkle
    }
}

fn emblem_bells() -> impl Iterator<Item = Bell> {
    EMBLEM_BELL_TIMES
        .into_iter()
        .enumerate()
        .map(|(index, offset)| Bell {
            struck_at: EMBLEM_COMPLETE + offset,
            note: EMBLEM_BELL_NOTE,
            level: 0.034,
            decay: 1.3,
            pan: if index % 2 == 0 { -0.5 } else { 0.5 },
        })
}

fn logo_twinkles() -> impl Iterator<Item = Bell> {
    STACKED_FOURTHS
        .into_iter()
        .enumerate()
        .map(|(index, note)| Bell {
            struck_at: TWINKLES_BEGIN + index as f32 * TWINKLE_SPACING,
            note,
            level: 0.022,
            decay: 2.6,
            pan: if index % 2 == 0 { 0.7 } else { -0.7 },
        })
}

fn logo_warmth() -> Bell {
    Bell {
        struck_at: TWINKLES_BEGIN,
        note: LOGO_WARMTH_NOTE,
        level: 0.028,
        decay: 0.6,
        pan: 0.0,
    }
}

fn tension_bass(seconds: f32) -> f32 {
    let fading = ((EMBLEM_COMPLETE - seconds) / 0.1).clamp(0.0, 1.0);
    let level = (seconds / 0.12).min(1.0) * (0.06 + 0.3 * (-seconds * 1.1).exp());
    voices::tone(TENSION_BASS, seconds) * level * fading
}

fn add(mix: &mut [f32; 2], sound: [f32; 2], level: f32) {
    for (sample, addition) in mix.iter_mut().zip(sound) {
        *sample += addition * level;
    }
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

    fn loudness(sound: &[[f32; 2]], from: f32, to: f32) -> f32 {
        let range = (from * SAMPLE_RATE) as usize..(to * SAMPLE_RATE) as usize;
        let count = range.len() as f32;
        (sound[range]
            .iter()
            .map(|[left, _]| left * left)
            .sum::<f32>()
            / count)
            .sqrt()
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
    fn the_completed_emblem_is_the_loudest_moment() {
        let sound = render(10.0);
        let climax = loudness(&sound, EMBLEM_COMPLETE, EMBLEM_COMPLETE + 0.5);
        assert!(climax > 1.5 * loudness(&sound, 2.0, 3.0));
        assert!(climax > 1.5 * loudness(&sound, 7.0, 8.0));
    }
}
