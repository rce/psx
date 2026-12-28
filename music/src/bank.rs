use crate::rng::Rng;
use std::f32::consts::TAU;

pub const BREAK_SLICES: usize = 16;
pub const BREAK_BPM: f32 = 138.0;

const DRUM_RATE: f32 = 22_050.0;
const TONE_RATE: f32 = 22_050.0;
const LOFI_RATE: f32 = 11_025.0;
const ADPCM_BLOCK: usize = 28;
const ADPCM_FILTERS: [(i32, i32); 5] = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Instrument {
    BreakA,
    BreakB,
    Kick,
    Snare,
    Rim,
    Hat,
    OpenHat,
    Crash,
    Sub,
    Reese,
    Rhodes,
    Pad,
    Lead,
    Rain,
}

const INSTRUMENTS: [Instrument; 14] = [
    Instrument::BreakA,
    Instrument::BreakB,
    Instrument::Kick,
    Instrument::Snare,
    Instrument::Rim,
    Instrument::Hat,
    Instrument::OpenHat,
    Instrument::Crash,
    Instrument::Sub,
    Instrument::Reese,
    Instrument::Rhodes,
    Instrument::Pad,
    Instrument::Lead,
    Instrument::Rain,
];

pub struct Bank {
    samples: Vec<Sample>,
}

impl Bank {
    pub fn synthesize() -> Self {
        let mut rng = Rng::new(0xCA7);
        Bank { samples: INSTRUMENTS.iter().map(|&i| synthesize(i, &mut rng)).collect() }
    }

    pub fn get(&self, instrument: Instrument) -> &Sample {
        &self.samples[instrument as usize]
    }

    pub fn break_slice_offset(&self, instrument: Instrument, slice: usize) -> usize {
        self.get(instrument).end() * slice / BREAK_SLICES
    }

    pub fn break_slice_has_kick(&self, instrument: Instrument, slice: usize) -> bool {
        let slices: &[usize] = if instrument == Instrument::BreakA { &[0, 1, 5, 8, 9, 13] } else { &[0, 1, 4, 5, 8, 11, 13] };
        slices.contains(&slice)
    }
}

pub struct Sample {
    pub data: Vec<f32>,
    pub rate: f32,
    pub root_pitch: f32,
    pub loop_length: Option<usize>,
}

impl Sample {
    const INTERPOLATION_PADDING: usize = 4;

    fn one_shot(mut wave: Vec<f32>, rate: f32, peak: f32) -> Self {
        normalize(&mut wave, peak);
        let mut data = adpcm_round_trip(&wave);
        data.extend([0.0; Self::INTERPOLATION_PADDING]);
        Sample { data, rate, root_pitch: 60.0, loop_length: None }
    }

    fn looped(mut wave: Vec<f32>, rate: f32, root_pitch: f32) -> Self {
        normalize(&mut wave, 0.9);
        let length = wave.len();
        let mut data = adpcm_round_trip(&wave);
        for i in 0..Self::INTERPOLATION_PADDING {
            data.push(data[i]);
        }
        Sample { data, rate, root_pitch, loop_length: Some(length) }
    }

    pub fn end(&self) -> usize {
        self.data.len() - Self::INTERPOLATION_PADDING
    }
}

