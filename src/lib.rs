#![allow(non_snake_case)]
#![allow(static_mut_refs)]

use brickworks::{br_print, set_module_name};
use brickworks::modinfo::ModInfo;
use brickrust::ue::coreuobject::{
    FStaticConstructObjectParameters, UObject, UObjectBase, EObjectFlags,
};
use brickrust::ue::fname::FName;
use brickrust::ue::fproperty::FProperty;
use brickrust::ue::uclass::UStruct;
use brickrust::ue::fstring::FString;
use brickrust::ue::ftext::FText;
use brickrust::ue::gameplay::instance::UGameInstance;
use brickrust::ue::gameplay::world::GWorld;
use brickrust::ue::coreuobject::GObjects;

mod f8_menu;

set_module_name!(b"brickrigs_splitscreen\0");

const TARGET_GAME_VERSION: &[u8] = b"1.11.5\0";
const MAX_SPLITSCREEN_PLAYERS: i32 = 2;
// Unreal Engine's ETwoPlayerSplitScreenType: Horizontal = 0, Vertical = 1.

static mut MAIN_MENU: *mut UObject = core::ptr::null_mut();
static mut MENU_BUTTON_ADDED: bool = false;
static mut SPLIT_SCREEN_PENDING: bool = false;
static mut SPLIT_SCREEN_CREATING: bool = false;
static mut OBJECTS_UNTIL_RETRY: u32 = 0;

