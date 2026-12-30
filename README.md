# Brick Rigs Split Screen 0.1.2 (experimental)

An experimental native DLL mod targeting Brick Rigs 1.11.5 through the BrickRust / Brickworks Rust modding API. The uploaded BR-SDK headers target an older game build and are not used.

## What this build does

- Tries to add a **Split Screen** entry to the native main-menu button panel. It uses the existing Quick Game action; the split-screen setup activates automatically after a standalone map loads.
- Enables Unreal's two-player split viewport and horizontal layout.
- Sets `bOffsetPlayerGamepadIds` (Skip Assigning Gamepad to Player 1), reserving human Player 1 for keyboard/mouse and routing the first connected gamepad to human Player 2.
- Uses Brick Rigs' local-player flow: `UGameplayStatics::CreatePlayer(Player1Controller, -1, true)`, followed by the game's `Add input mapping` function on the second controller.
- Finds an unlocked vehicle class from `GameInstance.CarUnlocks`, spawns a second vehicle next to Player 1's vehicle, and possesses it with Player 2's controller.
- Retries setup after map load as later player and pawn objects are constructed, because the map-load callback can occur before Player 1 is ready.
- Refuses to inject a second local player into a world with a network driver.

## Experimental status and limitations

GitHub Actions successfully compiled the Windows DLLs and created the installation ZIP. This package has **not** been validated in a live Brick Rigs session. The current Split Screen menu entry reuses Quick Game rather than opening a separate configuration screen. The menu widget names, reflected CarUnlocks fields, controller input mapping, and second vehicle possession still require in-game testing against the user's exact game build.

The mod only targets standalone/local play. Do not use it as a substitute for network multiplayer. Back up existing files before installation and remove the mod if it causes instability.

## Install

1. Close Brick Rigs.
2. Back up any existing `brickworks.dll`, `xinput1_3.dll`, `brickrigs_splitscreen.dll`, `libgcc_s_seh-1.dll`, and `libwinpthread-1.dll`.
3. Extract the **inner** `BrickRigs-SplitScreen-Install.zip` from the downloaded GitHub Actions artifact into the Brick Rigs installation root, preserving folders.
4. Connect one gamepad before starting a standalone Quick Game. Player 1 should use keyboard/mouse; the first controller should be Player 2.

If you already have a newer Brickworks loader or XInput proxy, do not overwrite it without checking compatibility; the ZIP includes those runtime DLLs for a self-contained install.

## Build

The GitHub Actions workflow targets `x86_64-pc-windows-gnu` and builds against BrickRust's `br_1_11` feature. Download the `BrickRigs-SplitScreen-Install` artifact from a successful run.

## Troubleshooting

Check the Brickworks log for messages beginning with `Split Screen:`. In particular:

- `Player 1 controller was not found`: the game mode had not created Player 1 when the retry ran.
- `Add input mapping function was not found`: the game's Blueprint function name differs from the expected name.
- `CarUnlocks` or vehicle-spawn messages: the current game build's reflected vehicle data differs from this implementation.
- `Player 2 setup completed`: the mod created the second controller and possessed its spawned vehicle, but the display/input path still needs live validation.

Send the complete Brickworks log if any of these errors appear.
