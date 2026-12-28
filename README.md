# psx

A Raspberry Pi inside an original PlayStation case, booting straight into a
PS1-styled game library.

- `library/`: the game library UI (Rust, SDL2, OpenGL ES 2.0)
- `pi/`: Raspberry Pi 3 setup, installed by `scripts/deploy-to-pi.sh`
- `importer/`: turns downloaded artwork and metadata into a test library
- `music/`: generated drum and bass for the menu

## Running locally

Run `./run.sh`.

## Installing on a Raspberry Pi 3

1. Write Raspberry Pi OS Lite (64-bit) to an SD card with Raspberry Pi Imager.
   In its settings, create a user, enable SSH and set up Wi-Fi.
2. Start the Pi and run `./scripts/deploy-to-pi.sh <user>@<pi address>`.
3. Restart the Pi.

Run the same command again to update the launcher.
