# PanePilot

https://github.com/user-attachments/assets/7e3cd955-faad-4958-9fcd-047862cefc18

A local window manager for macOS. PanePilot reads the free space on your displays and keeps every window in it: windows are placed when they open, neighbours grow into space that closes, and nothing is moved unless the geometry allows it.

The window engine and all layout logic are written in Rust. The menu bar item and control panel are native AppKit, driven through `objc_msgSend` from the same Rust process, with a small Swift helper for Apple's on-device model and macOS login services.

![PanePilot control panel](docs/screenshots/page-0.png)

<p align="center">
  <img src="docs/screenshots/panel-tour.gif" alt="The PanePilot control panel pages, on loop" width="820">
</p>

---

## What it does

### Keeps your workspace in shape

![Before and after diagrams showing automatic placement, resize reflow, and growth into freed space](docs/diagrams/adaptive-workspace.svg)

Open an app and PanePilot finds room for it. Resize a window and its neighbours reflow. Close one and nearby windows grow into the space it leaves. Each display is arranged separately, with adaptive layouts or your choice of columns, rows, or a main window with a stack; gaps are adjustable from 0 to 16 points.

When windows cannot fit at the sizes their apps allow, PanePilot stacks the least-used ones with visible edges and app icons. Click an icon to bring a window forward. **Fill Free Space** expands the focused window; **Close Gaps Now** fills slivers all the way to the screen edges.

### Drag to arrange

A translucent preview shows where your window will land.

| Gesture | Result |
| --- | --- |
| Drop into empty space | Fill the available space, stopping at neighbours |
| Drop onto a window | Split its space in half, or into thirds near its edge |
| **Shift** + drop onto a window | Swap positions and sizes, including across displays |
| **Command** + drop onto a window | Cascade both windows in one spot; fill the space left behind |
| Resize a window | Reflow neighbours and snap edges to nearby windows, halves, or thirds |

A window you move by hand is left alone by automation for **two minutes**. Protected apps and individually locked windows stay put. For apps that support **Merge All Windows**, PanePilot can merge their windows into tabs; Undo detaches the original tabs again.

### Ask in your own words

```mermaid
flowchart LR
    A["Put Finder and Code<br/>next to each other"] --> B["Apple Intelligence<br/>on your Mac"]
    B --> C["PanePilot validates<br/>the command"]
    C --> D["Arrange the windows"]
```

**Ask PanePilot** turns a natural request into a structured action that the Rust parser checks before running. No API key, account, or cloud request. Requires macOS 26 and Apple Intelligence; all window controls work without the model.

### Remember the setup you like

| Remember | Bring back |
| --- | --- |
| **Saved layout** | A named arrangement of your whole workspace |
| **Saved spot** | A window's position for the current monitor setup |
| **Display history** | The arrangement for a monitor setup when it returns |

Repeatedly place a window in the same spot and PanePilot asks **“Always put Mail here?”** before remembering it. You choose Yes or No thanks; a declined offer is not repeated.

PanePilot also learns the minimum sizes apps actually accept and the sizes you usually use. Activity counts help decide which windows deserve space: active time, activations, clicks, keys, and scrolls. Screen contents and typed text are never recorded, and learned data can be cleared at any time.

### Check the result. Keep a way back.

```mermaid
flowchart LR
    A["Save recovery frames"] --> B["Move windows"]
    B --> C{"Did the windows<br/>fit without overlap?"}
    C -->|Yes| D["Keep the layout"]
    C -->|No| E["Restore previous layout<br/>and learn the app's limit"]
```

**Undo Last Action** reverses an automatic change. **Restore Original Layout and Pause** returns to the frames saved before the session's first change and pauses automation. Recovery frames are written to disk before windows move.

---

## How each screen is arranged

Every display is classified from its shape and arranged its own way, with nothing to configure.

| Display | Width | Behaviour |
| --- | --- | --- |
| MacBook, 13" to 16" | under 2000 pt | Two big sides; a window or a stack on each, with app icons along the top edge of a stack |
| Larger screen, iMac or 27" | 2000 pt and up | Windows sit side by side; when the display fills up a window shrinks to 85% of its learned minimum before anything is stacked |
| Ultrawide | 2.2:1 or wider, or 3000 pt | Side by side across the whole width, windows shrink to 80% of their minimum before a stack is used |

While there is still room at those sizes, nothing is stacked. Spots and saved layouts are keyed to the monitor setup, so a display split into two inputs keeps its own layout per input.

> The `Behaviour` page keeps the single-display two-stack mode as a manual override for people who prefer it on a MacBook.

---

## The control panel

| Layouts | Saved spots |
| --- | --- |
| ![Layouts page](docs/screenshots/page-2.png) | ![Saved spots page](docs/screenshots/page-4.png) |

