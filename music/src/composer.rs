use crate::bank::{Bank, Instrument, BREAK_BPM, BREAK_SLICES};
use crate::filter::OPEN_CUTOFF_HZ;
use crate::rng::Rng;
use crate::spu::{Note, Spu};
use crate::SAMPLE_RATE;

const STEPS_PER_BAR: usize = 16;
const EIGHTHS_PER_BAR: usize = 8;
const PHRASE_BARS: usize = 4;
const MOTIF_STEPS: usize = 32;
const MOTIF_BARS: usize = MOTIF_STEPS / STEPS_PER_BAR;
const MOTIFS_PER_PHRASE: usize = 4;
const MELODY_SEED: u64 = 0x3E0;
const SNARE_SLICE: usize = 2;
const BASS_FILL_START: usize = 28;
const TONIC_DEGREE: i32 = 5;
const RESTING_DEGREES: &[i32] = &[TONIC_DEGREE, 6, 7, 8];
const MAX_DEGREES_PER_NOTE: i32 = 2;
const MINOR_PENTATONIC: [i32; 5] = [0, 3, 5, 7, 10];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Atmospheric,
    Smooth,
}

impl Style {
    pub fn name(self) -> &'static str {
        match self {
            Style::Atmospheric => "atmospheric",
            Style::Smooth => "smooth",
        }
    }
}

pub struct Composer {
    rng: Rng,
    melody_rng: Rng,
    track: Track,
    phrase: Phrase,
    step: usize,
}

