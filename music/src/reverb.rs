const HALL: Preset = Preset {
    buffer_bytes: 0xADE0,
    registers: [
        0x01A5, 0x0139, 0x6000, 0x5000, 0x4C00, 0xB800, 0xBC00, 0xC000,
        0x6000, 0x5C00, 0x15BA, 0x11BB, 0x14C2, 0x10BD, 0x11BC, 0x0DC1,
        0x11C0, 0x0DC3, 0x0DC0, 0x09C1, 0x0BC4, 0x07C1, 0x0A00, 0x06CD,
        0x09C2, 0x05C1, 0x05C0, 0x041A, 0x0274, 0x013A, 0x8000, 0x8000,
    ],
};
const WET_GAIN: f32 = 0.55;
const FILTER_TAPS: usize = 39;
const HISTORY: usize = 64;

pub struct Reverb {
    memory: Vec<f32>,
    head: usize,
    volumes: Volumes,
    channels: [ChannelTaps; 2],
    all_pass_offsets: [usize; 2],
    resampler: [f32; FILTER_TAPS],
    input: [[f32; HISTORY]; 2],
    output: [[f32; HISTORY]; 2],
    clock: usize,
}

struct Preset {
    buffer_bytes: usize,
    registers: [u16; 32],
}

struct Volumes {
    reflection_filter: f32,
    combs: [f32; 4],
    wall: f32,
    all_pass: [f32; 2],
}

struct ChannelTaps {
    same: usize,
    same_source: usize,
    cross: usize,
    cross_source: usize,
    combs: [usize; 4],
    all_pass: [usize; 2],
}

impl Reverb {
    pub fn new() -> Self {
        let r = &HALL.registers;
        let volume = |i: usize| r[i] as i16 as f32 / 32_768.0;
        let address = |i: usize| r[i] as usize * 4;
        let taps = |side: usize| ChannelTaps {
            same: address(10 + side),
            same_source: address(16 + side),
            cross: address(18 + side),
            cross_source: address(25 - side),
            combs: [address(12 + side), address(14 + side), address(20 + side), address(22 + side)],
            all_pass: [address(26 + side), address(28 + side)],
        };
        Reverb {
            memory: vec![0.0; HALL.buffer_bytes / 2],
            head: 0,
            volumes: Volumes {
                reflection_filter: volume(2),
                combs: [volume(3), volume(4), volume(5), volume(6)],
                wall: volume(7),
                all_pass: [volume(8), volume(9)],
            },
            channels: [taps(0), taps(1)],
            all_pass_offsets: [address(0), address(1)],
            resampler: half_band_filter(),
            input: [[0.0; HISTORY]; 2],
            output: [[0.0; HISTORY]; 2],
            clock: 0,
        }
    }

    pub fn process(&mut self, send: [f32; 2]) -> [f32; 2] {
        self.clock = (self.clock + 1) % HISTORY;
        let runs_core = self.clock % 2 == 0;
        for side in 0..2 {
            self.input[side][self.clock] = send[side];
            self.output[side][self.clock] = 0.0;
        }
        if runs_core {
            let halved = [self.filtered(&self.input[0]), self.filtered(&self.input[1])];
            for side in 0..2 {
                self.output[side][self.clock] = self.core(side, halved[side]);
            }
            self.head = (self.head + 1) % self.memory.len();
        }
        [0, 1].map(|side| self.filtered(&self.output[side]) * 2.0 * WET_GAIN)
    }

    fn core(&mut self, side: usize, input: f32) -> f32 {
        let taps = &self.channels[side];
        let (same, same_source, cross, cross_source) = (taps.same, taps.same_source, taps.cross, taps.cross_source);
        let (combs, all_pass) = (taps.combs, taps.all_pass);

        self.reflect(input, same, same_source);
        self.reflect(input, cross, cross_source);

        let mut out: f32 = (0..4).map(|i| self.volumes.combs[i] * self.read(combs[i])).sum();
        for i in 0..2 {
            let gain = self.volumes.all_pass[i];
            let delayed = self.read(all_pass[i] - self.all_pass_offsets[i]);
            let stored = out - gain * delayed;
            self.write(all_pass[i], stored);
            out = stored * gain + delayed;
        }
        out
    }

    fn reflect(&mut self, input: f32, target: usize, source: usize) {
        let previous = self.read(target - 1);
        let incoming = input + self.read(source) * self.volumes.wall;
        self.write(target, (incoming - previous) * self.volumes.reflection_filter + previous);
    }

    fn read(&self, offset: usize) -> f32 {
        self.memory[(self.head + offset) % self.memory.len()]
    }

    fn write(&mut self, offset: usize, value: f32) {
        let index = (self.head + offset) % self.memory.len();
        self.memory[index] = if value.abs() < 1e-15 { 0.0 } else { value.clamp(-1.0, 1.0) };
    }

    fn filtered(&self, history: &[f32; HISTORY]) -> f32 {
        let at = |tap: usize| history[(self.clock + HISTORY - tap) % HISTORY];
        let center = FILTER_TAPS / 2;
        let sides: f32 = (0..FILTER_TAPS).step_by(2).map(|tap| self.resampler[tap] * at(tap)).sum();
        sides + self.resampler[center] * at(center)
    }
}

fn half_band_filter() -> [f32; FILTER_TAPS] {
    const EVEN_TAPS: [i32; 10] = [-0x1, 0x2, -0xA, 0x23, -0x67, 0x10A, -0x268, 0x534, -0xB90, 0x2806];
    let mut filter = [0.0; FILTER_TAPS];
    for (i, coefficient) in EVEN_TAPS.iter().enumerate() {
        filter[i * 2] = *coefficient as f32 / 32_768.0;
        filter[FILTER_TAPS - 1 - i * 2] = filter[i * 2];
    }
    filter[FILTER_TAPS / 2] = 0.5;
    filter
}
