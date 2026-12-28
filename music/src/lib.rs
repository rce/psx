mod bank;
mod composer;
mod filter;
mod reverb;
mod rng;
mod spu;

use bank::Bank;
use composer::Composer;
use filter::LowPass;
use reverb::Reverb;
use spu::Spu;

pub use composer::Style;

pub const SAMPLE_RATE: f32 = 48_000.0;

const MASTER_GAIN: f32 = 0.72;

pub struct Music {
    bank: Bank,
    spu: Spu,
    reverb: Reverb,
    composer: Composer,
    filter: LowPass,
    frames_until_step: usize,
    fade_gain: f32,
    fade_per_frame: f32,
}

impl Music {
    pub fn new(seed: u64) -> Self {
        let composer = Composer::new(seed);
        Music {
            filter: LowPass::new(composer.filter_cutoff()),
            bank: Bank::synthesize(),
            spu: Spu::new(),
            reverb: Reverb::new(),
            composer,
            frames_until_step: 0,
            fade_gain: 1.0,
            fade_per_frame: 0.0,
        }
    }

    pub fn render(&mut self, interleaved_stereo: &mut [f32]) {
        for frame in interleaved_stereo.chunks_exact_mut(2) {
            if self.frames_until_step == 0 {
                self.filter.glide_to(self.composer.filter_cutoff());
                self.composer.play_step(&mut self.spu, &self.bank);
                self.frames_until_step = self.composer.step_frames();
            }
            self.frames_until_step -= 1;

            let mix = self.spu.next_frame(&self.bank);
            let wet = self.reverb.process(mix.send);
            let gain = MASTER_GAIN * self.fade_gain;
            let [left, right] = self.filter.process([mix.dry[0] + wet[0], mix.dry[1] + wet[1]]);
            frame[0] = soft_clip(left * gain);
            frame[1] = soft_clip(right * gain);
            self.fade_gain = (self.fade_gain - self.fade_per_frame).max(0.0);
        }
    }

    pub fn fade_out(&mut self, seconds: f32) {
        self.fade_per_frame = self.fade_gain / (seconds * SAMPLE_RATE - 1.0).max(1.0);
    }

    pub fn is_silent(&self) -> bool {
        self.fade_gain <= 1e-4
    }

    pub fn style(&self) -> Style {
        self.composer.style()
    }

    pub fn bpm(&self) -> f32 {
        self.composer.bpm()
    }

    pub fn track_frames(&self) -> usize {
        self.composer.track_steps() * self.composer.step_frames()
    }
}

fn soft_clip(x: f32) -> f32 {
    let x = x.clamp(-1.5, 1.5);
    x - x * x * x * (4.0 / 27.0)
}