impl Composer {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut melody_rng = Rng::new(seed ^ MELODY_SEED);
        let track = Track::compose(&mut rng, &mut melody_rng);
        let phrase = Phrase::compose(&mut melody_rng, &track);
        Composer { rng, melody_rng, track, phrase, step: 0 }
    }

    pub fn filter_cutoff(&self) -> f32 {
        let Some(now) = self.position_at(self.step) else {
            return OPEN_CUTOFF_HZ;
        };
        let (from, to) = now.section.filter_sweep;
        let steps_into_section = now.bar_in_section * STEPS_PER_BAR + now.step_in_bar;
        let progress = steps_into_section as f32 / (now.section.bars * STEPS_PER_BAR) as f32;
        from * (to / from).powf(progress)
    }

    pub fn play_step(&mut self, spu: &mut Spu, bank: &Bank) {
        if self.step == self.track_steps() {
            self.track = Track::compose(&mut self.rng, &mut self.melody_rng);
            self.step = 0;
        }
        let now = self.position_at(self.step).expect("track restarts at its end");
        if now.step_in_bar == 0 && now.bar_in_section == 0 && now.bar > 0 {
            self.track.vary_break(&mut self.rng);
        }
        if now.step_in_bar == 0 && now.bar_in_section % (MOTIFS_PER_PHRASE * MOTIF_BARS) == 0 {
            self.phrase = Phrase::compose(&mut self.melody_rng, &self.track);
        }

        self.play_ambience(now, spu, bank);
        self.play_pad(now, spu, bank);
        self.play_keys(now, spu, bank);
        self.play_bass(now, spu, bank);
        self.play_lead(now, spu, bank);
        if self.is_drop_fill(now) {
            self.play_drop_fill(now, spu, bank);
            self.step += 1;
            return;
        }
        match self.track.style {
            Style::Atmospheric => self.play_chopped_break(now, 0.62, spu, bank),
            Style::Smooth => {
                self.play_chopped_break(now, 0.26, spu, bank);
                self.play_drum_kit(now, spu, bank);
            }
        }
        self.step += 1;
    }

    pub fn style(&self) -> Style {
        self.track.style
    }

    pub fn bpm(&self) -> f32 {
        self.track.bpm
    }

    pub fn track_steps(&self) -> usize {
        self.track.sections.iter().map(|s| s.bars).sum::<usize>() * STEPS_PER_BAR
    }

    pub fn step_frames(&self) -> usize {
        (SAMPLE_RATE * 60.0 / self.track.bpm / 4.0) as usize
    }

    fn play_ambience(&mut self, now: Position, spu: &mut Spu, bank: &Bank) {
        if now.step_in_bar != 0 {
            return;
        }
        let starts_section = now.bar_in_section == 0;
        if starts_section && now.section.drums == Drums::Full {
            spu.play(
                Note { reverb: 0.5, pan: 0.2, release_seconds: 0.5, ..Note::new(Instrument::Crash, 60.0, 0.2, self.steps(16)) },
                bank,
            );
        }
        if starts_section && self.track.style == Style::Atmospheric && now.section.drums != Drums::Full {
            let gate = self.steps(now.section.bars * STEPS_PER_BAR);
            spu.play(
                Note { attack_seconds: 2.0, release_seconds: 3.0, autopan: 0.15, ..Note::new(Instrument::Rain, 60.0, 0.045, gate) },
                bank,
            );
        }
    }

    fn play_pad(&mut self, now: Position, spu: &mut Spu, bank: &Bank) {
        if !now.section.pad || !self.is_chord_change(now) {
            return;
        }
        let gate = self.steps(chord_bars(self.progression(now)) * STEPS_PER_BAR);
        let volume = match self.track.style {
            Style::Atmospheric => 0.125,
            Style::Smooth => 0.07,
        };
        let chord = self.chord(now);
        for (i, pitch) in voicing(self.track.key, chord, 55).into_iter().enumerate() {
            let pan = [-0.5, 0.3, -0.2, 0.5][i];
            spu.play(
                Note {
                    pan,
                    reverb: 0.6,
                    attack_seconds: 0.6,
                    release_seconds: 1.2,
                    vibrato: 0.0015,
                    ..Note::new(Instrument::Pad, pitch as f32, volume, gate)
                },
                bank,
            );
        }
    }

    fn play_keys(&mut self, now: Position, spu: &mut Spu, bank: &Bank) {
        if !now.section.keys {
            return;
        }
        let chord = self.chord(now);
        let pattern_step = now.step % MOTIF_STEPS;
        match self.track.style {
            Style::Atmospheric => {
                let arpeggio = self.phrase.arpeggios[now.motif_in_phrase()];
                if let Some(index) = arpeggio.rhythm.iter().position(|&s| s == pattern_step) {
                    let tone = chord.tones[(index * arpeggio.stride + arpeggio.first_tone) % 4];
                    let pitch = fold_into_octave(self.track.key + chord.root + tone, arpeggio.lowest_pitch) as f32;
                    self.play_with_echoes(now, Note { reverb: 0.5, autopan: 0.35, ..Note::new(Instrument::Rhodes, pitch, 0.21, self.steps(6)) }, spu, bank);
                }
            }
            Style::Smooth => {
                let Some(&(_, length)) = self.phrase.comping[now.motif_in_phrase()].iter().find(|&&(s, _)| s == pattern_step) else {
                    return;
                };
                let accent = 0.125 + self.rng.unit() * 0.03;
                for (i, pitch) in voicing(self.track.key, chord, 57).into_iter().enumerate() {
                    spu.play(
                        Note {
                            reverb: 0.3,
                            autopan: 0.4,
                            delay_frames: i * 180,
                            release_seconds: 0.18,
                            ..Note::new(Instrument::Rhodes, pitch as f32, accent, self.steps(length))
                        },
                        bank,
                    );
                }
            }
        }
    }

    fn play_bass(&mut self, now: Position, spu: &mut Spu, bank: &Bank) {
        if !now.section.bass {
            return;
        }
        let Some((pitch, length)) = self.bass_note(now) else {
            return;
        };
        let gate = self.steps(length) * 9 / 10;
        let note = Note { ducked: true, attack_seconds: 0.006, release_seconds: 0.07, ..Note::new(Instrument::Sub, pitch as f32, 0.31, gate) };
        spu.play(note, bank);
        if self.track.reese {
            spu.play(Note { instrument: Instrument::Reese, volume: 0.13, pan: 0.1, reverb: 0.1, ..note }, bank);
        }
    }

    fn bass_note(&self, now: Position) -> Option<(i32, usize)> {
        let step = now.step % MOTIF_STEPS;
        let root = self.bass_root(now);
        let ends_phrase = now.motif_in_phrase() == MOTIFS_PER_PHRASE - 1;
        if ends_phrase && step == BASS_FILL_START {
            return Some((root + 7, 2));
        }
        if ends_phrase && step == BASS_FILL_START + 2 {
            let next_root = self.position_at(now.step + 2).map_or(root, |next| self.bass_root(next));
            let approach = if self.track.style == Style::Smooth { -1 } else { 7 };
            return Some((next_root + approach, 2));
        }
        let pattern_end = if ends_phrase { BASS_FILL_START } else { MOTIF_STEPS };
        let bassline = self.phrase.basslines[now.motif_in_phrase()];
        let &(start, interval, length) = bassline.iter().find(|&&(start, _, _)| start == step && start < pattern_end)?;
        Some((root + interval, length.min(pattern_end - start)))
    }

    fn bass_root(&self, now: Position) -> i32 {
        fold_into_octave(self.track.key + self.chord(now).root, 29)
    }

    fn play_lead(&mut self, now: Position, spu: &mut Spu, bank: &Bank) {
        if !now.section.lead {
            return;
        }
        let motif = &self.phrase.motifs[now.motif_in_phrase()];
        let motif_step = now.step % MOTIF_STEPS;
        let Some(tone) = motif[motif_step] else {
            return;
        };
        let scale_pitch = self.track.key + pentatonic(tone.degree);
        let on_beat = now.step_in_bar % 4 == 0;
        let is_last = motif[motif_step + 1..].iter().all(Option::is_none);
        let is_peak = motif.iter().flatten().all(|note| note.degree <= tone.degree);
        let settled = if on_beat || is_last { nearest_chord_tone(scale_pitch, self.track.key, self.chord(now)) } else { scale_pitch };
        let volume = match self.track.style {
            Style::Atmospheric => 0.085,
            Style::Smooth => 0.115,
        } * match (is_peak, on_beat) {
            (true, _) => 1.2,
            (false, true) => 1.0,
            (false, false) => 0.75,
        };
        self.play_with_echoes(
            now,
            Note {
                pan: 0.15,
                reverb: 0.5,
                attack_seconds: 0.02,
                release_seconds: 0.2,
                vibrato: 0.004,
                ..Note::new(Instrument::Lead, settled as f32, volume, self.steps(tone.length))
            },
            spu,
            bank,
        );
    }

    fn play_chopped_break(&mut self, now: Position, volume: f32, spu: &mut Spu, bank: &Bank) {
        let volume = match now.section.drums {
            Drums::None => return,
            Drums::Light => volume * 0.5,
            Drums::Full => volume,
        };
        if now.step % 2 == 1 {
            return;
        }
        let full = now.section.drums == Drums::Full;
        let eighth = now.step_in_bar / 2;
        let chop = self.track.chops[now.bar % PHRASE_BARS][eighth];
        let pitch = 60.0 + self.break_transpose();
        let gate = self.steps(2) / chop.repeats;
        for repeat in 0..chop.repeats {
            let swell = if chop.repeats > 1 { 0.55 + 0.45 * (repeat + 1) as f32 / chop.repeats as f32 } else { 1.0 };
            spu.play(
                Note {
                    start_offset: bank.break_slice_offset(self.track.break_sample, chop.slice),
                    delay_frames: gate * repeat,
                    release_seconds: 0.006,
                    reverb: 0.10,
                    ducks_bass: full && bank.break_slice_has_kick(self.track.break_sample, chop.slice),
                    ..Note::new(self.track.break_sample, pitch + chop.transpose, volume * swell, gate)
                },
                bank,
            );
        }
    }

    fn is_drop_fill(&self, now: Position) -> bool {
        let section_end = now.step + STEPS_PER_BAR / 2;
        now.step_in_bar >= STEPS_PER_BAR / 2
            && now.section.drums != Drums::Full
            && now.bar_in_section + 1 == now.section.bars
            && self.position_at(section_end).is_some_and(|next| next.section.drums == Drums::Full)
    }

    fn play_drop_fill(&mut self, now: Position, spu: &mut Spu, bank: &Bank) {
        const HITS_PER_EIGHTH: [usize; 4] = [1, 2, 3, 4];
        if now.step % 2 == 1 {
            return;
        }
        let eighth = (now.step_in_bar - STEPS_PER_BAR / 2) / 2;
        let hits = HITS_PER_EIGHTH[eighth];
        let gate = self.steps(2) / hits;
        for hit in 0..hits {
            let progress = (eighth as f32 + hit as f32 / hits as f32) / HITS_PER_EIGHTH.len() as f32;
            let note = Note::new(self.track.break_sample, 60.0 + self.break_transpose(), 0.28 + 0.3 * progress, gate);
            spu.play(
                Note {
                    start_offset: bank.break_slice_offset(self.track.break_sample, SNARE_SLICE),
                    delay_frames: gate * hit,
                    release_seconds: 0.006,
                    reverb: 0.2,
                    ..note
                },
                bank,
            );
        }
    }

    fn break_transpose(&self) -> f32 {
        12.0 * (self.track.bpm / BREAK_BPM).log2()
    }

    fn play_drum_kit(&mut self, now: Position, spu: &mut Spu, bank: &Bank) {
        if now.section.drums == Drums::None {
            return;
        }
        let step = now.step % MOTIF_STEPS;
        let swing = if step % 2 == 1 { self.steps(1) / 7 } else { 0 };
        let ring_out = self.steps(6);
        let mut hit = |instrument, volume: f32, pan, reverb| {
            let note = Note::new(instrument, 60.0, volume, ring_out);
            spu.play(Note { pan, reverb, delay_frames: swing, ducks_bass: instrument == Instrument::Kick, ..note }, bank);
        };
        let full = now.section.drums == Drums::Full;
        if full && self.track.kicks.contains(&step) {
            hit(Instrument::Kick, 0.55, 0.0, 0.0);
        }
        if step % 16 == 4 || step % 16 == 12 {
            hit(if full { Instrument::Snare } else { Instrument::Rim }, 0.46, 0.0, 0.22);
        }
        if step % 8 == 6 {
            hit(Instrument::OpenHat, 0.24, 0.25, 0.1);
        } else if step % 2 == 0 {
            hit(Instrument::Hat, 0.34, 0.25, 0.05);
        } else if self.rng.chance(0.45) {
            hit(Instrument::Hat, 0.17, 0.25, 0.05);
        }
        if full && [7, 9, 15].contains(&(step % 16)) && self.rng.chance(0.3) {
            hit(Instrument::Rim, 0.13, -0.3, 0.3);
        }
    }

    fn play_with_echoes(&self, now: Position, note: Note, spu: &mut Spu, bank: &Bank) {
        for (echo, gain) in [1.0, 0.4, 0.17].into_iter().enumerate() {
            if echo > 0 && self.clashes_later(now.step + 3 * echo, note) {
                continue;
            }
            let pan = if echo % 2 == 1 { -0.6 } else { note.pan };
            spu.play(Note { volume: note.volume * gain, pan, delay_frames: self.steps(3 * echo), ..note }, bank);
        }
    }

    fn clashes_later(&self, start: usize, note: Note) -> bool {
        let end = start + note.gate_frames / self.step_frames() - 1;
        [start, end].into_iter().filter_map(|step| self.position_at(step)).any(|then| {
            let above_root = note.pitch as i32 - self.track.key - self.chord(then).root;
            self.chord(then).tones.iter().chain(&[0]).any(|tone| (above_root - tone).rem_euclid(12) == 1)
        })
    }

    fn position_at(&self, step: usize) -> Option<Position> {
        let bar = step / STEPS_PER_BAR;
        let mut section_start = 0;
        for &section in self.track.sections {
            if bar < section_start + section.bars {
                return Some(Position { step, step_in_bar: step % STEPS_PER_BAR, bar, bar_in_section: bar - section_start, section });
            }
            section_start += section.bars;
        }
        None
    }

    fn is_chord_change(&self, now: Position) -> bool {
        now.step_in_bar == 0 && now.bar_in_section % chord_bars(self.progression(now)) == 0
    }

    fn chord(&self, now: Position) -> Chord {
        let progression = self.progression(now);
        progression[now.bar_in_section / chord_bars(progression) % progression.len()]
    }

    fn progression(&self, now: Position) -> &'static [Chord] {
        if now.section.contrasting_harmony { self.track.contrasting_progression } else { self.track.progression }
    }

    fn steps(&self, count: usize) -> usize {
        self.step_frames() * count
    }
}

