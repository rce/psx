use std::time::{Duration, SystemTime, UNIX_EPOCH};

use music::{Music, SAMPLE_RATE};
use sdl2::Sdl;
use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired};

const FADE_OUT: Duration = Duration::from_millis(400);
const FRAMES_PER_BUFFER: u16 = 1024;
const BUFFERS_IN_FLIGHT: u32 = 3;

pub struct MenuMusic {
    device: AudioDevice<Player>,
}

impl MenuMusic {
    pub fn start(sdl: &Sdl) -> Result<Self, String> {
        let format = AudioSpecDesired {
            freq: Some(SAMPLE_RATE as i32),
            channels: Some(2),
            samples: Some(FRAMES_PER_BUFFER),
        };
        let music = Music::new(seed_from_clock());
        let device = sdl
            .audio()?
            .open_playback(None, &format, |_| Player(music))?;
        device.resume();
        Ok(Self { device })
    }

    pub fn fade_out(&mut self) -> Duration {
        self.device.lock().0.fade_out(FADE_OUT.as_secs_f32());
        FADE_OUT + buffered_audio()
    }
}

struct Player(Music);

impl AudioCallback for Player {
    type Channel = f32;

    fn callback(&mut self, interleaved_stereo: &mut [f32]) {
        self.0.render(interleaved_stereo);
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