#[no_mangle]
pub extern "C" fn mod_info() -> ModInfo {
    ModInfo {
        name: b"Brick Rigs Split Screen\0".as_ptr(),
        description: b"Adds split-screen controls with F8 settings, keyboard/mouse Player 1 and gamepad Player 2. Experimental for Brick Rigs 1.11.x.\0".as_ptr(),
        version: b"0.1.4\0".as_ptr(),
        game_version: TARGET_GAME_VERSION.as_ptr(),
        authors: b"OpenAI\0".as_ptr(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn mod_init() {
    brickrust::init();
    brickrust::hook_construct_uobject(on_object_constructed);
    brickrust::hook_post_engine_init(on_engine_initialized);
    brickrust::hook_post_load_map(on_map_loaded);
    br_print!("Brick Rigs Split Screen 0.1.3 initialized; press F8 for settings; Player 1=keyboard/mouse, Player 2=gamepad");
}

#[repr(C)]
struct GetButtonPanelParams {
    return_value: *mut UObject,
}

#[repr(C)]
struct WeakObjectPtr {
    object_index: i32,
    object_serial_number: i32,
}

#[repr(C)]
struct ScriptDelegate {
    object: WeakObjectPtr,
    function_name: FName,
}

// TSoftObjectPtr<UTexture2D> is 0x28 bytes in the game's reflected signature.
#[repr(C)]
struct SoftTexturePtr {
    words: [u64; 5],
}

#[repr(C)]
struct CreateButtonParams {
    display_text: FText,
    icon_texture: SoftTexturePtr,
    delegate: ScriptDelegate,
    return_value: *mut UObject,
}

unsafe fn find_property(object: *mut UObject, property_name: &'static str) -> *const brickrust::ue::fproperty::FProperty {
    if object.is_null() {
        return core::ptr::null();
    }
    let class = (*object).class_private;
    if class.is_null() {
        return core::ptr::null();
    }
    let wanted = FName::search_str(property_name);
    if wanted.comparison_index == 0 {
        return core::ptr::null();
    }
    let mut property = (*class).ustruct.property_link;
    while !property.is_null() {
        if (*property).field.name_private.comparison_index == wanted.comparison_index {
            return property;
        }
        property = (*property).property_link_next;
    }
    core::ptr::null()
}

unsafe fn set_property<T: Copy>(object: *mut UObject, property_name: &'static str, value: T) -> bool {
    let property = find_property(object, property_name);
    if property.is_null() {
        return false;
    }
    let address = (object as *mut u8).add((*property).offset_internal as usize) as *mut T;
    core::ptr::write(address, value);
    true
}

unsafe fn get_property<T: Copy>(object: *mut UObject, property_name: &'static str) -> Option<T> {
    let property = find_property(object, property_name);
    if property.is_null() {
        return None;
    }
    let address = (object as *const u8).add((*property).offset_internal as usize) as *const T;
    Some(core::ptr::read(address))
}

unsafe fn find_active_game_instance() -> *mut UObject {
    for object in GObjects().iter() {
        if object.is_null() {
            continue;
        }
        if (*object).object_flags.contains(EObjectFlags::RF_ClassDefaultObject) {
            continue;
        }
        if !(*object).IsA_str("GameInstance") {
            continue;
        }
        let instance = object as *mut UGameInstance;
        if (*instance).LocalPlayers.num > 0 {
            return object;
        }
    }
    core::ptr::null_mut()
}

unsafe fn current_game_is_standalone() -> bool {
    // Do not inject a second local player into a remote multiplayer client or
    // a listen server. In UE4, a standalone UWorld has no NetDriver.
    let world = GWorld() as *mut brickrust::ue::gameplay::world::UWorld;
    if world.is_null() {
        return false;
    }
    let world_object = world as *mut UObject;
    match get_property::<*mut UObject>(world_object, "NetDriver") {
        Some(net_driver) => net_driver.is_null(),
        None => {
            br_print!("Split Screen: UWorld.NetDriver reflection lookup failed; refusing player injection");
            false
        }
    }
}

unsafe fn configure_split_viewport(game_instance: *mut UObject) {
    // Update the active settings object(s) using reflected property offsets rather
    // than hard-coded C++ structure offsets.
    let mut input_mapping_configured = false;
    for object in GObjects().iter() {
        if object.is_null() {
            continue;
        }
        if (*object).IsA_str("GameMapsSettings") {
            set_property(object, "bUseSplitscreen", true);
            set_property(object, "TwoPlayerSplitscreenLayout", f8_menu::SPLIT_SCREEN_LAYOUT.load(core::sync::atomic::Ordering::SeqCst));
            // Reserve local player 0 for keyboard/mouse. The first connected
            // gamepad is assigned to local player 1 (the second split-screen view).
            input_mapping_configured |= set_property(object, "bOffsetPlayerGamepadIds", true);
        }
    }
    if input_mapping_configured {
        br_print!("Split Screen: keyboard/mouse reserved for player 1; first gamepad routed to player 2");
    } else {
        br_print!("Split Screen: WARNING - bOffsetPlayerGamepadIds was not found; keyboard/gamepad routing may not be correct");
    }

    let mut matched_viewport = false;
    for object in GObjects().iter() {
        if object.is_null() || !(*object).IsA_str("GameViewportClient") {
            continue;
        }
        if (*object).object_flags.contains(EObjectFlags::RF_ClassDefaultObject) {
            continue;
        }
        let owner = get_property::<*mut UObject>(object, "GameInstance");
        if let Some(owner) = owner {
            if !owner.is_null() && owner != game_instance {
                continue;
            }
        }
        if set_property(object, "MaxSplitscreenPlayers", MAX_SPLITSCREEN_PLAYERS) {
            matched_viewport = true;
        }
    }
    if !matched_viewport {
        br_print!("Split Screen: no live GameViewportClient property was found; continuing with GameInstance player creation");
    }
}

#[repr(C)]
struct RawTArray {
    data: *mut u8,
    num: i32,
    max: i32,
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct FTransform {
    rotation: [f32; 4],
    translation: [f32; 4],
    scale3d: [f32; 4],
}

impl FTransform {
    fn identity() -> Self {
        Self {
            rotation: [0.0, 0.0, 0.0, 1.0],
            translation: [0.0, 0.0, 0.0, 0.0],
            scale3d: [1.0, 1.0, 1.0, 0.0],
        }
    }
}

#[repr(C)]
struct CreatePlayerParams {
    world_context_object: *mut UObject,
    controller_id: i32,
    spawn_player_controller: bool,
    _padding: [u8; 3],
    return_value: *mut UObject,
}

#[repr(C, align(16))]
struct BeginDeferredActorSpawnParams {
    world_context_object: *mut UObject,
    actor_class: *mut UObject,
    spawn_transform: FTransform,
    collision_handling_override: u8,
    _padding: [u8; 7],
    owner: *mut UObject,
    return_value: *mut UObject,
}

#[repr(C, align(16))]
struct FinishSpawningParams {
    actor: *mut UObject,
    _padding: [u8; 8],
    spawn_transform: FTransform,
    return_value: *mut UObject,
}

#[repr(C)]
struct PossessParams {
    pawn: *mut UObject,
}

unsafe fn has_function(object: *mut UObject, name: &'static str) -> bool {
    if object.is_null() || (*object).class_private.is_null() {
        return false;
    }
    !(*(*object).class_private).FindFunctionByName(name, true).is_null()
}

unsafe fn call_zero_arg(object: *mut UObject, name: &'static str) -> bool {
    if !has_function(object, name) {
        return false;
    }
    let mut scratch = 0u64;
    (*object).CallFunction(name, &mut scratch);
    true
}

unsafe fn find_property_in_struct(
    structure: *mut UStruct,
    property_name: &'static str,
) -> *mut FProperty {
    if structure.is_null() {
        return core::ptr::null_mut();
    }
    let wanted = FName::search_str(property_name);
    if wanted.comparison_index == 0 {
        return core::ptr::null_mut();
    }
    let mut property = (*structure).property_link as *mut FProperty;
    while !property.is_null() {
        if (*property).field.name_private.comparison_index == wanted.comparison_index {
            return property;
        }
        property = (*property).property_link_next;
    }
    core::ptr::null_mut()
}

unsafe fn get_local_player(game_instance: *mut UObject, index: usize) -> *mut UObject {
    if game_instance.is_null() {
        return core::ptr::null_mut();
    }
    let instance = game_instance as *mut UGameInstance;
    let players = &(*instance).LocalPlayers;
    if players.data.is_null() || index >= players.num.max(0) as usize {
        return core::ptr::null_mut();
    }
    let values = players.data as *const *mut UObject;
    core::ptr::read(values.add(index))
}

unsafe fn find_player_controller_for_local_player(local_player: *mut UObject) -> *mut UObject {
    if local_player.is_null() {
        return core::ptr::null_mut();
    }
    for object in GObjects().iter() {
        if object.is_null()
            || (*object).object_flags.contains(EObjectFlags::RF_ClassDefaultObject)
            || !(*object).IsA_str("PlayerController")
        {
            continue;
        }
        if get_property::<*mut UObject>(object, "Player") == Some(local_player) {
            return object;
        }
    }
    core::ptr::null_mut()
}

unsafe fn find_gameplay_statics_default_object() -> *mut UObject {
    for object in GObjects().iter() {
        if !object.is_null()
            && (*object).object_flags.contains(EObjectFlags::RF_ClassDefaultObject)
            && (*object).IsA_str("GameplayStatics")
        {
            return object;
        }
    }
    core::ptr::null_mut()
}

unsafe fn find_unlocked_car_class(game_instance: *mut UObject) -> *mut UObject {
    let array_property = find_property(game_instance, "CarUnlocks");
    if array_property.is_null() {
        br_print!("Split Screen: GameInstance.CarUnlocks was not found");
        return core::ptr::null_mut();
    }

    // FArrayProperty stores its Inner FProperty immediately after the base FProperty.
    let inner = core::ptr::read_unaligned(
        (array_property as *const u8)
            .add(core::mem::size_of::<FProperty>())
            as *const *mut FProperty,
    );
    if inner.is_null() || (*inner).element_size <= 0 {
        br_print!("Split Screen: CarUnlocks has no valid reflected array element");
        return core::ptr::null_mut();
    }

    // Brick Rigs stores CarUnlocks as an array of reflected structs.
    // FStructProperty stores its UStruct pointer after the FProperty base.
    let car_struct = core::ptr::read_unaligned(
        (inner as *const u8)
            .add(core::mem::size_of::<FProperty>())
            as *const *mut UStruct,
    );
    if car_struct.is_null() {
        br_print!("Split Screen: CarUnlocks elements are not reflected structs");
        return core::ptr::null_mut();
    }

    const MODEL_PROPERTY: &str = "Model_3_3D9A95FE4BCD11CBACB1538C41B7403F";
    const LOCKED_PROPERTY: &str = "CarLocked_29_D90E83B44B8145D8026F9C84406871B5";
    let model = find_property_in_struct(car_struct, MODEL_PROPERTY);
    let locked = find_property_in_struct(car_struct, LOCKED_PROPERTY);
    if model.is_null() || locked.is_null() {
        br_print!("Split Screen: CarUnlocks model/locked fields did not match this game build");
        return core::ptr::null_mut();
    }

    if (*model).element_size != core::mem::size_of::<*mut UObject>() as i32 {
        br_print!(
            "Split Screen: car model field is not a direct class pointer (size {})",
            (*model).element_size
        );
        return core::ptr::null_mut();
    }

    let values_address = (game_instance as *mut u8).add(
        (*array_property).offset_internal as usize,
    );
    let values = core::ptr::read_unaligned(values_address as *const RawTArray);
    if values.data.is_null() || values.num <= 0 {
        br_print!("Split Screen: CarUnlocks array is empty");
        return core::ptr::null_mut();
    }

    let stride = (*inner).element_size as usize;
    for index in 0..values.num as usize {
        let Some(offset) = index.checked_mul(stride) else {
            break;
        };
        let item = values.data.add(offset);
        let is_locked = core::ptr::read_unaligned(
            item.add((*locked).offset_internal as usize) as *const u8,
        ) != 0;
        if is_locked {
            continue;
        }

        let car_class = core::ptr::read_unaligned(
            item.add((*model).offset_internal as usize) as *const *mut UObject,
        );
        if !car_class.is_null() {
            br_print!("Split Screen: selected unlocked CarUnlocks entry {}", index);
            return car_class;
        }
    }

    br_print!("Split Screen: no unlocked car class was found in CarUnlocks");
    core::ptr::null_mut()
}

unsafe fn spawn_and_possess_second_player_car(
    game_instance: *mut UObject,
    player_one_controller: *mut UObject,
    player_two_controller: *mut UObject,
) -> bool {
    let world_ptr = GWorld() as *mut brickrust::ue::gameplay::world::UWorld;
    let world = world_ptr as *mut UObject;
    if world.is_null() {
        br_print!("Split Screen: cannot spawn player 2 vehicle because GWorld is null");
        return false;
    }

    let player_one_pawn = get_property::<*mut UObject>(player_one_controller, "Pawn")
        .unwrap_or(core::ptr::null_mut());
    if player_one_pawn.is_null() {
        br_print!("Split Screen: player 1 has no pawn yet; vehicle spawn deferred to next map load");
        return false;
    }

    let car_class = find_unlocked_car_class(game_instance);
    if car_class.is_null() {
        return false;
    }

    let gameplay_statics = find_gameplay_statics_default_object();
    if gameplay_statics.is_null()
        || !has_function(gameplay_statics, "BeginDeferredActorSpawnFromClass")
        || !has_function(gameplay_statics, "FinishSpawningActor")
    {
        br_print!("Split Screen: GameplayStatics deferred-spawn functions were not found");
        return false;
    }

    // Match the Brick Rigs split-screen flow: copy Player 1's vehicle transform,
    // then offset Player 2 beside it so both vehicles are immediately visible.
    let mut spawn_transform = FTransform::identity();
    if has_function(player_one_pawn, "GetActorTransform") {
        (*player_one_pawn).CallFunction("GetActorTransform", &mut spawn_transform);
        spawn_transform.translation[0] += 250.0;
    }

    let mut begin_params = BeginDeferredActorSpawnParams {
        world_context_object: player_one_controller,
        actor_class: car_class,
        spawn_transform,
        collision_handling_override: 1, // AlwaysSpawn
        _padding: [0; 7],
        owner: player_two_controller,
        return_value: core::ptr::null_mut(),
    };
    (*gameplay_statics).CallFunction(
        "BeginDeferredActorSpawnFromClass",
        &mut begin_params,
    );
    let new_vehicle = begin_params.return_value;
    if new_vehicle.is_null() {
        br_print!("Split Screen: deferred vehicle spawn returned null");
        return false;
    }

    set_property(new_vehicle, "UIPauseInput", false);
    set_property(new_vehicle, "InteractorCapsuleDisabled", true);

    let mut finish_params = FinishSpawningParams {
        actor: new_vehicle,
        _padding: [0; 8],
        spawn_transform,
        return_value: core::ptr::null_mut(),
    };
    (*gameplay_statics).CallFunction("FinishSpawningActor", &mut finish_params);

    // Remove the default pawn that CreatePlayer may have spawned, then possess
    // the selected Brick Rigs vehicle with the new local controller.
    let old_pawn = get_property::<*mut UObject>(player_two_controller, "Pawn")
        .unwrap_or(core::ptr::null_mut());
    if !old_pawn.is_null() && old_pawn != new_vehicle {
        call_zero_arg(player_two_controller, "UnPossess");
        if has_function(old_pawn, "K2_DestroyActor") {
            let mut destroyed = 0u8;
            (*old_pawn).CallFunction("K2_DestroyActor", &mut destroyed);
        }
    }

    let mut possess_params = PossessParams { pawn: new_vehicle };
    if has_function(player_two_controller, "Possess") {
        (*player_two_controller).CallFunction("Possess", &mut possess_params);
    } else {
        br_print!("Split Screen: PlayerController.Possess was not found");
        return false;
    }

    br_print!("Split Screen: Player 2 vehicle spawned and possessed");
    true
}

unsafe fn create_second_local_player() -> bool {
    let game_instance = find_active_game_instance();
    if game_instance.is_null() {
        br_print!("Split Screen: active GameInstance was not found");
        return false;
    }

    let instance = game_instance as *mut UGameInstance;
    configure_split_viewport(game_instance);

    let player_one_local = get_local_player(game_instance, 0);
    if player_one_local.is_null() {
        br_print!("Split Screen: Player 1 local player was not found");
        return false;
    }
    let player_one_controller = find_player_controller_for_local_player(player_one_local);
    if player_one_controller.is_null() {
        br_print!("Split Screen: Player 1 controller was not found");
        return false;
    }

    let mut player_two_controller = core::ptr::null_mut();
    if (*instance).LocalPlayers.num >= 2 {
        let player_two_local = get_local_player(game_instance, 1);
        player_two_controller = find_player_controller_for_local_player(player_two_local);
        br_print!("Split Screen: reusing existing local player 2");
    } else {
        let gameplay_statics = find_gameplay_statics_default_object();
        if gameplay_statics.is_null() || !has_function(gameplay_statics, "CreatePlayer") {
            br_print!("Split Screen: UGameplayStatics.CreatePlayer was not found");
            return false;
        }

        // This is the Brick Rigs-specific path used by the working split-screen
        // Lua implementation: CreatePlayer(P1Controller, -1, true).
        let mut create_params = CreatePlayerParams {
            world_context_object: player_one_controller,
            controller_id: -1,
            spawn_player_controller: true,
            _padding: [0; 3],
            return_value: core::ptr::null_mut(),
        };
        (*gameplay_statics).CallFunction("CreatePlayer", &mut create_params);
        player_two_controller = create_params.return_value;
        if player_two_controller.is_null() {
            br_print!(
                "Split Screen: UGameplayStatics.CreatePlayer returned null (local players {})",
                (*instance).LocalPlayers.num
            );
            return false;
        }
        br_print!("Split Screen: UGameplayStatics.CreatePlayer created controller 2");
    }

    if player_two_controller.is_null() {
        br_print!("Split Screen: Player 2 controller could not be resolved");
        return false;
    }

    // Brick Rigs requires this Blueprint input-mapping function on each newly
    // created controller. Without it, a second local controller can exist but
    // receive no usable driving input.
    if call_zero_arg(player_two_controller, "Add input mapping") {
        br_print!("Split Screen: Player 2 Brick Rigs input mapping added");
    } else {
        br_print!("Split Screen: WARNING - Player 2 Add input mapping function was not found");
    }
    set_property(player_two_controller, "MusicComponent", core::ptr::null_mut::<UObject>());
    set_property(
        get_property::<*mut UObject>(player_one_controller, "Pawn")
            .unwrap_or(core::ptr::null_mut()),
        "InteractorCapsuleDisabled",
        true,
    );

    spawn_and_possess_second_player_car(
        game_instance,
        player_one_controller,
        player_two_controller,
    )
}

unsafe fn object_weak_reference(object: *mut UObject) -> Option<WeakObjectPtr> {
    if object.is_null() {
        return None;
    }
    let index = (*object).internal_index;
    if index < 0 || index >= GObjects().array.Count() {
        return None;
    }
    let item = GObjects().array.Get(index);
    if item.is_null() {
        return None;
    }
    Some(WeakObjectPtr {
        object_index: index,
        object_serial_number: (*item).serial,
    })
}

unsafe fn add_main_menu_button(menu: *mut UObject) -> bool {
    if menu.is_null() || MENU_BUTTON_ADDED {
        return MENU_BUTTON_ADDED;
    }

    let mut panel_params = GetButtonPanelParams {
        return_value: core::ptr::null_mut(),
    };
    (*menu).CallFunction("GetButtonPanel", &mut panel_params);
    let panel = panel_params.return_value;
    if panel.is_null() {
        return false;
    }

    let Some(weak_menu) = object_weak_reference(menu) else {
        return false;
    };
    let click_function = FName::search_str("OnClickedQuickGame");
    if click_function.comparison_index == 0 {
        br_print!("Split Screen: OnClickedQuickGame was not found on the menu");
        return false;
    }

    let mut label = FString::from_str("Split Screen\0");
    let display_text = FText::from_fstring(&label);
    label.free();

    let mut params = CreateButtonParams {
        display_text,
        icon_texture: SoftTexturePtr { words: [0; 5] },
        delegate: ScriptDelegate {
            object: weak_menu,
            function_name: click_function,
        },
        return_value: core::ptr::null_mut(),
    };
    (*panel).CallFunction("CreateButton", &mut params);

    if !params.return_value.is_null() {
        MENU_BUTTON_ADDED = true;
        br_print!("Split Screen: added native Split Screen button to the main menu");
        return true;
    }
    false
}

unsafe fn try_add_menu_button() {
    if MENU_BUTTON_ADDED {
        return;
    }
    if MAIN_MENU.is_null() {
        for object in GObjects().iter() {
            if !object.is_null()
                && !(*object).object_flags.contains(EObjectFlags::RF_ClassDefaultObject)
                && (*object).IsA_str("WBP_Menu_C") {
                MAIN_MENU = object;
                break;
            }
        }
    }
    if !MAIN_MENU.is_null() {
        add_main_menu_button(MAIN_MENU);
    }
}

unsafe fn on_object_constructed(_params: *mut FStaticConstructObjectParameters, object: *mut UObjectBase) {
    if object.is_null() {
        return;
    }
    let object = object as *mut UObject;
    if (*object).object_flags.contains(EObjectFlags::RF_ClassDefaultObject) {
        return;
    }
    if MAIN_MENU.is_null() && (*object).IsA_str("WBP_Menu_C") {
        MAIN_MENU = object;
    }

    // The menu's child widgets are initialized after its UObject constructor.
    // Retry while later UMG widgets are being constructed; the button is added
    // only once the native button panel is ready.
    if !MAIN_MENU.is_null() && !MENU_BUTTON_ADDED {
        add_main_menu_button(MAIN_MENU);
    }

    // LoadMap can complete before Brick Rigs has spawned Player 1's controller
    // and vehicle pawn. Retry on later UObject construction events instead of
    // abandoning the split-screen setup after one early attempt.
    if f8_menu::START_REQUESTED.swap(false, core::sync::atomic::Ordering::SeqCst) {
        SPLIT_SCREEN_PENDING = true;
        OBJECTS_UNTIL_RETRY = 0;
        br_print!("Split Screen: F8 menu requested split-screen activation");
        try_create_player_two();
    }

    if SPLIT_SCREEN_PENDING && !SPLIT_SCREEN_CREATING {
        let player_related = (*object).IsA_str("PlayerController")
            || (*object).IsA_str("Pawn");
        if player_related {
            try_create_player_two();
        } else {
            OBJECTS_UNTIL_RETRY = OBJECTS_UNTIL_RETRY.wrapping_add(1);
            if OBJECTS_UNTIL_RETRY >= 32 {
                OBJECTS_UNTIL_RETRY = 0;
                try_create_player_two();
            }
        }
    }
}

unsafe fn try_create_player_two() {
    if !SPLIT_SCREEN_PENDING || SPLIT_SCREEN_CREATING {
        return;
    }
    if !current_game_is_standalone() {
        return;
    }

    SPLIT_SCREEN_CREATING = true;
    let complete = create_second_local_player();
    SPLIT_SCREEN_CREATING = false;

    if complete {
        SPLIT_SCREEN_PENDING = false;
        br_print!("Split Screen: Player 2 setup completed");
    }
}

unsafe fn on_engine_initialized() {
    brickrust::warn_version_mismatch!();
    f8_menu::start_f8_menu();
    try_add_menu_button();
    br_print!("Split Screen: engine initialization complete; F8 menu thread started");
}

unsafe fn on_map_loaded() {
    try_add_menu_button();

    // This experimental version enables split-screen automatically in
    // standalone maps. The additional main-menu entry launches the same
    // Quick Game flow and uses the same local-player path.
    if current_game_is_standalone()
        && f8_menu::SPLIT_SCREEN_ENABLED.load(core::sync::atomic::Ordering::SeqCst) {
        SPLIT_SCREEN_PENDING = true;
        OBJECTS_UNTIL_RETRY = 0;
        f8_menu::START_REQUESTED.store(false, core::sync::atomic::Ordering::SeqCst);
        br_print!("Split Screen: enabled; starting Player 2 setup");
        try_create_player_two();
    } else {
        SPLIT_SCREEN_PENDING = false;
        br_print!("Split Screen: disabled by F8 settings or game is not standalone");
    }
}
