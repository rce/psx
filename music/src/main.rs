use music::{Music, Style, SAMPLE_RATE};
use std::{env, fs, io, path::Path, time::Instant};

const FADE_OUT_SECONDS: f32 = 0.4;
const FRAMES_PER_BUFFER: usize = 1024;

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some((out_dir, seeds)) = args.split_first() else {
        eprintln!("usage: music <out-dir> [seed...]");
        std::process::exit(2);
    };
    fs::create_dir_all(out_dir)?;
    let seeds = if seeds.is_empty() {
        first_seeds_of_each_style(3)
    } else {
        seeds.iter().map(|s| s.parse().expect("seed must be a number")).collect()
    };
    for seed in seeds {
        render_track(Path::new(out_dir), seed)?;
    }
    Ok(())
}

fn first_seeds_of_each_style(count: usize) -> Vec<u64> {
    let of_style = |style| (1..).filter(move |&s| Music::new(s).style() == style).take(count);
    of_style(Style::Atmospheric).chain(of_style(Style::Smooth)).collect()
}

fn render_track(out_dir: &Path, seed: u64) -> io::Result<()> {
    let started = Instant::now();
    let mut music = Music::new(seed);
    let startup = started.elapsed();
    let label = format!("{}-{:.0}bpm-seed{}", music.style().name(), music.bpm(), seed);

    let fade_frames = (FADE_OUT_SECONDS * SAMPLE_RATE) as usize;
    let body_frames = music.track_frames() - fade_frames;
    let mut audio = vec![0.0f32; (body_frames + fade_frames) * 2];
    let (body, tail) = audio.split_at_mut(body_frames * 2);

    let started = Instant::now();
    let mut slowest_buffer = 0.0f32;
    for buffer in body.chunks_mut(FRAMES_PER_BUFFER * 2) {
        let buffer_started = Instant::now();
        music.render(buffer);
        slowest_buffer = slowest_buffer.max(buffer_started.elapsed().as_secs_f32());
    }
    music.fade_out(FADE_OUT_SECONDS);
    music.render(tail);
    let render_seconds = started.elapsed().as_secs_f32();
    let track_seconds = audio.len() as f32 / 2.0 / SAMPLE_RATE;

    fs::write(out_dir.join(format!("{label}.wav")), wav_bytes(&audio))?;
    println!(
        "{label}: {track_seconds:.0}s, startup {startup:.0?}, {:.0}x realtime, slowest buffer {:.2}ms, silent after fade: {}",
        track_seconds / render_seconds,
        slowest_buffer * 1000.0,
        music.is_silent()
    );
    Ok(())
}

fn wav_bytes(audio: &[f32]) -> Vec<u8> {
    let data_len = audio.len() as u32 * 2;
    let rate = SAMPLE_RATE as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend(b"RIFF");
    out.extend((36 + data_len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data_len.to_le_bytes());
    for sample in audio {
        out.extend(((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}