#[derive(Clone, Copy)]
struct Position {
    step: usize,
    step_in_bar: usize,
    bar: usize,
    bar_in_section: usize,
    section: Section,
}

impl Position {
    fn motif_in_phrase(&self) -> usize {
        self.bar_in_section / MOTIF_BARS % MOTIFS_PER_PHRASE
    }
}

struct Track {
    style: Style,
    bpm: f32,
    key: i32,
    progression: &'static [Chord],
    contrasting_progression: &'static [Chord],
    sections: &'static [Section],
    break_sample: Instrument,
    chops: [[Chop; EIGHTHS_PER_BAR]; PHRASE_BARS],
    kicks: &'static [usize],
    bassline: Bassline,
    reese: bool,
    comping: &'static [(usize, usize)],
    arpeggio: &'static [usize],
    theme: Motif,
    answer_shift: i32,
    answer_cut: usize,
}

impl Track {
    fn compose(rng: &mut Rng, melody_rng: &mut Rng) -> Self {
        let style = rng.pick(&[Style::Atmospheric, Style::Smooth]);
        let atmospheric = style == Style::Atmospheric;
        let progressions = if atmospheric { ATMOSPHERIC_PROGRESSIONS } else { SMOOTH_PROGRESSIONS };
        let main_progression = rng.below(progressions.len());
        let other_progression = (main_progression + 1 + melody_rng.below(progressions.len() - 1)) % progressions.len();
        let mut track = Track {
            style,
            bpm: if atmospheric { 160.0 + rng.below(9) as f32 } else { 152.0 + rng.below(11) as f32 },
            key: 48 + rng.below(12) as i32,
            progression: progressions[main_progression],
            contrasting_progression: progressions[other_progression],
            sections: rng.pick(LAYOUTS),
            break_sample: rng.pick(&[Instrument::BreakA, Instrument::BreakB]),
            chops: [[Chop::PLAIN; EIGHTHS_PER_BAR]; PHRASE_BARS],
            kicks: rng.pick(KICK_PATTERNS),
            bassline: rng.pick(basslines_for(style)),
            reese: atmospheric && rng.chance(0.5),
            comping: rng.pick(COMPING_PATTERNS),
            arpeggio: rng.pick(ARPEGGIO_PATTERNS),
            theme: compose_motif(melody_rng, atmospheric),
            answer_shift: melody_rng.pick(&[-1, 1, 2]),
            answer_cut: melody_rng.pick(&[16, 24, MOTIF_STEPS]),
        };
        track.vary_break(rng);
        track
    }

