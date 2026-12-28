use crate::bank::{Bank, Instrument};
use crate::SAMPLE_RATE;

const VOICE_COUNT: usize = 24;
const INTERPOLATION_PHASES: usize = 256;
const GAUSSIAN_SIGMA: f32 = 0.566;
const VIBRATO_HZ: f32 = 5.2;
const AUTOPAN_HZ: f32 = 1.7;
const DUCK_DEPTH: f32 = 0.5;
const DUCK_ATTACK_SECONDS: f32 = 0.003;
const DUCK_RELEASE_SECONDS: f32 = 0.05;
const DUCK_HOLD_FRAMES: u32 = 1_920;

#[derive(Clone, Copy)]
pub struct Note {
    pub instrument: Instrument,
    pub pitch: f32,
    pub volume: f32,
    pub pan: f32,
    pub reverb: f32,
    pub start_offset: usize,
    pub delay_frames: usize,
    pub gate_frames: usize,
    pub attack_seconds: f32,
    pub release_seconds: f32,
    pub vibrato: f32,
    pub autopan: f32,
    pub ducks_bass: bool,
    pub ducked: bool,
}

impl Note {
    pub fn new(instrument: Instrument, pitch: f32, volume: f32, gate_frames: usize) -> Self {
        Note {
            instrument,
            pitch,
            volume,
            pan: 0.0,
            reverb: 0.0,
            start_offset: 0,
            delay_frames: 0,
            gate_frames,
            attack_seconds: 0.001,
            release_seconds: 0.01,
            vibrato: 0.0,
            autopan: 0.0,
            ducks_bass: false,
            ducked: false,
        }
    }
}

pub struct Mix {
    pub dry: [f32; 2],
    pub send: [f32; 2],
}

pub struct Spu {
    voices: [Voice; VOICE_COUNT],
    kernel: [[f32; 4]; INTERPOLATION_PHASES],
    lfo_seconds: f32,
    lfo_countdown: u32,
    vibrato: f32,
    autopan: f32,
    duck: f32,
}

impl Spu {
    pub fn new() -> Self {
        Spu {
            voices: [Voice::IDLE; VOICE_COUNT],
            kernel: gaussian_kernel(),
            lfo_seconds: 0.0,
            lfo_countdown: 0,
            vibrato: 0.0,
            autopan: 0.0,
            duck: 0.0,
        }
    }

    pub fn play(&mut self, note: Note, bank: &Bank) {
        let quietest = self
            .voices
            .iter_mut()
            .min_by(|a, b| a.steal_priority().total_cmp(&b.steal_priority()))
            .unwrap();
        *quietest = Voice::start(note, bank);
    }

    pub fn next_frame(&mut self, bank: &Bank) -> Mix {
        self.advance_lfos();
        let kick_sounds = self.voices.iter().any(|v| v.is_ducking_bass());
        let (target, seconds) = if kick_sounds { (1.0, DUCK_ATTACK_SECONDS) } else { (0.0, DUCK_RELEASE_SECONDS) };
        self.duck += (target - self.duck) / (seconds * SAMPLE_RATE);
        let ducked_gain = 1.0 - DUCK_DEPTH * self.duck;

        let mut mix = Mix { dry: [0.0; 2], send: [0.0; 2] };
        for voice in self.voices.iter_mut().filter(|v| v.active) {
            voice.add_to(&mut mix, bank, &self.kernel, self.vibrato, self.autopan, ducked_gain);
        }
        mix
    }

    fn advance_lfos(&mut self) {
        const INTERVAL: u32 = 64;
        if self.lfo_countdown == 0 {
            self.lfo_countdown = INTERVAL;
            self.lfo_seconds = (self.lfo_seconds + INTERVAL as f32 / SAMPLE_RATE) % 10.0;
            self.vibrato = (self.lfo_seconds * VIBRATO_HZ * std::f32::consts::TAU).sin();
            self.autopan = (self.lfo_seconds * AUTOPAN_HZ * std::f32::consts::TAU).sin();
        }
        self.lfo_countdown -= 1;
    }
}

#[derive(Clone, Copy)]
struct Voice {
    active: bool,
    note: Note,
    frames_played: u32,
    index: usize,
    fraction: f32,
    step: f32,
    envelope: f32,
    attack_step: f32,
    release_factor: f32,
}

