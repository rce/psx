# psx

A project to replace broken PlayStation's internals with a Raspberry Pi that
boots into a game library UI in era-honoring style. The games are run in RetroArch with the PCSX-ReARMed core.

![Game library with Crash Team Racing selected](docs/library.png)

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

Some European games are copy-protected and need the disc's `.sbi` file next to
the CHD, with the same name. The import lists the games that lack one.

## Playing

Press Cross, Start or Enter in the menu to play. On a Mac this needs RetroArch:
`brew install --cask retroarch-metal`.

- Start + Select, or Esc: back to the menu
- Select + Down, or F1: emulator menu, for example to change discs under Disc
  Control
- Hold Space: speed up to three times

On a keyboard, the arrow keys move, Z is Cross, X is Circle, A is Square, S is
Triangle, Enter is Start and right Shift is Select.

The emulator has a built-in BIOS replacement. Some games need the real one: put
a dump from your console in `bios/`, such as `scph5502.bin`, and deploy again.

## Installing on a Raspberry Pi 3

1. Write Raspberry Pi OS Lite (64-bit) to an SD card with Raspberry Pi Imager.
   In its settings, create a user, enable SSH and set up Wi-Fi.
2. Start the Pi and run `./scripts/deploy-to-pi.sh <user>@<pi address>`.
3. Restart the Pi.

Run the same command again to update the launcher and the games. Games removed
from `rom/` are also removed from the Pi, but their saves are kept.

## Trying the Pi setup on a Mac

This installs Raspberry Pi OS and everything above in a QEMU virtual machine.
It needs Docker, an Apple silicon Mac and `brew install qemu`.

1. Run `./scripts/deploy-to-virtual-pi.sh`. Run it again to update.
2. Run `./scripts/run-virtual-pi.sh`.

The virtual machine doesn't show how fast a Pi 3 is, and it uses a generic
Linux kernel and display instead of the Pi's own. Delete `target/virtual-pi` to
start over.

## Credits

- [RetroArch](https://github.com/libretro/RetroArch) and
  [PCSX-ReARMed](https://github.com/libretro/pcsx_rearmed) run the games
- [PSX1G1B1C1D](https://github.com/UnluckyForSome/PSX1G1B1C1D) by
  UnluckyForSome: box and disc art
- [psx-covers](https://github.com/xlenore/psx-covers) by xlenore: covers matched
  by serial number
- [libretro-database](https://github.com/libretro/libretro-database): game names,
  years and genres

Game titles and cover art belong to their respective owners.