fn synthesize(instrument: Instrument, rng: &mut Rng) -> Sample {
    match instrument {
        Instrument::BreakA => Sample::one_shot(tumbling_break(rng), DRUM_RATE, 0.95),
        Instrument::BreakB => Sample::one_shot(rolling_break(rng), DRUM_RATE, 0.95),
        Instrument::Kick => Sample::one_shot(kick(52.0, 0.28), DRUM_RATE, 0.95),
        Instrument::Snare => Sample::one_shot(snare(rng, 205.0, 0.22), DRUM_RATE, 0.9),
        Instrument::Rim => Sample::one_shot(rim(), DRUM_RATE, 0.8),
        Instrument::Hat => Sample::one_shot(metal(rng, 0.05, 0.015), DRUM_RATE, 0.7),
        Instrument::OpenHat => Sample::one_shot(metal(rng, 0.3, 0.09), DRUM_RATE, 0.7),
        Instrument::Crash => Sample::one_shot(metal(rng, 1.8, 0.5), DRUM_RATE, 0.7),
        Instrument::Sub => Sample::looped(harmonic_loop(rng, 4.0, 36.0, &[1.0, 0.22, 0.10], &[0.0]), LOFI_RATE, 36.0),
        Instrument::Reese => {
            let saw: [f32; 14] = std::array::from_fn(|h| 1.0 / (h + 1) as f32 * (-(h as f32) / 7.0).exp());
            Sample::looped(harmonic_loop(rng, 4.0, 36.0, &saw, &[-11.0, 10.0]), LOFI_RATE, 36.0)
        }
        Instrument::Rhodes => Sample::one_shot(rhodes(), TONE_RATE, 0.9),
        Instrument::Pad => {
            let soft_saw: [f32; 9] = std::array::from_fn(|h| 1.0 / (h + 1) as f32 * (-(h as f32) / 3.5).exp());
            Sample::looped(harmonic_loop(rng, 2.5, 60.0, &soft_saw, &[-9.0, 0.0, 8.0]), LOFI_RATE, 60.0)
        }
        Instrument::Lead => {
            Sample::looped(harmonic_loop(rng, 0.8, 72.0, &[1.0, 0.30, 0.16, 0.05], &[-3.0, 3.0]), TONE_RATE, 72.0)
        }
        Instrument::Rain => Sample::looped(rain(rng), LOFI_RATE, 60.0),
    }
}

#[derive(Clone, Copy)]
enum Hit {
    Kick,
    Snare,
    Ghost,
    Hat,
    Ride,
}

fn tumbling_break(rng: &mut Rng) -> Vec<f32> {
    use Hit::*;
    let pattern = [
        (0, Kick, 1.0), (0, Ride, 0.7), (2, Kick, 0.85), (2, Ride, 0.5), (4, Snare, 1.0), (4, Ride, 0.6),
        (6, Ride, 0.5), (7, Ghost, 0.45), (8, Ride, 0.7), (9, Ghost, 0.4), (10, Kick, 0.95), (10, Ride, 0.5),
        (11, Kick, 0.6), (12, Snare, 0.95), (12, Ride, 0.6), (14, Ride, 0.5), (15, Ghost, 0.5),
        (16, Kick, 1.0), (16, Ride, 0.7), (18, Kick, 0.8), (18, Ride, 0.5), (20, Snare, 1.0), (20, Ride, 0.6),
        (22, Ride, 0.55), (23, Ghost, 0.5), (24, Ride, 0.7), (25, Ghost, 0.45), (26, Kick, 1.0), (26, Ride, 0.5),
        (28, Ride, 0.8), (29, Ghost, 0.35), (30, Snare, 0.9), (31, Ghost, 0.35),
    ];
    recorded_break(rng, &pattern, 0.10)
}

fn rolling_break(rng: &mut Rng) -> Vec<f32> {
    use Hit::*;
    let pattern = [
        (0, Kick, 1.0), (0, Hat, 0.7), (1, Hat, 0.3), (2, Hat, 0.6), (3, Kick, 0.6), (4, Snare, 1.0), (4, Hat, 0.5),
        (6, Hat, 0.7), (7, Ghost, 0.4), (8, Hat, 0.6), (9, Kick, 0.6), (10, Kick, 0.9), (10, Hat, 0.6),
        (12, Snare, 1.0), (13, Ghost, 0.3), (14, Hat, 0.8), (15, Ghost, 0.35),
        (16, Kick, 1.0), (16, Hat, 0.7), (18, Hat, 0.6), (19, Ghost, 0.4), (20, Snare, 1.0), (20, Hat, 0.5),
        (22, Kick, 0.7), (22, Hat, 0.7), (23, Ghost, 0.35), (24, Hat, 0.6), (25, Ghost, 0.45), (26, Kick, 0.95),
        (26, Hat, 0.6), (28, Snare, 1.0), (28, Hat, 0.5), (30, Hat, 0.8), (31, Ghost, 0.5),
    ];
    recorded_break(rng, &pattern, 0.16)
}

