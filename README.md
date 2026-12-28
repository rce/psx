# psx

A Raspberry Pi inside an original PlayStation case, booting straight into a
PS1-styled game library.

- `library/`: the game library UI (Rust, SDL2, OpenGL ES 2.0)
- `pi/`: Raspberry Pi 3 setup, installed by `scripts/deploy-to-pi.sh`
- `importer/`: matches disc images with downloaded artwork and metadata
- `music/`: generated drum and bass for the menu

## Running locally

Run `./run.sh`.

## Adding your games

1. Run `./scripts/fetch-test-library.sh` once to download artwork, about 2.8 GB.
2. Put your games in `rom/` as CHD files.
3. Run `./scripts/import-games.sh`.

Run the last step again after adding games. The launcher then shows your games
instead of the test library. To see the test library, start the launcher with
`GAME_LIBRARY="$PWD/test-library" ./scripts/run-library.sh`.

## Installing on a Raspberry Pi 3

1. Write Raspberry Pi OS Lite (64-bit) to an SD card with Raspberry Pi Imager.
   In its settings, create a user, enable SSH and set up Wi-Fi.
2. Start the Pi and run `./scripts/deploy-to-pi.sh <user>@<pi address>`.
3. Restart the Pi.

Run the same command again to update the launcher.
