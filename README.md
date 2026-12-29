# Brick Rigs Split Screen 0.1.1 (experimental)

An experimental native DLL mod for the Brick Rigs 1.11.x line. The mod uses the current `brickrust` / `brickworks` Rust modding API rather than the uploaded BR-SDK C++ headers, which are mapped to Brick Rigs 1.10.7.

## What this build implements

- Attempts to add a **Split Screen** button to the main menu's existing native button panel. It uses the game's own menu button factory and the original Quick Game callback, so the control inherits the game's menu styling rather than drawing a fake overlay.
- After a standalone map is loaded, enables Unreal's two-player split viewport, sets the viewport's maximum local-player count to two, enables `bOffsetPlayerGamepadIds` ("Skip Assigning Gamepad to Player 1"), and asks `UGameInstance::DebugCreatePlayer(1)` to create local player 2. This reserves Player 1 for keyboard/mouse and routes the first connected gamepad to Player 2. This first build automatically activates in standalone maps (not only when the added menu button is used).
- Avoids creating a second local player when the active world has a network driver.
- Uses reflected property lookup for `bUseSplitscreen`, `TwoPlayerSplitscreenLayout`, and `MaxSplitscreenPlayers`; it does not hard-code object field offsets.

## Important limitations

This is an **experimental first implementation**, not a verified finished release. GitHub Actions has successfully compiled the DLLs and packaged the installation ZIP, but the mod has not yet been run inside the current Brick Rigs executable.

The Split Screen menu entry routes through the game's existing Quick Game action. This first build automatically creates player 2 in standalone maps even if the original Quick Game button was used; there is not yet a separate on/off menu toggle. The current UI integration relies on the menu retaining the reflected `WBP_Menu_C`, `GetButtonPanel`, `MenuButtonPanelWidget::CreateButton`, and `OnClickedQuickGame` names. If 1.11's UI overhaul renamed these, the mod logs that it could not add the control. The actual second-player path depends on the game accepting `DebugCreatePlayer(1)` in standalone play. With Skip Assigning Gamepad to Player 1 enabled, Player 1 remains keyboard/mouse and the first connected controller is routed to Player 2.

Do not use this experimental build in online sessions as a substitute for proper network multiplayer. Back up saves and remove the DLL if the game becomes unstable.

## Build with GitHub Actions

1. Open the **Actions** tab in this repository and enable workflows if GitHub asks.
2. Push a commit or run **Build Brick Rigs Split Screen** with **Run workflow**.
3. Download the `BrickRigs-SplitScreen-Install` artifact ZIP from the successful workflow run.

The workflow targets `x86_64-pc-windows-gnu` and uses BrickRust's `br_1_11` feature.

## Install

This DLL requires the BrickRust/Brickworks loader runtime to already be installed. Extract the artifact and copy:

`brickworks/brickrigs_splitscreen.dll`

into the root of your Brick Rigs installation, preserving the included folders. The ZIP includes the mod DLL, Brickworks runtime, XInput proxy, and MinGW runtime libraries. Back up the existing files before replacing anything; do not overwrite a newer `brickworks.dll` or `xinput1_3.dll` you already use without keeping a backup.

## Current source compatibility

- Target API: BrickRust `0.1.0+br1.11.5`, feature `br_1_11`.
- Target game line: Brick Rigs 1.11.x (the `mod_info` string is set to 1.11.5 and runtime mismatch is warning-only).
- Uploaded `BR-SDK-master.zip`: version-mapped to 1.10.7; retained as reference, not used as the build dependency.

## Troubleshooting

Check the Brickworks/BrickRust log for messages beginning with `Split Screen:`. If no menu button is present, the current game's menu widget/class names may differ from those this experimental reflection patch expects. If the button appears but no second view is created, the game may be rejecting local player creation or its local game mode may not support a second local controller.