    fn vary_break(&mut self, rng: &mut Rng) {
        let wildness = if self.style == Style::Atmospheric { 0.55 } else { 0.15 };
        for bar in 0..PHRASE_BARS {
            self.chops[bar] = if bar == 2 { self.chops[0] } else { chop_bar(rng, bar, wildness) };
        }
        add_phrase_end_roll(rng, &mut self.chops[PHRASE_BARS - 1]);
    }
}

#[derive(Clone, Copy)]
struct Chop {
    slice: usize,
    repeats: usize,
    transpose: f32,
}

impl Chop {
    const PLAIN: Chop = Chop { slice: 0, repeats: 1, transpose: 0.0 };
}

fn chop_bar(rng: &mut Rng, bar: usize, wildness: f32) -> [Chop; EIGHTHS_PER_BAR] {
    let first_slice = bar % 2 * EIGHTHS_PER_BAR;
    let mut chops: [Chop; EIGHTHS_PER_BAR] = std::array::from_fn(|i| Chop { slice: first_slice + i, ..Chop::PLAIN });
    if rng.chance(wildness) {
        let run_lengths = rng.pick(&[[3, 3, 2], [3, 2, 3], [2, 3, 3], [4, 2, 2]]);
        let mut eighth = 0;
        for length in run_lengths {
            let run_start = if eighth == 0 { first_slice } else { rng.pick(&[0, 2, 5, 6, 8, 10, 13]) };
            for i in 0..length {
                chops[eighth + i].slice = (run_start + i) % BREAK_SLICES;
            }
            eighth += length;
        }
        chops[2].slice = rng.pick(&[2, 10]);
        if rng.chance(0.6) {
            chops[6].slice = 6;
        }
    }
    chops
}

