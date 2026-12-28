use std::path::Path;
use std::time::{Duration, Instant};

use library::catalog::{Game, load_games, placeholder_games};
use library::input::Input;
use library::library_screen::LibraryScreen;
use library::menu_music::MenuMusic;
use library::renderer::Renderer;
use sdl2::VideoSubsystem;
use sdl2::video::{GLContext, GLProfile, Window};

const GAME_LIBRARY_VARIABLE: &str = "GAME_LIBRARY";
const LONGEST_FRAME: Duration = Duration::from_millis(100);

fn main() -> Result<(), String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let (mut window, _gl_context) = open_window(&video)?;
    window.raise();
    sdl.mouse().show_cursor(false);

    let mut input = Input::new(sdl.game_controller()?);
    let mut events = sdl.event_pump()?;
    let mut renderer = Renderer::new(load_gl(&video), cfg!(target_os = "linux"))?;
    let mut screen = LibraryScreen::new(find_games()?, &renderer)?;

    let mut music = MenuMusic::start(&sdl)
        .inspect_err(|error| eprintln!("Failed to start music: {error}"))
        .ok();

    let mut closes_at = None;
    let mut previous_frame = Instant::now();
    while closes_at.is_none_or(|moment| Instant::now() < moment) {
        let elapsed = previous_frame.elapsed().min(LONGEST_FRAME);
        previous_frame = Instant::now();

        for event in events.poll_iter() {
            input.handle(&event);
        }
        if input.quit_requested() && closes_at.is_none() {
            let fade = music.as_mut().map_or(Duration::ZERO, MenuMusic::fade_out);
            closes_at = Some(Instant::now() + fade);
        }
        for step in input.navigation_steps(elapsed) {
            screen.navigate(step);
        }
        screen.update(elapsed);

        renderer.begin_frame(window.drawable_size())?;
        screen.draw(&renderer)?;
        renderer.present();
        window.gl_swap_window();
    }
    Ok(())
}

fn find_games() -> Result<Vec<Game>, String> {
    match std::env::var_os(GAME_LIBRARY_VARIABLE) {
        Some(library_dir) => load_games(Path::new(&library_dir)),
        None => Ok(placeholder_games()),
    }
}

fn open_window(video: &VideoSubsystem) -> Result<(Window, GLContext), String> {
    let gl = video.gl_attr();
    if cfg!(target_os = "linux") {
        gl.set_context_profile(GLProfile::GLES);
        gl.set_context_version(2, 0);
    } else {
        gl.set_context_version(2, 1);
    }

    let mut builder = video.window("PSX Library", 960, 720);
    builder.opengl().allow_highdpi().position_centered();
    if cfg!(target_os = "linux") {
        builder.fullscreen_desktop();
    } else {
        builder.resizable();
    }
    let window = builder.build().map_err(|error| error.to_string())?;

    let context = window.gl_create_context()?;
    video.gl_set_swap_interval(1)?;
    Ok((window, context))
}

fn load_gl(video: &VideoSubsystem) -> glow::Context {
    unsafe {
        glow::Context::from_loader_function(|name| video.gl_get_proc_address(name) as *const _)
    }
}