impl Voice {
    const IDLE: Voice = Voice {
        active: false,
        note: Note {
            instrument: Instrument::Sub,
            pitch: 0.0,
            volume: 0.0,
            pan: 0.0,
            reverb: 0.0,
            start_offset: 0,
            delay_frames: 0,
            gate_frames: 0,
            attack_seconds: 0.0,
            release_seconds: 0.0,
            vibrato: 0.0,
            autopan: 0.0,
            ducks_bass: false,
            ducked: false,
        },
        frames_played: 0,
        index: 0,
        fraction: 0.0,
        step: 0.0,
        envelope: 0.0,
        attack_step: 0.0,
        release_factor: 0.0,
    };

    fn start(note: Note, bank: &Bank) -> Voice {
        let sample = bank.get(note.instrument);
        Voice {
            active: true,
            note,
            frames_played: 0,
            index: note.start_offset,
            fraction: 0.0,
            step: sample.rate / SAMPLE_RATE * 2f32.powf((note.pitch - sample.root_pitch) / 12.0),
            envelope: 0.0,
            attack_step: 1.0 / (note.attack_seconds * SAMPLE_RATE).max(1.0),
            release_factor: (-4.0 / (note.release_seconds * SAMPLE_RATE)).exp(),
        }
    }

    fn is_ducking_bass(&self) -> bool {
        self.active && self.note.ducks_bass && (1..DUCK_HOLD_FRAMES).contains(&self.frames_played)
    }

    fn steal_priority(&self) -> f32 {
        match self {
            v if !v.active => -1.0,
            v if v.note.delay_frames > 0 || v.envelope == 0.0 => v.note.volume,
            v if v.note.gate_frames > 0 => 1.0 + v.note.volume,
            v => v.envelope * v.note.volume,
        }
    }

    fn add_to(&mut self, mix: &mut Mix, bank: &Bank, kernel: &[[f32; 4]], vibrato: f32, autopan: f32, ducked_gain: f32) {
        if self.note.delay_frames > 0 {
            self.note.delay_frames -= 1;
            return;
        }
        self.frames_played += 1;
        self.advance_envelope();
        if !self.active {
            return;
        }

        let sample = bank.get(self.note.instrument);
        let weights = &kernel[(self.fraction * INTERPOLATION_PHASES as f32) as usize % INTERPOLATION_PHASES];
        let window = &sample.data[self.index..self.index + 4];
        let value: f32 = window.iter().zip(weights).map(|(s, w)| s * w).sum();

        let duck = if self.note.ducked { ducked_gain } else { 1.0 };
        let level = value * self.envelope * self.note.volume * duck;
        let pan = self.note.pan + autopan * self.note.autopan;
        let (left, right) = (level * (1.0 - pan.max(0.0)), level * (1.0 + pan.min(0.0)));
        mix.dry[0] += left;
        mix.dry[1] += right;
        mix.send[0] += left * self.note.reverb;
        mix.send[1] += right * self.note.reverb;

        self.fraction += self.step * (1.0 + vibrato * self.note.vibrato);
        self.index += self.fraction as usize;
        self.fraction = self.fraction.fract();
        if self.index >= sample.end() {
            match sample.loop_length {
                Some(length) => self.index -= length,
                None => self.active = false,
            }
        }
    }

    fn advance_envelope(&mut self) {
        if self.note.gate_frames > 0 {
            self.note.gate_frames -= 1;
            self.envelope = (self.envelope + self.attack_step).min(1.0);
        } else {
            self.envelope *= self.release_factor;
            self.active = self.envelope > 0.0005;
        }
    }
}

fn gaussian_kernel() -> [[f32; 4]; INTERPOLATION_PHASES] {
    std::array::from_fn(|phase| {
        let fraction = phase as f32 / INTERPOLATION_PHASES as f32;
        let raw: [f32; 4] = std::array::from_fn(|tap| {
            let distance = tap as f32 - 1.0 - fraction;
            (-distance * distance / (2.0 * GAUSSIAN_SIGMA * GAUSSIAN_SIGMA)).exp()
        });
        let sum: f32 = raw.iter().sum();
        raw.map(|w| w / sum)
    })
}