fn add_phrase_end_roll(rng: &mut Rng, chops: &mut [Chop; EIGHTHS_PER_BAR]) {
    if rng.chance(0.3) {
        return;
    }
    let rise = rng.pick(&[0.0, 1.0, -1.5]);
    let roll_start = rng.pick(&[6, 7]);
    for (i, chop) in chops[roll_start..].iter_mut().enumerate() {
        *chop = Chop { slice: SNARE_SLICE, repeats: rng.pick(&[2, 3, 4]), transpose: rise * i as f32 };
    }
}

type Bassline = &'static [(usize, i32, usize)];

struct Phrase {
    basslines: [Bassline; MOTIFS_PER_PHRASE],
    motifs: [Motif; MOTIFS_PER_PHRASE],
    arpeggios: [Arpeggio; MOTIFS_PER_PHRASE],
    comping: [&'static [(usize, usize)]; MOTIFS_PER_PHRASE],
}

impl Phrase {
    fn compose(rng: &mut Rng, track: &Track) -> Self {
        let form = rng.pick(PHRASE_FORMS);
        let home_arpeggio = Arpeggio { rhythm: track.arpeggio, ..Arpeggio::random(rng) };
        let other_bassline = rng.pick(basslines_for(track.style));
        Phrase {
            basslines: rng.pick(&[
                [track.bassline, track.bassline, other_bassline, track.bassline],
                [track.bassline, other_bassline, track.bassline, other_bassline],
                [track.bassline, track.bassline, track.bassline, other_bassline],
            ]),
            motifs: form.map(|role| compose_role(rng, role, track)),
            arpeggios: [home_arpeggio, Arpeggio::random(rng), home_arpeggio.reordered(rng), Arpeggio::random(rng)],
            comping: [track.comping, rng.pick(COMPING_PATTERNS), track.comping, rng.pick(COMPING_PATTERNS)],
        }
    }
}

#[derive(Clone, Copy)]
enum MotifRole {
    Theme,
    Answer,
    Development,
    Contrast,
    Rest,
}

fn compose_role(rng: &mut Rng, role: MotifRole, track: &Track) -> Motif {
    match role {
        MotifRole::Theme => track.theme,
        MotifRole::Answer => {
            let mut answer = transpose(track.theme, track.answer_shift);
            answer[track.answer_cut..].fill(None);
            descend_from_peak(rng, answer, TONIC_DEGREE)
        }
        MotifRole::Development => {
            let shift = rng.pick(&[-2, -1, 1, 2, 3]);
            let resting_degree = rng.pick(RESTING_DEGREES);
            let varied = descend_from_peak(rng, transpose(track.theme, shift), resting_degree);
            ornament(rng, varied)
        }
        MotifRole::Contrast => compose_motif(rng, track.style == Style::Atmospheric),
        MotifRole::Rest => [None; MOTIF_STEPS],
    }
}

#[derive(Clone, Copy)]
struct Arpeggio {
    rhythm: &'static [usize],
    first_tone: usize,
    stride: usize,
    lowest_pitch: i32,
}

impl Arpeggio {
    fn random(rng: &mut Rng) -> Self {
        Arpeggio {
            rhythm: rng.pick(ARPEGGIO_PATTERNS),
            first_tone: rng.below(4),
            stride: rng.pick(&[1, 2, 3, 3]),
            lowest_pitch: rng.pick(&[60, 62, 67]),
        }
    }

