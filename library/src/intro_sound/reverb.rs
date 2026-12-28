const LINE_SECONDS: [f32; 6] = [0.0437, 0.0531, 0.0617, 0.0719, 0.0833, 0.0971];
const TAIL_SECONDS: f32 = 4.5;
const DAMPING: f32 = 0.22;

pub struct Reverb {
    lines: [DelayLine; 6],
}

struct DelayLine {
    buffer: Vec<f32>,
    position: usize,
    feedback: f32,
    damped: f32,
}

impl Reverb {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            lines: LINE_SECONDS.map(|seconds| DelayLine {
                buffer: vec![0.0; (seconds * sample_rate) as usize],
                position: 0,
                feedback: 0.001f32.powf(seconds / TAIL_SECONDS),
                damped: 0.0,
            }),
        }
    }

    pub fn next_frame(&mut self, input: [f32; 2]) -> [f32; 2] {
        let echoes = self.lines.each_mut().map(DelayLine::read);
        let shared = echoes.iter().sum::<f32>() / 3.0;
        for (index, line) in self.lines.iter_mut().enumerate() {
            line.write(input[index % 2] + echoes[index] - shared);
        }
        [
            (echoes[0] + echoes[2] - echoes[4]) * 0.5,
            (echoes[1] + echoes[3] - echoes[5]) * 0.5,
        ]
    }
}

impl DelayLine {
    fn read(&mut self) -> f32 {
        let echo = self.buffer[self.position] * self.feedback;
        self.damped = echo + (self.damped - echo) * DAMPING;
        self.damped
    }

    fn write(&mut self, sample: f32) {
        self.buffer[self.position] = sample;
        self.position = (self.position + 1) % self.buffer.len();
    }
}
