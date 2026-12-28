use std::time::{Duration, SystemTime, UNIX_EPOCH};

use music::{Music, SAMPLE_RATE};
use sdl2::Sdl;
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};

use crate::intro_sound::IntroSound;

const FADE_IN: Duration = Duration::from_millis(1500);
const FADE_OUT: Duration = Duration::from_millis(400);
const INTRO_RING_OUT: Duration = Duration::from_secs(3);
const INTRO_SKIP_FADE: Duration = Duration::from_millis(200);
const FRAMES_PER_BUFFER: u16 = 1024;
const BUFFERS_IN_FLIGHT: u32 = 3;

pub struct MenuMusic {
    device: AudioDevice<Player>,
}

impl MenuMusic {
    pub fn start(sdl: &Sdl, with_intro: bool) -> Result<Self, String> {
        let format = AudioSpecDesired {
            freq: Some(SAMPLE_RATE as i32),
            channels: Some(2),
            samples: Some(FRAMES_PER_BUFFER),
        };
        let player = Player::new(with_intro);
        let device = sdl.audio()?.open_playback(None, &format, |_| player)?;
        device.resume();
        Ok(Self { device })
    }

    pub fn finish_intro(&mut self) {
        self.device.lock().leave_intro(INTRO_RING_OUT);
    }

    pub fn skip_intro(&mut self) {
        self.device.lock().leave_intro(INTRO_SKIP_FADE);
    }

    pub fn fade_out(&mut self) -> Duration {
        self.device.lock().fade_out(FADE_OUT);
        FADE_OUT + buffered_audio()
    }
}

struct Player {
    intro: Option<IntroSound>,
    intro_volume: Volume,
    music: Music,
    music_playing: bool,
    music_volume: Volume,
}

impl Player {
    fn new(with_intro: bool) -> Self {
        Self {
            intro: with_intro.then(|| IntroSound::new(SAMPLE_RATE)),
            intro_volume: Volume::at(1.0),
            music: Music::new(seed_from_clock()),
            music_playing: !with_intro,
            music_volume: Volume::at(if with_intro { 0.0 } else { 1.0 }),
        }
    }

    fn leave_intro(&mut self, fade: Duration) {
        if !self.music_playing {
            self.intro_volume.fade_to(0.0, fade);
            self.music_volume.fade_to(1.0, FADE_IN);
            self.music_playing = true;
        }
    }

    fn fade_out(&mut self, fade: Duration) {
        self.intro_volume.fade_to(0.0, fade);
        self.music.fade_out(fade.as_secs_f32());
    }
}

impl AudioCallback for Player {
    type Channel = f32;

    fn callback(&mut self, interleaved_stereo: &mut [f32]) {
        if self.music_playing {
            self.music.render(interleaved_stereo);
        } else {
            interleaved_stereo.fill(0.0);
        }
        for frame in interleaved_stereo.as_chunks_mut::<2>().0 {
            let music_volume = self.music_volume.next();
            let intro_volume = self.intro_volume.next();
            let intro = match &mut self.intro {
                Some(sound) => sound.next_frame(),
                None => [0.0; 2],
            };
            for (sample, intro) in frame.iter_mut().zip(intro) {
                *sample = (*sample * music_volume + intro * intro_volume).clamp(-1.0, 1.0);
            }
        }
        if self.intro_volume.level == 0.0 {
            self.intro = None;
        }
    }
}

struct Volume {
    level: f32,
    target: f32,
    step: f32,
}

impl Volume {
    fn at(level: f32) -> Self {
        Self {
            level,
            target: level,
            step: 0.0,
        }
    }

    fn fade_to(&mut self, target: f32, duration: Duration) {
        self.target = target;
        self.step = (target - self.level).abs() / (duration.as_secs_f32() * SAMPLE_RATE);
    }

    fn next(&mut self) -> f32 {
        let remaining = self.target - self.level;
        if remaining.abs() <= self.step {
            self.level = self.target;
        } else {
            self.level += self.step * remaining.signum();
        }
        self.level
    }
}

fn seed_from_clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64)
}

fn buffered_audio() -> Duration {
    Duration::from_secs_f32(f32::from(FRAMES_PER_BUFFER) / SAMPLE_RATE) * BUFFERS_IN_FLIGHT
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest(player: &mut Player, duration: Duration) -> f32 {
        let mut audio = vec![0.0; (duration.as_secs_f32() * SAMPLE_RATE) as usize * 2];
        player.callback(&mut audio);
        audio.into_iter().map(f32::abs).fold(0.0, f32::max)
    }

    #[test]
    fn skipping_the_intro_brings_in_the_music() {
        let mut player = Player::new(true);
        loudest(&mut player, Duration::from_secs(1));
        assert!(!player.music_playing);
        player.leave_intro(INTRO_SKIP_FADE);
        loudest(&mut player, INTRO_SKIP_FADE * 2);
        assert!(player.intro.is_none());
        assert!(loudest(&mut player, Duration::from_secs(20)) > 0.05);
    }

    #[test]
    fn quitting_during_the_intro_fades_to_silence() {
        let mut player = Player::new(true);
        loudest(&mut player, Duration::from_secs(3));
        player.fade_out(FADE_OUT);
        loudest(&mut player, FADE_OUT * 2);
        assert_eq!(loudest(&mut player, Duration::from_millis(100)), 0.0);
    }
}