    fn reordered(self, rng: &mut Rng) -> Self {
        Arpeggio { rhythm: self.rhythm, ..Arpeggio::random(rng) }
    }
}

type Motif = [Option<MotifNote>; MOTIF_STEPS];

#[derive(Clone, Copy, PartialEq, Debug)]
struct MotifNote {
    degree: i32,
    length: usize,
}

fn compose_motif(rng: &mut Rng, sparse: bool) -> Motif {
    let rhythm: &[(usize, usize)] = rng.pick(if sparse { SPARSE_RHYTHMS } else { FLOWING_RHYTHMS });
    let start = 5 + rng.below(3) as i32;
    let peak_note = 1 + rng.below(rhythm.len() - 2);
    let peak = start + (2 + rng.below(3) as i32).min(MAX_DEGREES_PER_NOTE * peak_note as i32);
    let mut motif = [None; MOTIF_STEPS];
    for (i, &(step, length)) in rhythm.iter().enumerate() {
        let climb = (peak - start) as f32 * i as f32 / peak_note as f32;
        let degree = match i {
            0 => start,
            _ if i < peak_note => (start + climb.round() as i32).min(peak - 1),
            _ => peak,
        };
        motif[step] = Some(MotifNote { degree, length });
    }
    let resting_degree = rng.pick(RESTING_DEGREES);
    descend_from_peak(rng, motif, resting_degree)
}

fn descend_from_peak(rng: &mut Rng, mut motif: Motif, resting_degree: i32) -> Motif {
    let peak = motif.iter().flatten().map(|note| note.degree).max().unwrap_or(resting_degree);
    let notes_after_peak = motif.iter().flatten().skip_while(|note| note.degree < peak).count().saturating_sub(1);
    let furthest_fall = peak - MAX_DEGREES_PER_NOTE * notes_after_peak as i32;
    let resting_degree = resting_degree.max(furthest_fall).min(peak - 1);
    for (i, note) in motif.iter_mut().flatten().skip_while(|note| note.degree < peak).skip(1).enumerate() {
        let fall = (peak - resting_degree) as f32 * (i + 1) as f32 / notes_after_peak as f32;
        note.degree = if i + 1 == notes_after_peak {
            resting_degree
        } else {
            (peak - fall.round() as i32 + rng.pick(&[0, 0, 1])).clamp(resting_degree, peak - 1)
        };
    }
    motif
}

fn ornament(rng: &mut Rng, mut motif: Motif) -> Motif {
    let last_step = motif.iter().rposition(Option::is_some).unwrap_or(0);
    for step in 0..last_step {
        let Some(note) = motif[step] else { continue };
        if note.length >= 4 && rng.chance(0.5) {
            let first_half = note.length / 2;
            let neighbour = clamp_degree(note.degree - 1);
            motif[step] = Some(MotifNote { length: first_half, ..note });
            motif[step + first_half] = Some(MotifNote { degree: neighbour, length: note.length - first_half });
        }
    }
    motif
}

fn transpose(motif: Motif, degrees: i32) -> Motif {
    motif.map(|slot| slot.map(|note| MotifNote { degree: clamp_degree(note.degree + degrees), ..note }))
}

fn clamp_degree(degree: i32) -> i32 {
    degree.clamp(4, 12)
}

#[derive(Clone, Copy, PartialEq)]
enum Drums {
    None,
    Light,
    Full,
}

#[derive(Clone, Copy)]
struct Section {
    bars: usize,
    drums: Drums,
    bass: bool,
    pad: bool,
    keys: bool,
    lead: bool,
    contrasting_harmony: bool,
    filter_sweep: (f32, f32),
}

const OPEN: f32 = OPEN_CUTOFF_HZ;

const INTRO: Section = Section {
    bars: 4,
    drums: Drums::None,
    bass: false,
    pad: true,
    keys: true,
    lead: false,
    contrasting_harmony: false,
    filter_sweep: (1_600.0, 2_200.0),
};
const BUILD: Section = Section { bars: 8, drums: Drums::Light, filter_sweep: (2_200.0, OPEN), ..INTRO };
const GROOVE: Section = Section { bars: 16, drums: Drums::Full, bass: true, filter_sweep: (OPEN, OPEN), ..INTRO };
const SHORT_GROOVE: Section = Section { bars: 8, ..GROOVE };
const SONG: Section = Section { lead: true, ..GROOVE };
const STRIPPED: Section = Section { bars: 8, pad: false, keys: false, ..SONG };
const CONTRASTING_SONG: Section = Section { bars: 8, contrasting_harmony: true, ..SONG };
const BREAKDOWN: Section = Section { drums: Drums::None, bass: false, keys: false, ..CONTRASTING_SONG };
const FLOATING_BREAKDOWN: Section = Section { bass: true, keys: true, ..BREAKDOWN };
const RISE: Section = Section { bars: 4, filter_sweep: (600.0, OPEN), ..BUILD };
const OUTRO: Section = Section { filter_sweep: (OPEN, 1_600.0), ..BUILD };

const LAYOUTS: &[&[Section]] = &[
    &[INTRO, BUILD, GROOVE, BREAKDOWN, SONG, OUTRO],
    &[INTRO, BUILD, SONG, STRIPPED, FLOATING_BREAKDOWN, RISE, SONG, OUTRO],
    &[INTRO, RISE, SHORT_GROOVE, SONG, BREAKDOWN, RISE, CONTRASTING_SONG, SONG, OUTRO],
    &[INTRO, BUILD, SHORT_GROOVE, SONG, CONTRASTING_SONG, FLOATING_BREAKDOWN, SONG, OUTRO],
    &[INTRO, BUILD, GROOVE, CONTRASTING_SONG, RISE, SONG, STRIPPED, OUTRO],
];

#[derive(Clone, Copy)]
struct Chord {
    root: i32,
    tones: [i32; 4],
}

fn chord_bars(progression: &[Chord]) -> usize {
    8 / progression.len()
}

const fn chord(root: i32, tones: [i32; 4]) -> Chord {
    Chord { root, tones }
}

const MIN9: [i32; 4] = [3, 7, 10, 14];
const MIN11: [i32; 4] = [3, 10, 14, 17];
const MAJ9: [i32; 4] = [4, 7, 11, 14];
const SUS9: [i32; 4] = [5, 7, 10, 14];
const DOM13: [i32; 4] = [4, 10, 14, 21];
const DOM7_FLAT13: [i32; 4] = [4, 10, 12, 20];

const ATMOSPHERIC_PROGRESSIONS: &[&[Chord]] = &[
    &[chord(0, MIN9), chord(8, MAJ9)],
    &[chord(0, MIN9), chord(5, MIN9)],
    &[chord(0, MIN11), chord(8, MAJ9), chord(3, MAJ9), chord(10, SUS9)],
    &[chord(8, MAJ9), chord(10, SUS9), chord(0, MIN9), chord(0, MIN11)],
    &[chord(5, MIN9), chord(0, MIN9), chord(8, MAJ9), chord(10, SUS9)],
];

const SMOOTH_PROGRESSIONS: &[&[Chord]] = &[
    &[chord(5, MIN9), chord(10, DOM13), chord(3, MAJ9), chord(8, MAJ9)],
    &[chord(8, MAJ9), chord(7, DOM7_FLAT13), chord(0, MIN9), chord(3, DOM13)],
    &[chord(8, MAJ9), chord(7, MIN11), chord(5, MIN9), chord(10, SUS9)],
    &[chord(0, MIN9), chord(5, DOM13)],
    &[chord(8, MAJ9), chord(10, DOM13), chord(7, MIN11), chord(0, MIN9)],
];

fn basslines_for(style: Style) -> &'static [Bassline] {
    match style {
        Style::Atmospheric => ATMOSPHERIC_BASSLINES,
        Style::Smooth => SMOOTH_BASSLINES,
    }
}

