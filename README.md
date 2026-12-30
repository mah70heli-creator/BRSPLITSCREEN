# Brick Rigs Split Screen 0.1.3 (experimental)

An experimental native mod for the Brick Rigs 1.11.x line, built against the BrickRust / Brickworks API.

## Features

- Adds a **Split Screen** launch entry to the main menu. It starts the existing Quick Game flow with split screen enabled.
- Press **F8** at any time to open the separate Split Screen settings panel.
- The F8 panel enables/disables split screen and changes the layout between horizontal (top/bottom) and vertical (left/right).
- Player 1 is reserved for keyboard and mouse. The first connected gamepad is assigned to Player 2.
- The mod uses Brick Rigs' local-player creation flow, adds the game's player input mapping, and attempts to spawn an unlocked second vehicle for Player 2.
- Setup retries as player/controller/pawn objects are created after map load.

## Logging and loader diagnostics

The build now writes two different logs:

- `Brickworks.txt` in the **Brick Rigs installation root**. It contains the loader's mod scan and the mod's `Split Screen:` messages.
- `brickworks_loader.log` beside `xinput1_3.dll`, normally `BrickRigs/Binaries/Win64/brickworks_loader.log`. It confirms whether the XInput proxy was loaded and whether it successfully loaded the adjacent `brickworks.dll`.

If `brickworks_loader.log` does not appear at all after launching the game, the game is not loading the supplied XInput proxy. If it says `brickworks.dll loaded` but there is no `Brickworks.txt`, send the loader log; the issue is in the Brickworks initialization path. If `Brickworks.txt` exists, send both logs.

## Install

1. Close Brick Rigs.
2. Back up existing `BrickRigs/Binaries/Win64/brickworks.dll`, `xinput1_3.dll`, and any existing mod DLLs.
3. Extract the **inner** `BrickRigs-SplitScreen-Install.zip` from the downloaded Actions artifact into the Brick Rigs installation root, preserving folder structure.
4. The installed layout should look like this:

```text
Brick Rigs/
├── brickworks/
│   └── brickrigs_splitscreen.dll
├── BrickRigs/
│   └── Binaries/
│       └── Win64/
│           ├── brickworks.dll
│           └── xinput1_3.dll
├── libgcc_s_seh-1.dll
└── libwinpthread-1.dll
```

The runtime libraries are also copied beside the game binaries to cover Windows DLL dependency resolution.

Start Brick Rigs, press **F8** to open the panel, choose the layout and enable split screen, then start a standalone Quick Game. Connect the gamepad before launching the match.

## Important limitations

This release is compile-verified, not yet validated in a live Brick Rigs session. The Split Screen main-menu entry currently starts the native Quick Game flow rather than opening an Unreal UMG settings page; the F8 settings panel is a separate Windows overlay. The exact menu widget names, vehicle unlock reflection, and final player possession/display behavior still require an in-game test. The mod is for standalone/local play only, not online multiplayer.

## Build

GitHub Actions builds the mod, Brickworks runtime and diagnostic XInput proxy for `x86_64-pc-windows-gnu` and uploads the `BrickRigs-SplitScreen-Install` artifact.
