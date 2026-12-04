# Window behaviour pass — 2026-12-04 (branch feature/window-behaviour)

- Added Command-drop stacking: windows share one spot, cascaded by 24 points so each shows an edge, the dropped window's old spot is filled by the neighbour that lines up with it, and dragging a window back out re-tiles the rest.
- Drops near an edge of the target now take a third; drops toward the middle still split in half. Shift-drop still swaps. The drag preview uses the same geometry as the drop.
- Arrangement classifies each display (laptop under 2000 points, larger screen, ultrawide by aspect or width) and lets windows shrink to 85% or 80% of their learned minimum before a stack is used.
- A new window is placed near the size last given to that app. A manual placement repeated three times offers to become a spot for the current monitor setup, with a Yes and a No thanks; declined offers are stored and not repeated.
- A window placed by hand is treated as protected by automation for two minutes, alongside locked apps and windows.
- Layouts are verified against the frames apps actually took; if a constrained window covers a neighbour the previous layout is restored and the app's real limit is kept for the next pass.
- The bundle now declares `LSMinimumSystemVersion` 14.0 and the Rust binary is built with `MACOSX_DEPLOYMENT_TARGET=14.0`. The Swift helper still targets the host SDK because Apple Foundation Models are macOS 26 only; when the helper cannot run, the panel says so and every window control keeps working.
- `cargo test --offline`: 15 passed. `cargo clippy --offline -- -D warnings`: passed. `scripts/build.sh`: passed, bundle signed and `LSMinimumSystemVersion` confirmed as 14.0, own-window render path still writes a screenshot.
- Not verified in this pass: the new pointer interactions (Command-drop, third drops, spot prompt buttons, two-minute grace) were not exercised on a live desktop. They are covered by geometry, stack-grouping and display-profile unit tests only.

# Desktop validation — 2026-12-03

Used System Events UI automation to reproduce and fix the reported Accessibility failure.

- Existing Settings entry showed Windowcraft enabled, but the Finder-launched app rejected Tidy. Restart and toggling the existing entry did not resolve it.
- A direct command-line smoke test reported access, demonstrating that inherited command-line authorization was not sufficient evidence for the GUI app.
- Rebuilt with an explicit identifier-based designated requirement for this local ad-hoc development app. Removed the stale Windowcraft entry through Settings and added the exact current bundle through the normal app picker, then restarted Windowcraft.
- Clicked the actual Tidy Windows button: `Arranged 7 windows. Automatic placement is on.` Read application positions and sizes through System Events after the action.
- Clicked the actual Undo button: `Restored 7 windows (7 saved). Automatic placement paused.` Left automation paused after testing.
- Removed the unconditional Settings redirect from the failure branch. Settings now opens only through its explicit button/menu item.
- Rust tests: 3 passed. Clippy with warnings denied: passed. Bundle signature verification: passed.

The signing change is intended to keep local development identity stable; permission retention across a future changed executable has not yet been tested. The app remains ad-hoc signed, not Developer ID signed or notarized.

## Resize, original restoration and AI integration

- Added stable-frame detection for manual resize/move and reflow around the edited window. Applied frame sizes again after moving to avoid clipping against the old screen edge.
- Original snapshot is independent of automatic reflow/Undo history and is persisted before moving windows. Matching uses Accessibility identity before title/app fallback. Restore Original pauses first, checks the actual resulting frames and retains recovery data when frames do not match.
- Desktop regression script `qa/desktop.py` captures original frames, clicks Tidy, resizes Finder, waits for neighbor reflow, clicks Tidy again, pauses and restores. Evidence is `qa/desktop-results.json`.
- Bundled Apple FoundationModels helper compiles and returns the actual model availability. On this Mac it reports `appleIntelligenceNotEnabled`; on-device inference cannot be validated until Apple Intelligence is enabled. No remote AI service is used. Natural requests use structured model generation and are validated by the Rust command parser before execution. UI work and geometry remain in Rust, with a Swift helper for Apple's Swift-only model interface.

## Full current desktop check

- Reopened the hidden control panel through the menu-bar command.
- Tidy arranged 4 windows; resizing Finder reflowed 3 neighbors. Repeated Tidy followed by pause and Restore Original produced no coordinate/size mismatches against the initial four-window snapshot.
- Opened a temporary Finder window using its standard keyboard shortcut: automatic placement updated to 5 windows. Closed that test window: updated back to 4.
- Paused automation, resized one Finder window, and checked all other frames: only the manually edited Finder window changed.
- Restore Original restored the four surviving original windows exactly; the fifth saved window had been intentionally closed by the test. Automation was left paused and the panel open.
- Ask AI was clicked with `make room for Finder`. It correctly displayed `modelNotReady` from the real Apple model. Apple Intelligence is now enabled, but inference remains blocked while the model prepares.
- Evidence: `qa/desktop-results.json`, `qa/lifecycle-results.json`. Four Rust tests, Clippy and bundle signature verification passed.
- Direct Finder AppleScript creation stalled and was cancelled; the successful lifecycle test used Finder UI keyboard controls instead.

## PanePilot release and modern control panel

The product and project were renamed to PanePilot. The existing designated bundle identity and Application Support location are retained for permission and state compatibility. Visible app titles, menu labels, executable, icon resources and installer use PanePilot.

Final modern UI was captured from the app's own native window (`qa/modern-panel.png`) and inspected for contrast, spacing, card rendering and text clipping. The sidebar All Controls action opened the actual native feature menu. Live PanePilot buttons were enumerated through Accessibility; Tidy arranged two current windows, Restore Original restored both, and automation was confirmed paused afterward. Evidence: `qa/modern-ui-results.json`.

Acceptance evidence from the feature implementation: `qa/full-results.json` (21/21 checks), `qa/extra-results.json` (10/10), `qa/drag-results.json` (3/3), and `qa/persistence-results.json` (6/6). These include real on-device inference and execution, native merge/Undo, actual mouse splitting/swapping/filling, restart persistence and stack-icon activation. Earlier records use the former product name. The final resize regression reflowed six neighbors and restored all seven recorded frames with no mismatches (`qa/desktop-results.json`).

Final renamed Rust package: 11 unit tests passed; warning-free Clippy; strict bundle signature verification and plist lint passed. The local DMG contains only PanePilot.app and the Applications link. This is a local ad-hoc signed release. Geometry tests cover portrait and negative-origin layouts; interactive desktop checks used this Mac's connected display.

## Reference layout and logo revision

Removed the main Home page heading and divider, raised the hero and AI controls by 96 points, and replaced the large text label with an original vector window-pane/pointer mark and PanePilot wordmark. The application icon uses the same mark. Sidebar Home navigation remains available. Native-window capture `qa/reference-panel.png` was visually inspected. The live renamed app confirmed no Home heading and successful Tidy/Restore actions (`qa/logo-ui-results.json`). Strict signature verification passed and the DMG was regenerated.