const ATMOSPHERIC_BASSLINES: &[Bassline] = &[
    &[(0, 0, 10), (14, 0, 2), (16, 0, 8), (26, 7, 5)],
    &[(0, 0, 6), (6, 0, 4), (16, 0, 6), (22, 12, 3), (28, 7, 4)],
    &[(0, 0, 14), (20, 0, 6), (27, 0, 4)],
    &[(0, 0, 3), (3, 0, 7), (16, 0, 3), (19, 0, 5), (26, 7, 2), (28, 12, 3)],
];

const SMOOTH_BASSLINES: &[Bassline] = &[
    &[(0, 0, 3), (3, 0, 2), (6, 7, 2), (10, 0, 3), (14, 12, 2), (16, 0, 3), (19, 0, 2), (22, 12, 2), (26, 7, 3), (30, 0, 2)],
    &[(0, 0, 4), (6, 12, 1), (7, 0, 3), (12, 7, 3), (16, 0, 4), (22, 0, 2), (24, 7, 2), (27, 12, 3)],
    &[(0, 0, 5), (7, 0, 2), (10, 7, 4), (16, 0, 5), (23, 0, 2), (26, 12, 2), (28, 7, 3)],
];

const KICK_PATTERNS: &[&[usize]] = &[&[0, 10, 16, 26], &[0, 7, 10, 16, 26], &[0, 10, 16, 19, 26], &[0, 6, 16, 26, 30]];

const COMPING_PATTERNS: &[&[(usize, usize)]] = &[
    &[(0, 5), (6, 3), (14, 6), (22, 4)],
    &[(0, 3), (3, 6), (11, 3), (19, 7), (27, 3)],
    &[(2, 6), (10, 4), (18, 3), (22, 8)],
];

