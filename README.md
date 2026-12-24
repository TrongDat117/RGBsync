# RGBsync

**English** · [Tiếng Việt](README.vi.md)

A Windows app that syncs the **motherboard, RAM and graphics card** lighting and monitors sensors (CPU, GPU, RAM, drives) for one specific rig. Written in **Rust + [GPUI](https://www.gpui.rs/)** (the UI framework behind Zed), with an AORUS-style "mecha" interface: black and orange, chamfered panels, real product photos.

It replaces the lighting part of GIGABYTE Control Center: light (~70 MB RAM, close to 0% CPU when the lighting is static), a single exe, runs quietly in the system tray.

> The first version was written in Python (pywebview), with the app shell modeled on [GLACIS](https://github.com/hieu101193-eng/GLACIS). The Rust version in `rgbsync-rs/` is the main one; the Python code in the repo root is kept for reference only.

## Supported hardware

Built and tested on exactly this rig:

| Device | Chip / interface | Notes |
|---|---|---|
| **Gigabyte B760M AORUS ELITE WIFI6E D4 GEN5** motherboard | RGB Fusion 2, ITE IT5711, USB HID `048D:5711` | ARGB headers D_LED1–4 (detects which ones exist) + 12V RGB header |
| **4× ADATA XPG SPECTRIX D41 DDR4** RAM | ENE `AUDA0-E6K5-0101` over SMBus (Intel i801) | 8 LEDs per stick, needs PawnIO + Admin |
| **AORUS RTX 5060 ELITE 8G** graphics card | GPU internal I2C via NVAPI, address `0x75` | 6 hardware zones (3 fans, side LED, backplate) |
| **Intel i5-14600K** CPU | MSR via PawnIO | Package temperature |
| Board fan headers | ITE IT8689E SuperIO via PawnIO LpcIO (read-only) | RPM per header (CPU_FAN = AIO pump here) |
| NVMe / SATA drives | `IOCTL_STORAGE_QUERY_PROPERTY` | Temperature, NVMe health (SMART) |
| **Thermalright Frozen Warframe SE** AIO screen | USB HID `0416:5302`, 320×240 | Custom dashboard, image / GIF |

Other boards, RAM or cards may work if they use the same chips (IT5711/IT8297, ENE, Gigabyte RTX 50), but this is untested.

## Features

### Lighting
| Mode | How it runs |
|---|---|
| **Chip effect** | The chip runs it by itself (static, breathing, flash, color cycle, wave). No CPU cost. *Save to board* keeps the effect even when the app is closed |
| **Direct** | The app drives every LED on the ARGB strips: rainbow, spectrum, breathing, flash, two-color gradient; ~20 frames per second |
| **Temperature** | Color moves from cold → hot with the GPU, CPU or whichever is hotter |
| **Off** | Everything off (RAM uses black, never the chip's OFF mode) |

- **Per-zone control**: each ARGB header on the board, the 12V header, and each fan / side LED / backplate on the card can follow the global mode or run its own color, effect and speed.
- **Identify**: click a zone and it flashes white for ~2.6 s so you can see where it is in the case.
- Live preview on photos of the board, the card and the 4 RAM sticks (real photos, the diffuser changes color with the lighting).

### Sensors
- CPU: load, clock, package temperature (bar turns green / yellow / red at 70 / 85 °C).
- GPU (NVML): temperature, load, fan, power, clock, VRAM.
- RAM: usage, top 5 memory users, per-stick temperature (if the sticks have a TSOD sensor).
- Drives: temperature, NVMe health (% life used, spare, power-on hours, TB written, errors), space per volume.
- Board fans: RPM of every connected header (read-only from the IT8689E, never touches fan control); network down / up.
- Temperature chart for the last 10 minutes.

### Cooler screen (Thermalright Frozen Warframe SE)
- Drag-and-drop editor with a live 1.5× preview: move, resize (handle in the corner), snap guides to screen edges and other components, undo / redo.
- Side panel in three tabs: **Widget** (position, size, rotation, style, data, label, text, font), **Presets & layouts**, **Screen settings**.
- Fine control per widget: X / Y / width / height fields you can drag sideways or scroll over, number size and label size (30–300%), number / label / ring colours (palette or any hue), font (built-in, Windows or any installed font), weight and italic, show or hide label and unit, inner-ring source for the dual ring.
- Ctrl + click (or Ctrl+A) selects several widgets to move, resize and edit together; hold Shift while resizing to keep the ratio; R / Shift+R rotates.
- Keyboard: arrows nudge (Shift ×10), Ctrl + arrows resize, C / V centre, `[` `]` change layer, Tab cycles widgets, Ctrl+D duplicate, Delete remove, Ctrl+Z / Ctrl+Y undo / redo.
- 26 ready-made screens sized for the 3.5" panel (big numbers, at most ~5 widgets each), picked from thumbnails: twin neon, big number, 6-tile grid, big half dial, speedometers, dual ring, combat HUD, aurora, analog clock, radar, embers, matrix, image / GIF ...; 6 colour palettes.
- 12 component types, each with its own styles: gauge (arc, ring, half, LED blocks, neon, dial, dual ring), number (label, big, HUD frame, colour tile), bar, graph (10 min history), clock, date, part name, text, panel, animated background (aurora, color flow, radar, embers, matrix, stars, fire, plasma, nebula, galaxy), decoration (HUD corners, tech grid, honeycomb, scanline, spinner, divider), image / GIF.
- Data: CPU / GPU / RAM / drive temperature, load, clocks, GPU power / fan, VRAM, RAM in GB, network down / up.
- Text fields work with the Windows input method (Vietnamese via Unikey / IME).
- Save layouts in the app, export / import them as `.json`, auto-rotate between screens every 10–60 s.
- Overheat alert: flashing red border and a banner when CPU / GPU pass a set limit.
- Auto screen off when the PC is locked, after N minutes idle, or at night.
- Everything is drawn by the app itself (no vendor assets); ~0.05% CPU at idle, ~10 fps for animated backgrounds.

### App
- System tray; closing the window hides it to the tray; single instance.
- Yields to Gigabyte Control Center: while GCC (or RGB Fusion) is running the app stops writing the board, RAM and card lighting so the two don't fight, shows an amber "Yielding lighting to GCC" badge, and re-applies its own lighting a few seconds after GCC quits. Can be turned off in Settings.
- Start with Windows via Task Scheduler (highest privileges, no UAC prompt at boot).
- Vietnamese / English (switch in Settings; the first run follows the Windows display language).
- Light / dark theme; Chakra Petch font.
- On the home page, click the board / card / RAM photo to jump to its lighting, or a sensor row to jump to Sensors.
- Built-in help: press **F1** (or the **?** button in the top bar) on any page. It opens on that page's topic and also covers all keyboard shortcuts and common problems (board not connected, lights fighting with GCC, RAM not changing colour, cooler screen stripes ...). Esc closes it.

## Installation

### Requirements
- Windows 10/11 x64.
- [PawnIO](https://pawnio.eu/) (signed driver used for SMBus and MSR): `winget install namazso.PawnIO`. Without PawnIO the board and card lighting still work, but RAM lighting, CPU temperature and RAM temperature are unavailable.
- NVIDIA driver (for card lighting and GPU sensors).
- **Turn off the lighting part of GIGABYTE Control Center** (or uninstall it). Two apps writing to the same chip will fight each other.

### Build from source
Requires [Rust](https://rustup.rs/) (stable, edition 2024) and the MSVC Build Tools.

```powershell
cd rgbsync-rs
cargo build --release
```

Output: `rgbsync-rs\target\release\rgbsync.exe` (icon, fonts, images and PawnIO modules are all embedded in the exe).

### Product photos
The repo **does not include product photos** (they belong to Gigabyte and TechPowerUp). Without them the app still builds and runs; the photo areas are just empty (the build prints a `Thiếu assets/...` warning). To get the photos, put these files in `rgbsync-rs/assets/` and rebuild:

| File | Content | Suggested size |
|---|---|---|
| `board_top.png` | Top-down photo of the board, transparent background | ~1000 px wide |
| `card_front.png` | Front of the card (3 fans), transparent background | ~900 px wide |
| `gpu_halo.webp` | Animated card + fan light rings (animated WebP) | 480×200 |
| `ram_d41.png` | One RAM stick straight on, transparent background; the top diffuser band and the two corner triangles semi-transparent (~22%) so the LED color shows through | 440×148 |

`tools/ram_photo.py` straightens an angled RAM photo into a `ram_d41.png` in the format above (adjust the 4 corner coordinates in the script for your photo).

### Running
The app asks for Admin when it opens (needed for PawnIO). Turn on *Start with Windows* in Settings to create the `RGBsync-rs` task that starts it hidden at sign-in.

| Argument | Effect |
|---|---|
| `--tray` | Start hidden in the tray |
| `--quit` | Close the running instance |
| `--no-admin` | Run without Admin (no RAM lighting, no CPU / RAM temperature) |
| `--page home\|led\|sensors\|settings` | Open a specific page (for screenshots / UI testing) |

Config and log live in `%APPDATA%\RGBsync\` (`config.json`, `rgbsync-rs.log`; the log rotates past 1 MB).

## Hardware notes (learned the hard way)

- **Board (IT5711)**: the chip does not run the Wave effect (the LEDs go dark), so choosing Wave makes the app draw a rainbow in direct mode instead. When any header is customized the app has to drive it too, so it can't be saved to the chip.
- **RAM (ENE over SMBus)**:
  - At power-on all 4 sticks sit at address `0x77`; the app moves each stick to `0x70–0x73` (same as OpenRGB, lost at power-off).
  - The i801 bus via PawnIO rejects block writes → bytes are written one at a time. SMBus is slow, so the RAM uses the chip's built-in effects.
  - **Never use mode 0 (OFF)**: it writes `FF` into `0x8023–0x8027` and locks the LEDs dark until the power is cut. "Off" = black; if that range is found as `FF`, the app writes back `00 00 05 00 00`.
  - Every bus access goes through the `Global\Access_SMBUS.HTP.Method` mutex shared with HWiNFO, LibreHardwareMonitor, etc.; if another app is holding the bus, the app skips that round instead of cutting in.
- **Card (NVAPI I2C `0x75`)**: 64-byte packet `12 01 mode speed bright R G B 0 zone`, write-only, never reads `0x75`, never saves to the card. UI zone → hardware zone: left fan 1, middle fan 2, right fan 0, side LED 3, backplate 5.
- **RAM temperature**: reads the TSOD sensor (JEDEC TSE2004, `0x18–0x1F`, register `0x05`), read-only. Sticks without a TSOD show "—".

## Source layout

```
rgbsync-rs/
  build.rs            embeds the icon (resource id 1) for the window, taskbar, tray; picks photos or placeholders
  src/main.rs         entry point: Admin, single instance (TCP 127.0.0.1:47418), tray, GPUI window
  src/engine.rs       3 lighting threads (board / RAM / card), modes, temperature, identify
  src/config.rs       JSON config, log, color helpers
  src/i18n.rs         Vietnamese → English translation table
  src/fusion2.rs      RGB Fusion 2 driver (HID feature report 0xCC)
  src/ene_ram.rs      ENE RAM LED driver over SMBus
  src/gpu_led.rs      Gigabyte RTX 50 card LEDs via NVAPI I2C
  src/pawnio.rs       PawnIOLib: IntelMSR + SmbusI801 modules, LpcIO
  src/superio.rs      board fan RPM from the ITE IT8689E (read-only)
  src/sensors.rs      CPU/RAM (sysinfo), GPU (NVML), CPU temp (MSR), RAM temp (TSOD), network
  src/disks.rs        drives: temperature, NVMe SMART, volumes
  src/lcd.rs          cooler screen: USB protocol, image / GIF decoding, screen thread, rotation, schedule
  src/lcd_draw.rs     draws the 320×240 frame: components, styles, palettes, ready-made screens
  src/ui.rs           GPUI shell: theme, mecha panels, app state, top bar, render
  src/ui/widgets.rs   shared widgets: panels, sensor rows, charts, RAM photo, pickers
  src/ui/home.rs      home page: quick controls, live board / card / RAM pictures
  src/ui/led.rs       LED page: chip effects, animations, temperature, per zone
  src/ui/sensors_page.rs  sensors page: CPU, GPU, RAM, drives, fans, network
  src/ui/settings.rs  settings page
  src/ui/lcd_page.rs  cooler screen editor
  src/ui/lcd_text.rs  text input field (Windows IME)
  src/ui/help.rs      F1 help overlay (topics per page, shortcuts, troubleshooting)
  src/icons.rs        SVG icons
  assets/             Chakra Petch font (OFL), app icon, empty placeholders for product photos
  pawnio/             signed PawnIO modules (IntelMSR, SmbusI801, LpcIO), LGPL-2.1
tools/
  make_icon.py        draws the app icon (assets/app.ico)
  ram_photo.py        straightens a RAM photo to a front view and cuts out the diffuser
  ram_dump.py         dumps RAM registers for diagnosis (read-only, needs Admin)
  compose.py, fit*.py build the card image and fit the fan light rings
*.py, web/            old Python version (pywebview), reference only
PRODUCT.md            UI design direction
```

## Credits

- LED protocols based on [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) (RGB Fusion 2, ENE SMBus, Gigabyte RTX 50) and [GLACIS](https://github.com/hieu101193-eng/GLACIS).
- [PawnIO](https://github.com/namazso/PawnIO) and its [modules](https://github.com/namazso/PawnIO.Modules) by namazso (modules: LGPL-2.1). Fan register layout from [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor).
- Cooler screen protocol from [linux-thermalright-lcd-control](https://github.com/rejeb/linux-thermalright-lcd-control) (Apache-2.0).
- [Chakra Petch](https://fonts.google.com/specimen/Chakra+Petch) font, SIL Open Font License (`assets/fonts/OFL.txt`).
- Product names and images belong to Gigabyte / AORUS and ADATA / XPG. Personal project, not affiliated with any of them.

## License

[MIT](LICENSE). The app writes directly to the lighting controller chips. Using it on other hardware may misbehave; use at your own risk.