fn recorded_break(rng: &mut Rng, pattern: &[(usize, Hit, f32)], swing: f32) -> Vec<f32> {
    let step = 60.0 / BREAK_BPM / 4.0 * DRUM_RATE;
    let mut tape = vec![0.0f32; (step * 32.0) as usize];
    for &(position, hit, accent) in pattern {
        let tuning = rng.unit();
        let wave = match hit {
            Hit::Kick => kick(62.0 + tuning * 4.0, 0.2),
            Hit::Snare => snare(rng, 190.0 + tuning * 8.0, 0.2),
            Hit::Ghost => snare(rng, 215.0 + tuning * 15.0, 0.07),
            Hit::Hat => metal(rng, 0.07, 0.02),
            Hit::Ride => metal(rng, 0.25, 0.07),
        };
        let level = accent * (0.9 + rng.unit() * 0.2)
            * match hit {
                Hit::Kick => 1.0,
                Hit::Snare => 0.95,
                Hit::Ghost => 0.6,
                Hit::Hat => 0.42,
                Hit::Ride => 0.34,
            };
        let late = if position % 2 == 1 { swing } else { 0.0 };
        let start = ((position as f32 + late) * step) as usize;
        mix_wrapped(&mut tape, &wave, start, level);
    }
    add_drum_room(&mut tape);
    tape.iter_mut().for_each(|x| *x = (*x * 1.9).tanh());
    tape
}

fn add_drum_room(tape: &mut [f32]) {
    const REFLECTIONS: [(f32, f32); 7] =
        [(0.007, 0.26), (0.013, -0.21), (0.019, 0.18), (0.029, 0.14), (0.041, -0.11), (0.057, 0.08), (0.073, 0.05)];
    let dry = tape.to_vec();
    for (seconds, gain) in REFLECTIONS {
        mix_wrapped(tape, &dry, (seconds * DRUM_RATE) as usize, gain);
    }
}

fn kick(hz: f32, decay: f32) -> Vec<f32> {
    let mut phase = 0.0;
    seconds(DRUM_RATE, decay * 1.8)
        .map(|t| {
            phase += (hz + 210.0 * (-t / 0.018).exp()) / DRUM_RATE;
            let body = (phase * TAU).sin() * (-t / (decay * 0.55)).exp();
            let click = (t * 2_400.0 * TAU).sin() * (-t / 0.0025).exp() * 0.35;
            (body * 1.6).tanh() + click
        })
        .collect()
}

fn snare(rng: &mut Rng, hz: f32, decay: f32) -> Vec<f32> {
    let mut previous = 0.0;
    let mut smooth = 0.0;
    seconds(DRUM_RATE, decay * 1.7)
        .map(|t| {
            let bend = 1.0 + 0.35 * (-t / 0.012).exp();
            let shell = (t * hz * bend * TAU).sin() * 0.75 + (t * hz * 1.72 * TAU).sin() * 0.4;
            let noise = rng.bipolar();
            let bright = noise - previous * 0.75;
            previous = noise;
            smooth += (bright - smooth) * 0.7;
            shell * (-t / (decay * 0.28)).exp() + smooth * 0.85 * (-t / (decay * 0.42)).exp()
        })
        .collect()
}

fn rim() -> Vec<f32> {
    seconds(DRUM_RATE, 0.06)
        .map(|t| ((t * 1_720.0 * TAU).sin() + 0.6 * (t * 480.0 * TAU).sin()) * (-t / 0.011).exp())
        .collect()
}

fn metal(rng: &mut Rng, length: f32, decay: f32) -> Vec<f32> {
    const PARTIALS: [f32; 6] = [3_170.0, 4_130.0, 5_390.0, 6_270.0, 7_410.0, 8_730.0];
    let mut previous = 0.0;
    seconds(DRUM_RATE, length)
        .map(|t| {
            let ring: f32 = PARTIALS.iter().map(|hz| (t * hz * TAU).sin().signum()).sum::<f32>() / 6.0;
            let raw = ring * 0.6 + rng.bipolar() * 0.6;
            let bright = raw - previous;
            previous = raw;
            bright * (-t / decay).exp() * (t / 0.0008).min(1.0)
        })
        .collect()
}

fn rhodes() -> Vec<f32> {
    let hz = pitch_to_hz(60.0);
    seconds(TONE_RATE, 2.6)
        .map(|t| {
            let bark = 1.5 * (-t / 0.35).exp() + 0.25;
            let body = (t * hz * TAU + bark * (t * hz * TAU).sin()).sin() * (-t / 0.85).exp();
            let tine = (t * hz * 7.0 * TAU).sin() * (-t / 0.07).exp() * 0.16;
            (body + tine) * (t / 0.002).min(1.0) * ((2.6 - t) / 0.2).min(1.0)
        })
        .collect()
}