| Protected apps | Usage today |
| --- | --- |
| ![Protected apps page](docs/screenshots/page-3.png) | ![Usage today page](docs/screenshots/page-5.png) |

| Behaviour | Permissions |
| --- | --- |
| ![Behaviour page](docs/screenshots/page-6.png) | ![Permissions page](docs/screenshots/page-7.png) |

The panel is a single native window with no web view. The sidebar switches pages, the status line reports what the last action did, and **All controls** opens the same feature menu as the menu bar item.

## Menu bar

The menu bar icon is the whole app: closing the panel leaves PanePilot running, with no Dock icon.

- **Tidy Windows** — layout every display, honouring locks, spots and learned minimum sizes. **Tidy Windows, Ignoring Spots** does the same without saved spots.
- **Merge … Windows into One**, **Fill Free Space with Focused Window**, **Close Gaps Now (including screen edges)**
- **Forget Learned Minimum Sizes**, **Undo Last Action**, **Restore Original Layout and Pause**
- **Locked Apps** (per app, persisted) and **Lock Focused Window** (until it closes)
- **Spots** — keep every app where it is, save the focused window's spot, use, restore, forget, plus earlier-spot recovery
- **Saved Layouts** — save, restore and delete named layouts
- **Usage Today** — active time and input counts per app, with **Clear Usage Data**
- **Behaviour** — place new windows, grow into freed space, rearrange when needed, fill on drop, split on drop, drag preview, resize reflow, edge snapping, flash new windows, usage learning, least-used stacking, two-stack mode, stack icons, move new windows to another display, restore layout when a display returns, layout mode and window gap
- **Pause All Automation**, **Automatic actions: N · undone or overridden: X%**
- **Open PanePilot at Login**, **Check for Updates**, **Show Log**, **Accessibility Settings**, **Quit PanePilot**

Global shortcuts: **Control–Option–Space** opens the feature menu anywhere, **Control–Option–Return** fills free space with the focused window.

## Ask PanePilot

The text field accepts plain commands (`tidy`, `Safari left`, `arrange Safari and Terminal`, `swap Safari and Terminal`, `save layout work`, `restore layout work`, `fill free space`, `merge Safari windows`, `undo`) and natural language. Natural requests go to Apple's on-device model through the bundled Swift helper, which returns a structured action; the Rust command parser validates every field before it runs. Inference happens off the UI thread with a 60 second bound, and model availability is reported in the panel. No API key, no account, no request leaves the Mac.

## Privacy

PanePilot uses the Accessibility permission, the one macOS requires to move other apps' windows, and nothing else. It never records the screen and never reads what you type. There is no sign-up, no analytics, no advertising and no server to talk to.

Settings, spots, layouts, learned minimum sizes, usage counts and recovery frames live in `~/Library/Application Support/Windowcraft/state.json`. The user-facing log is `panepilot.log`, rotated to `panepilot.previous.log`; original-frame recovery also maintains `original.tsv`.

## Install

Open `dist/PanePilot.app`, or drag the app from `PanePilot-1.0.0.dmg` into Applications. Use one installed copy at a time. Allow **PanePilot** in System Settings → Privacy & Security → Accessibility; the app has a button that opens that panel. Keep the app at a stable location after granting permission — if macOS remembers an older development build, remove that entry and add the current app.

The menu-bar icon opens all controls. Opening the app again brings its panel back.

## Build

Requires Apple Silicon, Xcode and Rust. Rust dependencies are pinned in `Cargo.lock`.

```sh
./scripts/build.sh
$HOME/.cargo/bin/cargo test --offline
$HOME/.cargo/bin/cargo clippy --offline -- -D warnings
./scripts/package.sh
```

`build.sh` compiles the Rust binary, builds the Swift helper, generates the icon and brand mark, writes `Info.plist` and signs the bundle ad-hoc with a stable designated identifier. The Swift step exists because Apple's Foundation Models and `ServiceManagement` APIs are Swift-only; every window operation, layout decision and command parse is Rust.

```
src/main.rs        entry point and CLI (--parse, QA render paths)
src/command.rs     natural-command parser, regions, adaptive layouts
src/geometry.rs    free space, fill, split, snapping
src/model.rs       persisted settings, spots, layouts, usage, minimum sizes
src/mac.rs         AppKit shell: panel, window list, accessibility, tick loop
src/mac/features.rs  arrangement engine, menu, drag/drop, stacks, learning
src/mac/pages.rs     control panel pages
bridge/AppleAI.swift on-device model and login item helper
```

The local build is ad-hoc signed, not notarized. `VALIDATION.md` and `qa/*-results.json` record desktop acceptance evidence; QA fixtures and mouse drivers are development tools and are excluded from the delivered DMG.

## Requirements

- macOS 14 Sonoma or later for window management
- macOS 26 or later with Apple Intelligence for Ask PanePilot; every window control works without it
- Apple Silicon
- Accessibility permission for PanePilot
