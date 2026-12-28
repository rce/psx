use crate::SAMPLE_RATE;

pub const OPEN_CUTOFF_HZ: f32 = 18_000.0;

const FULLY_FILTERED_HZ: f32 = 12_000.0;
const DAMPING: f32 = 1.2;
const FRAMES_PER_UPDATE: u32 = 64;
const GLIDE_PER_UPDATE: f32 = 0.05;

pub struct LowPass {
    cutoff: f32,
    target: f32,
    bypass: f32,
    coefficients: [f32; 3],
    states: [[f32; 2]; 2],
    countdown: u32,
}

impl LowPass {
    pub fn new(cutoff: f32) -> Self {
        LowPass { cutoff, target: cutoff, bypass: 0.0, coefficients: [0.0; 3], states: [[0.0; 2]; 2], countdown: 0 }
    }

    pub fn glide_to(&mut self, cutoff: f32) {
        self.target = cutoff;
    }

    pub fn process(&mut self, frame: [f32; 2]) -> [f32; 2] {
        if self.countdown == 0 {
            self.countdown = FRAMES_PER_UPDATE;
            self.update_coefficients();
        }
        self.countdown -= 1;
        [0, 1].map(|side| {
            let filtered = self.filter(side, frame[side]);
            filtered + (frame[side] - filtered) * self.bypass
        })
    }

    fn filter(&mut self, side: usize, input: f32) -> f32 {
        let [a1, a2, a3] = self.coefficients;
        let [band, low] = self.states[side];
        let high = input - low;
        let next_band = a1 * band + a2 * high;
        let next_low = low + a2 * band + a3 * high;
        self.states[side] = [2.0 * next_band - band, 2.0 * next_low - low];
        next_low
    }

    fn update_coefficients(&mut self) {
        self.cutoff += (self.target - self.cutoff) * GLIDE_PER_UPDATE;
        self.bypass = ((self.cutoff - FULLY_FILTERED_HZ) / (OPEN_CUTOFF_HZ - FULLY_FILTERED_HZ)).clamp(0.0, 1.0);
        let g = (std::f32::consts::PI * self.cutoff / SAMPLE_RATE).tan();
        let a1 = 1.0 / (1.0 + g * (g + DAMPING));
        self.coefficients = [a1, g * a1, g * g * a1];
    }
}
