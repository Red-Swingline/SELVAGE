# SELVAGE

![SELVAGE title screen: a small lit square between two tears, MEND and CUT](docs/title.png)

*You were part of something. You tore yourself loose.*

A small, free horror game about a loose thread. The dark can be touched, your
light is your life, and whoever you were last time walks beside you. No
tutorial. For PC and Nintendo Switch homebrew.

![Giant scissors line up and cut across the room](docs/shears.gif)

| | |
|---|---|
| ![A wall of dark with eyes in it chases the player](docs/tide.png) | ![Two long blades turn like clock hands](docs/hours.png) |
| **Run.** | **Loud noise turns them back.** |
| ![A pulse lights the room and leaves a husk behind](docs/husk.png) | ![Three knots with beads hold the exit shut](docs/count.png) |
| **Leave one behind. You always do.** | **Count fast.** |
| ![The light is out and eyes close in](docs/dark.png) | ![The scissors aim along a red line over earlier cuts](docs/shears.png) |
| **Don't stand still.** | **These are what I used.** |

**[Download](https://github.com/Red-Swingline/SELVAGE/releases/latest)** for
Nintendo Switch homebrew (`selvage.nro`) or Linux (`SELVAGE-x86_64.AppImage`).
What changed: [changelog](CHANGELOG.md).

## How this happened

I write Rust and use Claude every day in my day job, on some rather complex
products. Over Christmas weekend 2026 I was messing around with my original
Switch and wanted to see what Claude and I could come up with. It turned out to
be a rather fun game.

## Playing

You are a loose stitch in a cloth that is coming apart. It is dark. You can fall
four times before you start over; what you find can buy you more.

| | Move | Dash | Pulse | Sneak | Pause |
|---|---|---|---|---|---|
| **Keyboard** | WASD / arrows | Space | E / J | hold Shift | Esc / P |
| **PC gamepad** | Left stick | A | B / right trigger | LB / left trigger | Start |
| **Switch** | Left stick / D-pad | A | B / ZR | L / ZL | + |

Pause to change sound, shaking, rumble and language (push the stick), or to leave: your life
waits on the title screen. Nothing else explains itself. Spoilers are below.

    cargo run --release                 # play on PC
    cargo run --release -- --room 5     # jump to a room (0-23, 24-31 for second layouts); add --cut for that path
    cargo test                          # rules, room checks, full playthroughs
    SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy cargo run --release -- --shots shots
    ./build-switch.sh                   # make selvage.nro (needs Docker)
    ./build-appimage.sh                 # make the Linux AppImage (needs Docker)

Saves: `~/.local/share/selvage/save.bin` on PC, `/switch/selvage/save.bin` on Switch.

## Design (spoilers)

- **Two paths**, picked on the title screen. MEND: your echo is company. CUT: less
  light, kills feed you, your pulse is a blade up close, and your echo hurts to
  touch. Each has its own wall text and two endings (four in all).
- **Light** is health, sight and ammunition; the thread at the bottom shows it.
- **Stand still** and the torch dies. Relight it with steady pulses (about five;
  mashing fails). Meanwhile the eyes come closer, and arrive after 14 seconds.
- **Pulse** stuns, shatters needles, kills moths, breaks the First's wind-up and
  unties knots. It costs light and everything hears it.
- **Every room has its own rule**: cloth that unravels behind you, holes to dash
  over, a loom that drags you about, near-total dark, a tide of dark to outrun.
- **Blades** have tempers. Some keep time; some run to the last thing they heard;
  jaws snap at noise; long hands turn back when it is loud.
- **Locks**: knots (pulse), counted knots (in order), knots that sing their order
  (a new one each time), linked knots (each pulse turns its neighbours over too),
  knots that only give while a clock hand is over them, iron (trick a needle into
  shooting it), two plates (your pulse leaves a husk), a reflection that has to
  sit down. No room can trap you: a test bot solves all of them.
- **The shears** wait halfway. Pulse at the pin while they are stuck.
- **Snips** and **needles** hunt noise. **Moths** hunt light and lose you in the
  dark. **Mimics** pose as echoes, but their eyes are open.
- **Echoes**: the last of you to come this way replays beside you, holds plates,
  cuts what it dashes through, and drops light where it died. Nothing
  hears it. On CUT it is red and thorned, and holds a grudge.
- **The First** is your first life, kept forever, and fights in its rhythm. It
  only bleeds when spent, and leaves its own echoes behind as it comes apart. Ending with CUT makes the winner the next First.
- **A fall** resets the room and costs a quarter of your thread for good: the most
  light you can hold goes 100, 75, 50, 25. Whoever fell stays in that room as an
  echo. The fourth fall is death, and death means room one. Everything stops for
  half a second first, so you can see what did it.
- **Spools**, one in each of six rooms (the shears carry one), give a quarter
  back. If you are whole, you carry it and it takes your next fall.
- **Laced corners** in six rooms hold what really happened. Each needs two of you:
  one on each mark at the same moment. Hold sneak on a mark to lie down there. It
  costs a quarter, and that self stays on it. Once read, a corner stays open.
- **She listens.** Needless noise is counted, second by second, for the whole life.
  From the twelfth room on, a loud life is followed, hummed to and ambushed; a
  quiet one finds fewer things awake. The walls say which you are.
- **The cloth changes.** Eight rooms have a second layout, reshuffled with every
  death. Echoes only appear in the layout they walked.
- **A life can be put down** and picked up at the door of the same room. Falls and
  deaths are written down at once.
- No upgrades. Every room must be passable alone; tests
  enforce it.

## Art

Ending paintings (`core/art/`) and the icon were generated with Higgsfield (GPT
Image 2.6). The code was written with Claude. Look at the paintings with
`cargo run --release -- --ending N` (0 mend/mend, 1 mend/cut, 2 cut/mend,
3 cut/cut). Everything else is drawn by code.

## Code

- `core/`: the whole game as `no_std` Rust: rules, visuals, synth, saves.
  Rooms are plain data in `rooms.rs`.
- `pc/`: Rust + SDL2 shell. `ffi/` + `switch/`: C interface and Switch shell.

## Screenshots

The pictures above are the real game, played by the test bot. To make more:
`TAPES=/some/dir cargo test -p game-core tapes -- --ignored` records its button
presses, and `selvage --play TAPE ROOM DIR FROM TO EVERY` plays them back in the
window and saves stills. `selvage --watch TAPE ROOM` plays them at normal speed,
then half speed, with the buttons shown.

## Releases

Set the version in the three `Cargo.toml` files and `switch/Makefile`, write
`docs/release-VERSION.md` and an entry in `CHANGELOG.md`, then push a tag `vVERSION`. GitHub builds the rest.

## License

[GPLv3](LICENSE). Play it, change it, share it; shared versions stay open.
SDL2, bundled with the downloads, is under the zlib license.
