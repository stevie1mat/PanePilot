# PanePilot

[![Watch the 30-second PanePilot demo](docs/demo/panepilot-demo.jpg)](https://github.com/stevie1mat/PanePilot/blob/main/docs/demo/panepilot-demo.mp4)

**[Watch the 30-second demo](https://github.com/stevie1mat/PanePilot/blob/main/docs/demo/panepilot-demo.mp4)** — automatic layouts, restore, and Ask PanePilot with Apple Intelligence.

A local window manager for macOS. PanePilot reads the free space on your displays and keeps every window in it: windows are placed when they open, neighbours grow into space that closes, and nothing is moved unless the geometry allows it.

The window engine and all layout logic are written in Rust. The menu bar item and control panel are native AppKit, driven through `objc_msgSend` from the same Rust process, with a small Swift helper for Apple's on-device model and macOS login services.

![PanePilot control panel](docs/screenshots/page-0.png)

<p align="center">
  <img src="docs/screenshots/panel-tour.gif" alt="The PanePilot control panel pages, on loop" width="820">
</p>

---

## What it does

**Automatic placement.** A new window lands in free space, or the layout makes room for it. Closing a window or quitting an app lets its neighbours grow into the gap. Slivers of empty space between windows are filled by the window that lines up with them, and one command closes gaps all the way to the screen edges.

**Per-display layouts.** Every display is arranged on its own. PanePilot picks an adaptive layout from the display's shape and the number of windows, or you can pin it to columns, rows, or main window with a stack. Window gaps are adjustable from 0 to 16 points.

**Drag and drop.** Drag a window over empty space and let go: it fills that space exactly, stopping at its neighbours. Drop a window onto another and it takes a half of the target, or a third when you drop near the target's edge, while the other keeps the rest. A translucent preview shows the landing spot while you drag.

**Two modifiers.** Hold **Shift** while dropping one window onto another and they trade places and sizes, even across displays. Hold **Command** while dropping and the windows share one spot, cascaded so each shows an edge; the dropped window's old spot is filled by the neighbour that lines up with it, and dragging a window back out closes the edges the rest left behind.

**Swap and reflow.** Hold Shift while dropping one window onto another and the two trade places and sizes, even across displays. Resize any window and the neighbours reflow around it, keeping your edited frame and their far edges. Edges snap to neighbouring edges, halves and thirds.

**Stacks instead of overlaps.** When a display cannot fit every window at the sizes the apps actually allow, the least-used windows are stacked behind each other instead of being squeezed into strips. A single display can use two large stacks side by side, with app icons along the top edge of each stack; clicking an icon raises that window.

**Merge into tabs.** Merge an app's windows into tabs in one window through the app's own Merge All Windows command, where the app supports it. Undo selects the original tabs and detaches them again.

**Spots, layouts and display history.** A spot remembers a window's position for one monitor setup. Save the whole arrangement as a named layout, restore it later, and let PanePilot put windows back when a monitor setup returns. Locked apps and individually locked windows are never moved by automation.

**Learning, within limits.** PanePilot learns how small each app's windows really go, so it stops asking for sizes the app refuses, and it remembers the size you usually give an app so a new window opens near that size. It counts active time, activations, clicks, keys and scrolls to decide which windows deserve the room. Counts only: screen contents and typed text are never recorded, and learned data can be cleared from the menu at any time.

**It asks before it remembers.** Place a window by hand a few times in the same spot and PanePilot offers to save that spot for the current monitor setup — "Always put Mail here?" — with a Yes and a No thanks. It never turns a placement into a spot on its own, and a declined offer is not repeated.

**Ask PanePilot.** Describe an arrangement in words — "put Finder and Code next to each other", "make room for my browser". Apple's Foundation Models turn the request into a structured command, which the Rust parser validates before anything is executed. Window management works whether or not the model is ready.

**Undo and recovery.** Every automatic change can be undone, the original frames from before the session's first change can be restored in one step, and recovery frames are written to disk before windows move.

**Checked after it lands.** After a layout, PanePilot compares the frames each app actually took. If an app refused its size and now covers a neighbour, the previous layout is restored and the app's real limit is remembered for next time.

**Hands off what you just touched.** A window you moved by hand is left alone by automation for two minutes, so a deliberate placement is not undone by the next layout pass.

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
