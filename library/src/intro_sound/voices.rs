use std::f32::consts::{PI, TAU};

const PLAYERS_PER_NOTE: usize = 4;
const PLAYER_DETUNE: [f32; PLAYERS_PER_NOTE] = [-0.0042, -0.0013, 0.0017, 0.0038];
const FRAMES_PER_SWAY_UPDATE: u32 = 32;
const VIBRATO_DEPTH: f32 = 0.0045;
const BOW_NOISE: f32 = 0.05;
const STRING_BRIGHTNESS: f32 = 1700.0;
const BELL_PARTIALS: [(f32, f32, f32); 5] = [
    (1.0, 1.0, 1.0),
    (1.0075, 0.8, 1.1),
    (0.5, 0.12, 1.4),
    (2.66, 0.3, 2.2),
    (3.63, 0.08, 3.5),
];

pub struct StringSection {
    players: Vec<Player>,
    softened: [[f32; 2]; 2],
    softness: f32,
    noise: Noise,
    frames_until_sway: u32,
}

struct Player {
    phase: f32,
    step: f32,
    level: f32,
    swayed_step: f32,
    swayed_level: f32,
    sway_speed: f32,
    vibrato_speed: f32,
    channel: usize,
}

impl StringSection {
    pub fn new(chord: &[f32], sample_rate: f32) -> Self {
        let players = chord
            .iter()
            .enumerate()
            .flat_map(|(voice, note)| {
                PLAYER_DETUNE
                    .iter()
                    .enumerate()
                    .map(move |(seat, detune)| Player {
                        phase: (voice * 7 + seat * 3) as f32 * 0.137 % 1.0,
                        step: note * (1.0 + detune) / sample_rate,
                        level: 0.05 * (110.0 / note).powf(0.35),
                        swayed_step: 0.0,
                        swayed_level: 0.0,
                        vibrato_speed: 3.7 + 0.43 * ((voice * 5 + seat * 2) % 7) as f32,
                        sway_speed: 0.31 + 0.07 * ((voice * 3 + seat) % 5) as f32,
                        channel: seat % 2,
                    })
            })
            .collect();
        Self {
            players,
            softened: [[0.0; 2]; 2],
            noise: Noise::new(),
            frames_until_sway: 0,
            softness: 1.0 - (-TAU * STRING_BRIGHTNESS / sample_rate).exp(),
        }
    }

    pub fn next_frame(&mut self, seconds: f32) -> [f32; 2] {
        if self.frames_until_sway == 0 {
            self.frames_until_sway = FRAMES_PER_SWAY_UPDATE;
            for player in &mut self.players {
                player.sway(seconds);
            }
        }
        self.frames_until_sway -= 1;

        let mut bowed = [self.noise.next(), self.noise.next()].map(|noise| noise * BOW_NOISE);
        for player in &mut self.players {
            player.phase = (player.phase + player.swayed_step).fract();
            bowed[player.channel] += (player.phase * 2.0 - 1.0) * player.swayed_level;
        }
        for (state, input) in self.softened.iter_mut().zip(bowed) {
            state[0] += (input - state[0]) * self.softness;
            state[1] += (state[0] - state[1]) * self.softness;
        }
        self.softened.map(|[_, softened]| softened)
    }
}

impl Player {
    fn sway(&mut self, seconds: f32) {
        let drift = 0.6 * tone(self.vibrato_speed, seconds) + 0.4 * tone(self.sway_speed, seconds);
        self.swayed_step = self.step * (1.0 + VIBRATO_DEPTH * drift);
        self.swayed_level = self.level * (0.7 + 0.3 * tone(self.sway_speed * 1.7, seconds));
    }
}

pub struct Bell {
    pub struck_at: f32,
    pub note: f32,
    pub level: f32,
    pub decay: f32,
    pub pan: f32,
}

impl Bell {
    pub fn at(&self, seconds: f32) -> [f32; 2] {
        let since = seconds - self.struck_at;
        if since < 0.0 || since * self.decay > 8.0 {
            return [0.0; 2];
        }
        let attack = (since * 400.0).min(1.0);
        let ringing: f32 = BELL_PARTIALS
            .iter()
            .map(|(ratio, level, speed)| {
                tone(self.note * ratio, since) * level * (-since * self.decay * speed).exp()
            })
            .sum();
        [1.0 - self.pan, 1.0 + self.pan].map(|side| ringing * attack * self.level * side)
    }
}

