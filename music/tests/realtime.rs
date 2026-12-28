use music::Music;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

const NINE_LIVES: std::ops::Range<u64> = 0..9;

#[test]
fn rendering_never_allocates_even_across_track_changes() {
    for seed in NINE_LIVES {
        let mut music = Music::new(seed);
        let frames = music.track_frames() * 2;
        let mut buffer = [0.0f32; 2048];
        let before = allocations();
        for _ in 0..frames / 1024 {
            music.render(&mut buffer);
        }
        assert_eq!(allocations(), before, "seed {seed}");
    }
}

#[test]
fn same_seed_sounds_identical_regardless_of_buffer_size() {
    let render = |frames_per_buffer: usize| {
        let mut music = Music::new(9);
        let mut audio = vec![0.0f32; 48_000 * 2 * 40];
        audio.chunks_mut(frames_per_buffer * 2).for_each(|b| music.render(b));
        audio
    };
    assert!(render(1024) == render(333));
}

#[test]
fn output_stays_finite_and_unclipped() {
    for seed in NINE_LIVES {
        let mut music = Music::new(seed);
        let mut audio = vec![0.0f32; music.track_frames() * 2];
        music.render(&mut audio);
        assert!(audio.iter().all(|x| x.is_finite() && x.abs() < 1.0), "seed {seed}");
    }
}

#[test]
fn fade_out_reaches_silence_on_time() {
    let mut music = Music::new(9);
    music.render(&mut vec![0.0; 48_000 * 2 * 20]);
    music.fade_out(0.4);
    music.render(&mut vec![0.0; 19_200 * 2]);
    assert!(music.is_silent());
}

struct CountingAllocator;

thread_local!(static ALLOCATIONS: Cell<usize> = const { Cell::new(0) });

fn allocations() -> usize {
    ALLOCATIONS.with(Cell::get)
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
