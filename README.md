<p align="center"><img src="assets/lj-buddy.png" width="96" alt="LJ Buddy"></p>

# LJ Buddy

**A lighting console you can understand on day one.** LJ Buddy controls lights over DMX: patch your fixtures,
pick them, set them, store what you see and play it back. It is part of [JayBuddies](https://jaybuddies.vercel.app/),
a family of open apps for sound, lighting and visuals.

> **What LJ Buddy is, and what it is not.** LJ Buddy is not trying to become an industry standard or to replace
> the big consoles. It is a tool that a new user can understand, for small shows, clubs, rehearsals, schools and
> anyone who wants to light a stage without long installations, licenses or complicated setups. If you already know
> a console, its words (Fixture, At, Store, Exec, Preset, Thru) will feel familiar; if you don't, the screen shows
> you what to do next.

**Community:** questions, ideas and show photos on the [JayBuddies Discord](https://discord.gg/CZxsaywpTy).

## Download

Everything is in [Releases](https://github.com/mariance95/lj-buddy/releases):

| Program | File | What you get |
|---|---|---|
| **LJ Buddy** | `LJ-Buddy-Setup-<version>.exe` | The installer. It installs the console and lets you tick the Art-Net Translator and the Fixture Converter too. All three go into one `LJ Buddy` folder with Start menu shortcuts. |
| | `LJ-Buddy-<version>-windows.zip` | The three programs without installing. |
| **Art-Net Translator** | `lj-buddy-artnet-translator.exe` | A single program, no installation, in its own window. |
| **Fixture Converter** | `lj-buddy-fixture-converter.exe` | A single program, no installation, in its own window. |

Windows 10 or 11. The Translator and the Converter draw their window with Microsoft WebView2, which comes with
Windows; on an old Windows without it they open in the browser instead.

## The three programs

### LJ Buddy, the console

The main program. It is made for touch screens as much as for mouse and keyboard: big buttons, its own keypads
and a command line that reads like a sentence.

- **Patch** fixtures from the built-in library or from imported fixture files, each with an ID and a DMX address.
- **Program** with the command line, the attribute controls or four encoder wheels.
- **Store** looks as presets, groups, cues and sequences, and **play** them on executors (faders and buttons).
- **Effects**: dimmer chases, colour mixes and position shapes (circle, figure 8 or your own) with speed, size, phase and wings.
- **Views**: a 2D stage plan and a 3D view with beams and haze, to see the show without the rig.
- **Output**: Art-Net, sACN or USB-DMX interfaces (Enttec DMX USB Pro and its clones, Open DMX), as many universes as you need.
- **Remote**: phones and tablets on the same network can run the console from a browser.

### Art-Net Translator

A bridge for when another program or console sends **Art-Net** and your lights hang on a **USB-DMX** interface:
it listens to Art-Net on the network and drives one or more USB interfaces. It sits in the system tray, shows
each universe live and remembers its setup. More in [`artnet-translator/`](artnet-translator/).

### Fixture Converter

Fixture files come in many formats. The Converter turns fixtures between **FreeStyler** (`.pff`, `.fxt`),
**grandMA2** and **dot2** (`.xml`, `.xmlp`), **Avolites Titan** (`.d4`) and **LJ Buddy** (`.json`), in any
direction, and has a step by step **creator and editor** for a fixture that doesn't exist yet. More in
[`fixture-converter/`](fixture-converter/).

## How to use LJ Buddy

### 1. Patch your fixtures

Open **Setup → Fixtures**. Make a layer (for example "Front"), press **+ Add fixtures** and pick the type, how
many, the first ID and the first DMX address (`universe.address`, like `1.001`). In the address keypad,
**Next Fit** finds the next free address where all the channels fit.

### 2. Connect the output

Open **Setup → Output** and add a universe for every DMX line you use:

- **Art-Net** or **sACN**: pick the network adapter that goes to your nodes.
- **USB-DMX**: pick the interface plugged into the computer.

The bar at the bottom shows how many universes are going out.

### 3. Open your windows

LJ Buddy works in **screens** (the buttons at the top, 1.1 to 1.9). Tap an empty part of a screen to choose a
window: preset pools (Dimmer, Position, Colour, Gobo, Beam…), Groups, Effects, the Fixture or DMX sheet, the
stage views or the executors. Drag a window by its title, resize it from the corner, and use the square in its
title for its options.

### 4. Make a look

Select fixtures and give them values, with the keys on screen or with the keyboard:

```
Fixture 1 Thru 8 At 80        fixtures 1 to 8 at 80
Group 2 At Full               every fixture of group 2 at full
Fixture 1 + 3 + 5 At 50       a few fixtures
Selection Preset 4.2          the selected fixtures take Colour preset 2
```

The **Wheels** (under Command) move the attributes of what is selected: up and down by 1, sideways by 10. Tap a
wheel's value to type it, or right-click it for the keypad.

### 5. Store it and play it

```
Store Preset 4.3              the colour you made becomes Colour preset 3
Store Exec 1.1                what you set becomes a cue on executor 1.1
```

Storing again on an executor adds cues and turns it into a sequence. Executors play with their fader and buttons
(Go, Flash, Temp, Toggle…); right-click or hold one to edit its cues, fades and priority.

### 6. Save the show

The **Save** button (top right): one tap for New, Open, Save and Save as; two taps for a quick backup. A show is
one `.buddy` file, and LJ Buddy also keeps automatic backups (Setup → Backups).

### It always opens where you left it

LJ Buddy saves what is playing every few seconds. If the computer restarts or the program closes in the middle of
a show, just open it again: the splash screen loads the show and the last session, reconnects the Art-Net, sACN
and USB-DMX outputs, and the executors, effects and programmer go on as they were.

### More words for the command line

| Words | What they do |
|---|---|
| `Thru`, `+`, `-` | ranges and lists: `Fixture 1 Thru 10 - 5` |
| `At`, `Full`, `Out` | levels |
| `Store`, `Delete`, `Copy`, `Move`, `Label`, `Edit` | work on pools and executors: `Copy Preset 4.1 At 4.5` |
| `Assign` | puts a group, effect or sequence on an executor, or fixtures into a view: `Assign Fixture 1 Thru 4 View 2` |
| `Page` | changes the executor page: `Page 2` |
| `Park`, `Unpark` | freezes fixtures at their current output |
| `Lock`, `Unlock`, `LockPass` | protects screens, pools, executors or everything (`Lock Global`) from changes |

## Building from source

LJ Buddy is written in Rust with [egui](https://github.com/emilk/egui); the two companions are written in Go.

```bash
cargo run                  # the console
cargo test
trunk serve                # the console in a browser (wasm32)
artnet-translator/build.sh # the Translator
fixture-converter/build.sh # the Converter
```

A tag `vX.Y.Z` builds the installer and publishes a release; the companions use their own tags
(`artnet-translator-vX.Y.Z`, `fixture-converter-vX.Y.Z`).

## License

MIT. See [LICENSE](LICENSE).
