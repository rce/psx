use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use library::catalog::{Game, load_games, placeholder_games};
use library::input::Input;
use library::intro::Intro;
use library::library_screen::{LEAVING_TIME, LibraryScreen};
use library::menu_music::MenuMusic;
use library::renderer::Renderer;
use sdl2::VideoSubsystem;
use sdl2::video::{GLContext, GLProfile, Window};

const GAME_LIBRARY_VARIABLE: &str = "GAME_LIBRARY";
const INTRO_MARKER_VARIABLE: &str = "INTRO_PLAYED_MARKER";
const START_GAME_VARIABLE: &str = "START_GAME_COMMAND";
const LONGEST_FRAME: Duration = Duration::from_millis(100);

fn main() -> Result<(), String> {
    let games = find_games()?;
    let Some(start_game_command) = std::env::var_os(START_GAME_VARIABLE) else {
        return choose_game(&games, None, |_| false).map(|_| ());
    };
    let mut played = None;
    while let Some(game) = choose_game(&games, played, |game| game.playlist.is_some())? {
        play(&games[game], &start_game_command);
        played = Some(game);
    }
    Ok(())
}

fn play(game: &Game, start_game_command: &OsStr) {
    match Command::new(start_game_command)
        .args(&game.playlist)
        .status()
    {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("Playing {} failed: {status}", game.title),
        Err(error) => eprintln!("Failed to start {}: {error}", game.title),
    }
}

fn choose_game(
    games: &[Game],
    played: Option<usize>,
    can_play: impl Fn(&Game) -> bool,
) -> Result<Option<usize>, String> {
    let sdl = sdl2::init()?;
    let video = sdl.video()?;
    let (mut window, _gl_context) = open_window(&video)?;
    window.raise();
    video.text_input().start();
    sdl.mouse().show_cursor(false);

    let mut input = Input::new(sdl.game_controller()?);
    let mut events = sdl.event_pump()?;
    let mut renderer = Renderer::new(load_gl(&video), cfg!(target_os = "linux"))?;
    let mut screen = LibraryScreen::new(games.to_vec(), &renderer)?;
    if let Some(game) = played {
        screen.select(game);
        screen.enter();
    }

    let mut intro = if played.is_none() && intro_is_due() {
        Some(Intro::new(&renderer)?)
    } else {
        None
    };
    let mut music = MenuMusic::start(&sdl, intro.is_some())
        .inspect_err(|error| eprintln!("Failed to start music: {error}"))
        .ok();

    let mut chosen = None;
    let mut closes_at = None;
    let mut previous_frame = Instant::now();
    while closes_at.is_none_or(|moment| Instant::now() < moment) {
        let elapsed = previous_frame.elapsed().min(LONGEST_FRAME);
        previous_frame = Instant::now();

        for event in events.poll_iter() {
            input.handle(&event);
        }
        let quitting =
            input.quit_requested() || (input.take_back_press() && !screen.cancel_search());
        if quitting && closes_at.is_none() {
            let fade = music.as_mut().map_or(Duration::ZERO, MenuMusic::fade_out);
            closes_at = Some(Instant::now() + fade);
        }
        let navigation = input.navigation_steps(elapsed);
        let search_edits = input.take_search_edits();
        let button_pressed = input.take_button_press();
        let play_pressed = input.take_play_press();

        renderer.begin_frame(window.drawable_size())?;
        if let Some(playing) = &mut intro {
            if button_pressed {
                playing.skip();
                if let Some(music) = &mut music {
                    music.skip_intro();
                }
            }
            playing.update(elapsed);
            playing.draw(&renderer);
            screen.load_artwork(&renderer)?;
            if playing.finished() {
                intro = None;
                screen.enter();
                if let Some(music) = &mut music {
                    music.finish_intro();
                }
            }
        } else {
            for edit in search_edits {
                screen.edit_search(edit);
            }
            for step in navigation {
                screen.navigate(step);
            }
            let playing = play_pressed
                && closes_at.is_none()
                && screen.has_entered()
                && !screen.accept_search()
                && can_play(&games[screen.selected()]);
            if playing {
                chosen = Some(screen.selected());
                screen.leave();
                let fade = music.as_mut().map_or(Duration::ZERO, MenuMusic::fade_out);
                closes_at = Some(Instant::now() + fade.max(LEAVING_TIME));
            }
            screen.update(elapsed);
            screen.draw(&renderer)?;
        }
        renderer.present();
        window.gl_swap_window();
    }
    Ok(chosen)
}

fn find_games() -> Result<Vec<Game>, String> {
    match std::env::var_os(GAME_LIBRARY_VARIABLE) {
        Some(library_dir) => load_games(Path::new(&library_dir)),
        None => Ok(placeholder_games()),
    }
}

fn intro_is_due() -> bool {
    let Some(marker) = std::env::var_os(INTRO_MARKER_VARIABLE) else {
        return true;
    };
    let already_played = Path::new(&marker).exists();
    if !already_played && let Err(error) = std::fs::write(&marker, "") {
        eprintln!("Failed to write intro marker: {error}");
    }
    !already_played
}

fn open_window(video: &VideoSubsystem) -> Result<(Window, GLContext), String> {
    let gl = video.gl_attr();
    if cfg!(target_os = "linux") {
        gl.set_context_profile(GLProfile::GLES);
        gl.set_context_version(2, 0);
    } else {
        gl.set_context_version(2, 1);
    }

    let (width, height) = window_size(video)?;
    let mut builder = video.window("PSX Library", width, height);
    builder.opengl().allow_highdpi().position_centered();
    if cfg!(target_os = "linux") {
        builder.fullscreen_desktop();
    } else {
        builder.resizable();
    }
    let window = builder.build().map_err(|error| error.to_string())?;

    let context = window.gl_create_context()?;
    if let Err(error) = video.gl_set_swap_interval(1) {
        eprintln!("Failed to enable vsync: {error}");
    }
    Ok((window, context))
}

fn window_size(video: &VideoSubsystem) -> Result<(u32, u32), String> {
    if cfg!(target_os = "linux") {
        let screen = video.desktop_display_mode(0)?;
        Ok((screen.w as u32, screen.h as u32))
    } else {
        Ok((960, 720))
    }
}

fn load_gl(video: &VideoSubsystem) -> glow::Context {
    unsafe {
        glow::Context::from_loader_function(|name| video.gl_get_proc_address(name) as *const _)
    }
}
