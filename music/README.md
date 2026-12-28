# Menu music

The launcher's background music is generated while it plays. There are no audio
files: every sound is synthesized at startup, and a seed decides what gets
composed from them. The same seed always gives the same music, and it never
ends. A new track is composed whenever the current one finishes, roughly every
85 to 120 seconds.

To hear some, run this from `music/`:

```
cargo run --release -- <out-dir> [seed...]
```

It writes one WAV per seed. Without seeds it renders three tracks of each style.

## The sound we are after

Much PS1 music was sequenced on the console from short samples, not streamed as
a recording. Drum and bass suited that well, and two games set our direction:

- **Ape Escape** (Soichi Terada) is jungle. Terada said its ["160 or 170 BPM"][terada]
  fit a hero who is always running.
- **Ridge Racer Type 4** is smoother and jazzier. The game [plays sequenced
  versions][r4] of some of its tracks.

Each track gets one of two styles:

| | Atmospheric | Smooth |
|---|---|---|
| Tempo | 160-168 BPM | 152-162 BPM |
| Drums | Chopped breakbeat | Clean drum kit over a quiet breakbeat |
| Chords | Pads and sparse Rhodes arpeggios | Syncopated Rhodes chords, quieter pads |
| Bass | Long sub notes, sometimes with a detuned reese | Busier, syncopated sub |
| Extras | Rain in the quieter sections | More active lead melody |

## From seed to sound

```
composer  ->  spu (24 voices)  ->  reverb  ->  filter  ->  fade, soft clip
                    ^
                   bank
```

| File | Role |
|---|---|
| `src/composer.rs` | Decides what to play on every 16th note |
| `src/bank.rs` | Synthesizes the 14 instruments |
| `src/spu.rs` | Plays the notes, like the PS1's sound chip |
| `src/reverb.rs` | The PS1's reverb |
| `src/filter.rs` | Low-pass filter for build-ups |
| `src/lib.rs` | Public API and final mix |
| `src/main.rs` | Renders WAV files |

### PS1 character

- Samples are stored at 22,050 or 11,025 Hz and pass through the PS1's 4-bit
  ADPCM compression, which adds its grit.
- 24 voices share all notes, as on the console. When they run out, the quietest
  one is replaced.
- Playback blends four neighbouring samples with a bell-shaped curve. This
  approximates the console's Gaussian interpolation and dulls the top end.
- The reverb uses the [documented formula][psx-spx] and the console's Hall preset.

It is an homage, not an emulator. We output 48 kHz instead of 44.1 kHz, so the
reverb runs at 24,000 Hz instead of 22,050 Hz. The filter sweeps and the ducking
of the bass are modern additions.

## How a track is composed

The generator picks from hand-written chords, rhythms and basslines, then varies
them by rule. Pure randomness would sound aimless, and a fixed loop gets tiring.

**Structure.** One of five layouts orders sections such as intro, build, groove,
breakdown and outro. Before the drums fully come in, a filter usually opens up
and a snare roll leads into the drop.

**Harmony.** Each style has five chord progressions. A track uses one as its home
and switches to another in the breakdown and contrasting sections. Notes are
arranged so that each voice moves only a little between chords, and the two
lowest notes are never a semitone apart, which sounds muddy.

**Drums.** Two-bar breaks are built from synthesized hits, with swing, quiet ghost
notes, room reflections and saturation. They are cut into 16 slices and reordered
in short runs, mostly keeping the snare on the backbeat. We avoid the famous Amen
break because its [recording is still under copyright][amen].

**Melody.** Every track has a two-bar theme. Eight-bar phrases combine it with an
answer, a development, contrasting material and silence:

- Notes climb to an accented peak, then descend to a resting note.
- Notes on a beat, and the last one, are moved to the nearest chord tone.
- Echoes that would clash with the next chord are skipped.

**Bass.** Patterns alternate within a phrase. The end of each eight-bar phrase has
a short fill leading into the next chord. The bass ducks briefly under each kick
so both stay clear.

## Why these rules

| Finding | What we do |
|---|---|
| [Surprise pleases most in a predictable context, and resolution in an uncertain one][surprise] | Familiar progressions, with a change in the breakdown |
| [Repetition raises enjoyment, even in difficult music][repetition] | The theme keeps returning, but is varied |
| [Medium syncopation gives the most pleasure and urge to move][syncopation] | A steady backbeat with chopped or off-beat hits around it |
| [Folk melodies most often rise, then fall][arch] | Melodies are shaped as arches |

We used these as guidance and worked from abstracts and summaries, not the full
papers. The final judge is how it sounds.

When the rules were added, we checked the generated notes of 600 tracks:

| | Before | After |
|---|---|---|
| Arched melodies, atmospheric / smooth | 31% / 48% | 89% / 91% |
| Chords with a semitone at the bottom, atmospheric / smooth | 18% / 21% | 0% / 0% |
| Echoes clashing with the next chord, atmospheric / smooth | 2% / 12% | 0% / 0% |

## Using it from the launcher

```rust
let mut music = Music::new(seed);
music.render(&mut interleaved_stereo);
music.fade_out(0.4);
```

- `Music::new` synthesizes every instrument, so call it outside the audio callback.
- `render` never allocates memory, locks or does I/O, so it is safe in the callback.
  It always produces 48 kHz stereo and does not resample.
- After `fade_out`, keep rendering until `is_silent()` returns true.

On the development Mac, startup takes about 25 ms and rendering runs at roughly
160 times realtime. It has not been measured on a Raspberry Pi yet.

## Changing the music

| To change | Edit |
|---|---|
| Chords, basslines, rhythms, layouts | The tables at the end of `src/composer.rs` |
| Tempo range and choice of patterns | `Track::compose` |
| How wildly the break is chopped | `wildness` in `Track::vary_break` |
| Volume of a part | Its `play_*` function in `src/composer.rs` |
| How an instrument sounds | Its function in `src/bank.rs` |

Almost any change alters what existing seeds produce, so render the same seeds
before and after to compare. `cargo test --release` checks that rendering doesn't
allocate, doesn't clip, is repeatable and fades out on time, along with the main
melody and chord rules.

[terada]: https://daily.redbullmusicacademy.com/2017/10/soichi-terada-interview/
[r4]: https://vgmdb.net/album/157520
[psx-spx]: https://psx-spx.consoledev.net/soundprocessingunitspu/
[amen]: https://www.klexxer.com/learn/what-is-the-amen-break
[surprise]: https://www.cell.com/current-biology/fulltext/S0960-9822(19)31361-2
[repetition]: https://doi.org/10.2190/em.31.1.c
[syncopation]: https://journals.plos.org/plosone/article/file?id=10.1371/journal.pone.0094446&type=printable
[arch]: https://www.researchgate.net/publication/239063783_The_Melodic_Arch_in_Western_Folksongs
