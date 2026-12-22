<div align="center">

<img src="assets/icons/ricecalc-128.png" alt="RiceCalc application icon" width="88">

# RiceCalc

**A small calculator with four desktop looks.**

Exact decimal arithmetic, a scientific mode and history. Written in Rust (egui); follows the rice
of [RiceBowl](https://github.com/CopyPasteUser/Ricebowl) and works fine without it.

[Features](#features) · [Install](#install) · [Shortcuts](#shortcuts) · [Skins](#skins) · [Configuration](#configuration)

**Version 1.0** · **Linux** · **X11 and Wayland** · **MIT licensed**

</div>

| Cobalt | Luna |
| :---: | :---: |
| [![RiceCalc in the Cobalt look](docs/screenshots/windows10.png)](docs/screenshots/windows10.png) | [![RiceCalc in the Luna look](docs/screenshots/luna.png)](docs/screenshots/luna.png) |
| **Meridian (macOS-like)** | **Phantom** |
| [![RiceCalc in the Meridian look](docs/screenshots/macos.png)](docs/screenshots/macos.png) | [![RiceCalc in the Phantom look](docs/screenshots/phantom.png)](docs/screenshots/phantom.png) |

<sub>Captures of the running app under RiceBowl, 22 December 2026, with example files.</sub>

## Features

- **Standard mode (exact decimal arithmetic):** built on `rust_decimal` so `0.1 + 0.2 = 0.3`
  with zero floating-point artefacts. Supports `+`, `−`, `×`, `÷`, `%`, `±`, `1/x`, `x²`, `√x`,
  `CE`, `C`, Backspace, chained operations and repeat `=`.
- **Scientific mode:** recursive-descent expression evaluator with operator precedence and
  parentheses `(` `)`. Includes `DEG` / `RAD`, `sin`, `cos`, `tan`, `ln`, `log`, `x^y`, `10^x`,
  `e^x`, `n!`, `π`, `e`, `x²`, `1/x` and `√x`.
- **Memory:** `MC`, `MR`, `MS`, `M+`, `M−` (with `MC`/`MR` honestly disabled when memory is
  empty, and the classic `M` indicator box on the Luna skin).
- **History:** collapsible side panel storing the last 50 calculations; click any entry to
  recall its result, or clear the list.
- **Full keyboard input & Copy/Paste:** digits, operators, parentheses, `Enter`, `Backspace`,
  `Delete`, `Escape`, `Ctrl+C` / `Ctrl+V` (paste accepts both `.` and `,` decimal separators).
- **Live dark mode:** follows the desktop's XDG Portal `org.freedesktop.appearance color-scheme`
  via `gdbus monitor` (`PR_SET_PDEATHSIG` + killed on drop), with `gsettings` and `GTK_THEME`
  fallbacks; explicit Light/Dark wins. Luna stays light, like Windows XP.
- **English & German UI:** follows `LC_ALL` / `LC_MESSAGES` / `LANG` or manual choice; German uses
  formal "Sie", decimal comma `,`, and `Strg` / `Umschalt` / `Entf` shortcut labels. A unit test
  enforces that every UI string has a German translation.
- **Accessibility & Identity:** AccessKit names on every button; original blue Riceware-family
  icon (`assets/icons/`, SVG + small SVG + 16–256 px PNGs); Wayland app id `ricecalc` matching
  `ricecalc.desktop`.
- **Fast startup:** fonts and the initial portal check run off the first frame (~65 ms median
  to first frame on live Wayland in release mode).

## Install

**Finished program (Linux x86_64):** download the archive from
[Releases](https://github.com/CopyPasteUser/Ricecalc/releases/latest), unpack it and run
`./install.sh`. It installs for your user only; no root rights and no Rust needed.

**From source:** needs a current [Rust toolchain](https://rustup.rs/).

```bash
git clone https://github.com/CopyPasteUser/Ricecalc.git
cd Ricecalc
./install.sh     # cargo install to ~/.cargo/bin, desktop entry and icons in ~/.local/share
ricecalc
```

Develop with `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.

## Shortcuts

Labels show `Ctrl` (German UI shows `Strg` / `Umschalt` / `Entf`).

| Shortcut | Action |
| :--- | :--- |
| `0–9`, `.` / `,`, `+ - * /` | Enter digits and operators |
| `( )`, `^`, `%` | Parentheses, power (Scientific), percent |
| `Enter` / `=` | Equals (repeat `=` repeats last operation) |
| `Backspace` | Delete last character |
| `Del` | Clear entry (`CE`) |
| `Esc` | Clear all (`C`) |
| `Ctrl+C` / `Ctrl+V` | Copy / Paste |
| `Ctrl+1` / `Ctrl+2` | Standard / Scientific mode |
| `Ctrl+H` | Toggle history panel |
| `F1` | Keyboard shortcuts |
| `Ctrl+Q` | Quit |

## Skins

- **Cobalt** ("Windows 10" in the theme menu): Calculator app style — flat modern keypad, mode switcher, memory row, blue
  `=` button, vector Backspace icon and collapsible History panel. Complete light and dark palettes.
- **Luna**: XP `calc.exe` style — beige menu bar (`Edit` / `View` / `Help`), sunken white
  display, sunken `M` box, 3D bevel raised buttons with blue digits and dark-red operators. Stays
  light, like XP.
- **Meridian (macOS-like)**: macOS Calculator style — round circular buttons, double-wide pill `0`,
  warm orange operators (`÷`, `×`, `−`, `+`, `=`) and crisp light/dark palettes.
- **Phantom**: original red, black and white comic look with its own title bar, window buttons and
  slanted controls.
- **System**: follows the active RiceBowl rice live: explicit `RICEBOWL_RICE` / `RICEBOWL_THEME`,
  then `base_theme` from `RICEBOWL_RICEFIELD_THEME_FILE`, then `RICEBOWL_DE_RECIPE`, falling back
  to Cobalt.

## Configuration

Settings live in `~/.config/ricecalc/config.toml` (skin, language, appearance, mode, angle unit,
history visibility).
Environment overrides: `RICEBOWL_RICE=<windows10|luna|macos|phantom>` selects a skin;
`RICEBOWL_COLOR_SCHEME=prefer-dark` requests dark mode while Appearance is set to Automatic.

## Limits

The skins are original drawings that imitate the layout and colours of their models. They do not
use any Microsoft or Apple assets, fonts or logos, and they are not pixel-exact copies.
Window title bars and buttons come from the compositor, except in Phantom, where RiceCalc draws its own.
While Standard mode uses exact decimal arithmetic (`rust_decimal`), Scientific mode evaluates
expressions in `f64` formatted to 12 significant digits. Programmer, date-calculation and unit
converter modes are not included in v1.

<details>
<summary><b>Dependencies</b></summary>

No GTK dependency is pulled in.

- `eframe` / `egui` 0.33 (`glow`, `x11`, `wayland`, `accesskit`) — matches Ricepaper and RiceView.
- `rust_decimal` 1 — exact base-10 arithmetic for Standard mode.
- `libc` 0.2 — `PR_SET_PDEATHSIG` for the `gdbus monitor` child in `system_scheme.rs`.
- `serde` / `toml` — configuration persistence.

</details>

## Riceware

RiceCalc is part of the Riceware suite for [RiceBowl](https://github.com/CopyPasteUser/Ricebowl):
[RiceField](https://github.com/CopyPasteUser/Ricefield) · [Taskotto](https://github.com/CopyPasteUser/Taskotto) · [Ricepaper](https://github.com/CopyPasteUser/Ricepaper) ·
[RiceView](https://github.com/CopyPasteUser/Riceview) · [RiceBale](https://github.com/CopyPasteUser/Ricebale) · [RiceSack](https://github.com/CopyPasteUser/Ricesack)

## License

RiceCalc is independent of Microsoft and Apple. All bundled graphics are original.
MIT licensed.