pub struct Glide {
    start: f32,
    phase: f32,
    sample_rate: f32,
}

impl Glide {
    const LENGTH: f32 = 1.4;
    const HIGHEST: f32 = 1320.0;
    const LOWEST: f32 = 520.0;

    pub fn new(start: f32, sample_rate: f32) -> Self {
        Self {
            start,
            phase: 0.0,
            sample_rate,
        }
    }

    pub fn next_frame(&mut self, seconds: f32) -> [f32; 2] {
        let position = (seconds - self.start) / Self::LENGTH;
        if !(0.0..1.0).contains(&position) {
            return [0.0; 2];
        }
        let vibrato = 1.0 + 0.02 * tone(6.2, seconds);
        let pitch = Self::HIGHEST * (Self::LOWEST / Self::HIGHEST).powf(position) * vibrato;
        self.phase = (self.phase + pitch / self.sample_rate).fract();
        let reed = turn(self.phase) + 0.2 * turn(self.phase * 2.0) + 0.07 * turn(self.phase * 3.0);
        let level = 0.02 * (position * PI).sin().powf(0.7);
        [
            reed * level * (1.3 - position),
            reed * level * (0.3 + position),
        ]
    }
}

pub struct Swoosh {
    start: f32,
    length: f32,
    sample_rate: f32,
    noise: Noise,
    low: f32,
    band: f32,
}

impl Swoosh {
    pub fn new(start: f32, length: f32, sample_rate: f32) -> Self {
        Self {
            start,
            length,
            sample_rate,
            noise: Noise::new(),
            low: 0.0,
            band: 0.0,
        }
    }

    pub fn next_frame(&mut self, seconds: f32) -> [f32; 2] {
        let position = (seconds - self.start) / self.length;
        if !(0.0..1.05).contains(&position) {
            return [0.0; 2];
        }
        let centre = 700.0 * 4.5f32.powf(position);
        let tuning = 2.0 * (PI * centre / self.sample_rate).sin();
        self.low += tuning * self.band;
        let high = self.noise.next() - self.low - 0.9 * self.band;
        self.band += tuning * high;
        let release = ((1.05 - position) / 0.05).min(1.0);
        let level = 0.11 * position.min(1.0).powi(3) * release;
        [
            self.band * level * (1.2 - position),
            self.band * level * (0.2 + position),
        ]
    }
}

pub struct Mew {
    start: f32,
    phase: f32,
    sample_rate: f32,
}

impl Mew {
    const LENGTH: f32 = 0.45;

    pub fn new(start: f32, sample_rate: f32) -> Self {
        Self {
            start,
            phase: 0.0,
            sample_rate,
        }
    }

    pub fn next_sample(&mut self, seconds: f32) -> f32 {
        let position = (seconds - self.start) / Self::LENGTH;
        if !(0.0..1.0).contains(&position) {
            return 0.0;
        }
        let arch = (position * PI).sin();
        self.phase = (self.phase + (620.0 + 260.0 * arch) / self.sample_rate).fract();
        let openness = arch * arch * 0.6;
        let voice = turn(self.phase)
            + openness * turn(self.phase * 2.0)
            + openness * 0.5 * turn(self.phase * 3.0);
        voice * arch * arch * 0.045
    }
}

struct Noise(u32);

impl Noise {
    fn new() -> Self {
        Self(0x9e37_79b9)
    }

    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

pub fn boom(since: f32, note: f32) -> f32 {
    if since < 0.0 {
        return 0.0;
    }
    let attack = (since / 0.03).min(1.0);
    let settling = 0.05 * (1.0 - (-since * 12.0).exp());
    let turns = note * (since + settling);
    let deep = turn(turns) * (-since * 0.3).exp();
    let octave = turn(turns * 2.0) * (-since * 0.5).exp();
    attack * (deep * 0.27 + octave * 0.33)
}

pub fn tone(frequency: f32, seconds: f32) -> f32 {
    turn(frequency * seconds)
}

fn turn(turns: f32) -> f32 {
    (turns.fract() * TAU).sin()
}
