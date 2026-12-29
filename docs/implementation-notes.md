# Implementation notes

## Runtime flow

1. `mod_init` starts BrickRust's signature and Blueprint infrastructure and registers three lifecycle hooks.
2. `on_object_constructed` watches for the main-menu widget and retries button injection as its child UMG widgets are constructed.
3. `add_main_menu_button` resolves `GetButtonPanel` and calls `CreateButton` with an `FText` caption and a weak object delegate to `OnClickedQuickGame`.
4. On standalone map load, `on_map_loaded` sets `UGameMapsSettings.bOffsetPlayerGamepadIds` (`Skip Assigning Gamepad to Player 1`) before creating local player 2 with `DebugCreatePlayer(1)`. That leaves keyboard/mouse with player 0 and routes the first connected gamepad to player 1.

## Safety choices

- The previous C++ SDK is version-mapped to 1.10.7, so none of its absolute field offsets or signature offsets are used for the 1.11 build.
- Property offsets are resolved at runtime through the current BrickRust reflection helpers.
- The input-routing flag is written before the second local player is created; this is the Unreal Engine setting specifically intended for keyboard/mouse on player 0 and the first gamepad on player 1.
- Player creation is gated on the live world's `NetDriver` being null, which is the Unreal Engine 4 standalone-world condition.

## Known risks requiring an in-game test

- The menu class/function names could differ after the 1.11 menu overhaul.
- The button delegate layout follows the UE4 reflected `FScriptDelegate` layout; its validity needs in-game verification.
- `DebugCreatePlayer` may not be sufficient for Brick Rigs' custom game mode to spawn a complete second playable pawn, even if Unreal adds a second `ULocalPlayer`.
- The exact BrickRust crate API and external binary loader must be present and compatible at install time.
