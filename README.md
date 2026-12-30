# Brick Rigs Split Screen 0.1.4 (experimental)

An experimental native mod for Brick Rigs 1.11.x using BrickRust / Brickworks.

## Features

- Main-menu Split Screen launch entry (it enters the existing Quick Game flow).
- **F8 settings panel** for enabling/disabling split screen and choosing horizontal or vertical layout.
- Player 1 keyboard/mouse; first connected gamepad routed to Player 2.
- Local player creation, Brick Rigs input-mapping call and an attempted second vehicle spawn/possession.
- Retry setup after map load while player/controller/pawn objects are being created.

## What changed in 0.1.4

The previous proxy tried to load `brickworks.dll` synchronously inside its own `DllMain`. This build defers that load to a worker thread, after the Windows DLL loader lock is released. It also loads the runtime with `LOAD_WITH_ALTERED_SEARCH_PATH`, and records the exact target path, file existence and Windows error code if loading fails.

## Install

1. Close Brick Rigs.
2. Extract the outer GitHub Actions artifact, then extract the inner `BrickRigs-SplitScreen-Install.zip`.
3. Run `Install-SplitScreen.bat` from the extracted package. Enter your Brick Rigs installation root when prompted. It creates a backup of replaced files first.
4. Start Brick Rigs and press **F8**.
5. Enable split screen, choose a layout, press Apply, then start a standalone Quick Game with the gamepad connected.

## Logs

- `BrickRigs/Binaries/Win64/brickworks_loader.log` — XInput proxy startup, actual `brickworks.dll` path, whether the file exists and the Win32 error code from the load attempt.
- `brickworks.txt` in the Brick Rigs installation root — Brickworks runtime and mod messages after `brickworks.dll` successfully loads.

If only `brickworks_loader.log` exists and it reports a Brickworks load error, send that file. If `brickworks.txt` exists too, send both.

## Important status

GitHub Actions verifies the Windows x64 build and ZIP packaging. It cannot verify live Brick Rigs runtime behavior. The F8 panel is a separate Windows settings window, not an Unreal UMG page. The main-menu entry currently reuses Quick Game. Second-player controller, vehicle, viewport and input behavior still require an in-game test. This is for standalone/local play only.