const ARPEGGIO_PATTERNS: &[&[usize]] = &[&[0, 3, 6, 11, 19, 24], &[2, 8, 11, 18, 27], &[0, 6, 12, 14, 22], &[0, 4, 7, 10], &[3, 6, 16, 19, 22, 28], &[6, 14, 20, 26]];

const PHRASE_FORMS: &[[MotifRole; MOTIFS_PER_PHRASE]] = &[
    [MotifRole::Theme, MotifRole::Answer, MotifRole::Development, MotifRole::Contrast],
    [MotifRole::Theme, MotifRole::Answer, MotifRole::Contrast, MotifRole::Rest],
    [MotifRole::Theme, MotifRole::Rest, MotifRole::Development, MotifRole::Answer],
    [MotifRole::Contrast, MotifRole::Development, MotifRole::Rest, MotifRole::Answer],
    [MotifRole::Development, MotifRole::Contrast, MotifRole::Theme, MotifRole::Rest],
];

const SPARSE_RHYTHMS: &[&[(usize, usize)]] =
    &[&[(0, 6), (6, 4), (12, 10)], &[(4, 4), (8, 4), (14, 10), (26, 5)], &[(0, 3), (3, 3), (6, 12), (24, 6)], &[(2, 6), (10, 3), (16, 8), (28, 4)], &[(8, 4), (12, 3), (16, 12)]];

const FLOWING_RHYTHMS: &[&[(usize, usize)]] = &[
    &[(0, 3), (3, 3), (6, 2), (8, 6), (18, 2), (20, 3), (24, 6)],
    &[(2, 2), (4, 3), (7, 3), (10, 5), (18, 2), (20, 2), (22, 8)],
    &[(0, 4), (6, 2), (8, 2), (10, 6), (19, 3), (22, 2), (24, 7)],
    &[(3, 3), (6, 2), (8, 7), (22, 2), (24, 2), (26, 5)],
    &[(0, 7), (11, 2), (14, 5), (20, 2), (22, 2), (24, 8)],
];

fn pentatonic(degree: i32) -> i32 {
    let size = MINOR_PENTATONIC.len() as i32;
    12 * degree.div_euclid(size) + MINOR_PENTATONIC[degree.rem_euclid(size) as usize]
}

fn nearest_chord_tone(pitch: i32, key: i32, chord: Chord) -> i32 {
    let is_chord_tone = |p: i32| chord.tones.iter().any(|tone| (p - key - chord.root - tone).rem_euclid(12) == 0);
    [0, -1, 1, -2, 2, -3, 3].into_iter().map(|offset| pitch + offset).find(|&p| is_chord_tone(p)).unwrap_or(pitch)
}

fn voicing(key: i32, chord: Chord, lowest: i32) -> [i32; 4] {
    let mut pitches = chord.tones.map(|tone| fold_into_octave(key + chord.root + tone, lowest));
    pitches.sort_unstable();
    while pitches[1] - pitches[0] == 1 {
        pitches[0] += 12;
        pitches.sort_unstable();
    }
    pitches
}

fn fold_into_octave(pitch: i32, lowest: i32) -> i32 {
    lowest + (pitch - lowest).rem_euclid(12)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn melody_develops_within_every_sixteen_bars() {
        for seed in 0..99 {
            let mut composer = Composer::new(seed);
            let mut distinct: Vec<Motif> = Vec::new();
            for _ in 0..2 {
                let phrase = Phrase::compose(&mut composer.melody_rng, &composer.track);
                for motif in phrase.motifs {
                    if motif.iter().any(Option::is_some) && !distinct.contains(&motif) {
                        distinct.push(motif);
                    }
                }
            }
            assert!(distinct.len() >= 4, "seed {seed} has {} distinct motifs", distinct.len());
        }
    }

    #[test]
    fn composed_melodies_rise_to_a_peak_and_come_back_down() {
        let mut rng = Rng::new(9);
        for sparse in [true, false] {
            for _ in 0..99 {
                let degrees: Vec<i32> = compose_motif(&mut rng, sparse).iter().flatten().map(|note| note.degree).collect();
                let peak = *degrees.iter().max().unwrap();
                assert!(degrees[0] < peak && *degrees.last().unwrap() < peak, "{degrees:?}");
            }
        }
    }

    #[test]
    fn voicings_never_have_a_semitone_at_the_bottom() {
        for &progression in ATMOSPHERIC_PROGRESSIONS.iter().chain(SMOOTH_PROGRESSIONS) {
            for &chord in progression {
                for key in 48..60 {
                    let pitches = voicing(key, chord, 55);
                    assert!(pitches[1] - pitches[0] > 1, "{pitches:?}");
                }
            }
        }
    }
}