fn rain(rng: &mut Rng) -> Vec<f32> {
    let mut smooth = 0.0;
    let mut droplet = 0.0;
    seconds(LOFI_RATE, 3.0)
        .map(|_| {
            if rng.chance(0.0015) {
                droplet = 0.5 + rng.unit();
            }
            droplet *= 0.96;
            smooth += (rng.bipolar() - smooth) * 0.35;
            smooth * 0.5 + rng.bipolar() * droplet * 0.6
        })
        .collect()
}

fn harmonic_loop(rng: &mut Rng, length: f32, root: f32, harmonics: &[f32], detune_cents: &[f32]) -> Vec<f32> {
    let rate = if root >= 72.0 { TONE_RATE } else { LOFI_RATE };
    let hz = pitch_to_hz(root);
    let whole_cycles = (length * hz).round();
    let frames = whole_blocks((whole_cycles / hz * rate) as usize);
    let mut wave = vec![0.0f32; frames];
    let cycles_per_loop = hz * frames as f32 / rate;
    for (h, amplitude) in harmonics.iter().enumerate() {
        for cents in detune_cents {
            let ratio = (h + 1) as f32 * 2f32.powf(cents / 1200.0);
            let cycles = (cycles_per_loop * ratio).round();
            let phase = if detune_cents.len() > 1 { rng.unit() * TAU } else { 0.0 };
            for (i, x) in wave.iter_mut().enumerate() {
                *x += amplitude * ((i as f64 * cycles as f64 / frames as f64).fract() as f32 * TAU + phase).sin();
            }
        }
    }
    wave
}

fn adpcm_round_trip(wave: &[f32]) -> Vec<f32> {
    let mut decoded = Vec::with_capacity(wave.len());
    let mut history = (0i32, 0i32);
    for block in wave.chunks(ADPCM_BLOCK) {
        let pcm: Vec<i32> = block.iter().map(|x| (x * 32_767.0) as i32).collect();
        let (filter, peak) = ADPCM_FILTERS
            .iter()
            .map(|&filter| (filter, peak_residual(&pcm, filter, history)))
            .min_by_key(|&(_, peak)| peak)
            .unwrap();
        let quantum_bits = (0..12).find(|bits| peak <= 7 << bits).unwrap_or(12);
        for target in pcm {
            let predicted = predict(filter, history);
            let half = (1 << quantum_bits) >> 1;
            let nibble = ((target - predicted + half) >> quantum_bits).clamp(-8, 7);
            let value = (predicted + (nibble << quantum_bits)).clamp(-32_768, 32_767);
            history = (value, history.0);
            decoded.push(value as f32 / 32_768.0);
        }
    }
    decoded
}

fn peak_residual(pcm: &[i32], filter: (i32, i32), mut history: (i32, i32)) -> i32 {
    let mut peak = 0;
    for &x in pcm {
        peak = peak.max((x - predict(filter, history)).abs());
        history = (x, history.0);
    }
    peak
}

fn predict(filter: (i32, i32), history: (i32, i32)) -> i32 {
    (history.0 * filter.0 + history.1 * filter.1 + 32) >> 6
}

fn whole_blocks(frames: usize) -> usize {
    frames.div_ceil(ADPCM_BLOCK) * ADPCM_BLOCK
}

fn mix_wrapped(target: &mut [f32], wave: &[f32], start: usize, gain: f32) {
    let length = target.len();
    for (i, x) in wave.iter().enumerate() {
        target[(start + i) % length] += x * gain;
    }
}

fn normalize(wave: &mut [f32], peak: f32) {
    let loudest = wave.iter().fold(1e-6f32, |max, x| max.max(x.abs()));
    wave.iter_mut().for_each(|x| *x *= peak / loudest);
}

fn seconds(rate: f32, length: f32) -> impl Iterator<Item = f32> {
    (0..(rate * length) as usize).map(move |i| i as f32 / rate)
}

fn pitch_to_hz(pitch: f32) -> f32 {
    440.0 * 2f32.powf((pitch - 69.0) / 12.0)
}
