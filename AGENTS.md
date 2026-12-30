# Notes for coding agents

## Running the launcher

- Never open a visible window or play sound for your own checks. The launcher
  raises itself to the front and steals focus from whoever is working. Ask
  first if a visible window is truly needed.
- To check rendered frames on macOS, drive `LibraryScreen` or `Intro` from a
  throwaway program with a hidden SDL window and read the pixels back.
- To run the real binary, build it with `scripts/build-for-pi.sh` and run it in
  a Debian Trixie container under Xvfb with `SDL_VIDEODRIVER=x11`. This also
  covers the OpenGL ES path that the Pi uses.
- To check the whole Pi setup, use `scripts/deploy-to-virtual-pi.sh`, which is
  headless. `scripts/run-virtual-pi.sh` opens a window, so instead call
  `run_virtual_pi none -display none -qmp ...` from `scripts/lib/virtual-pi.sh`
  and take screenshots with QMP's `screendump`.
- Always set `SDL_AUDIODRIVER=dummy`, except in the virtual Pi.

## Checks before committing

In `library/` and `importer/`:

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test

In `music/`, which isn't formatted or lint-free yet:

    cargo test --release

## Committing

- Several agents may share this working tree. Commit only your own files, by
  explicit path: no `git add -A`, `git commit -a`, stash or reset.
- Check `git log` before amending, since others may have committed on top.
- Never commit game artwork, recordings or other copyrighted material. It
  belongs in `reference/` or `test-library/`, which git ignores.

## Pi 3 limits

- The GPU supports OpenGL ES 2.0 and nothing newer, so shaders must compile as
  both GLSL 1.00 ES and GLSL 1.20.
- Audio callbacks must not allocate, lock or do I/O.
