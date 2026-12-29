#![allow(non_snake_case)]
#![allow(static_mut_refs)]

use brickworks::{br_print, set_module_name};
use brickworks::modinfo::ModInfo;
use brickrust::ue::coreuobject::{
    FStaticConstructObjectParameters, UObject, UObjectBase, EObjectFlags,
};
use brickrust::ue::fname::FName;
use brickrust::ue::fstring::FString;
use brickrust::ue::ftext::FText;
use brickrust::ue::gameplay::instance::UGameInstance;
use brickrust::ue::gameplay::world::GWorld;
use brickrust::ue::coreuobject::GObjects;

set_module_name!(b"brickrigs_splitscreen\0");

const TARGET_GAME_VERSION: &[u8] = b"1.11.5\0";
const PLAYER_TWO_CONTROLLER_ID: i32 = 1;
const MAX_SPLITSCREEN_PLAYERS: i32 = 2;
// Unreal Engine's ETwoPlayerSplitScreenType: Horizontal = 0, Vertical = 1.
const TWO_PLAYER_LAYOUT: u8 = 0;

static mut MAIN_MENU: *mut UObject = core::ptr::null_mut();
static mut MENU_BUTTON_ADDED: bool = false;

#[no_mangle]
pub extern "C" fn mod_info() -> ModInfo {
    ModInfo {
        name: b"Brick Rigs Split Screen\0".as_ptr(),
        description: b"Adds a Split Screen entry and creates a second local player for standalone maps. Experimental for Brick Rigs 1.11.x.\0".as_ptr(),
        version: b"0.1.1\0".as_ptr(),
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
    br_print!("Brick Rigs Split Screen 0.1.1 initialized; P1=keyboard/mouse, P2=gamepad");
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
            set_property(object, "TwoPlayerSplitscreenLayout", TWO_PLAYER_LAYOUT);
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

unsafe fn create_second_local_player() {
    let game_instance = find_active_game_instance();
    if game_instance.is_null() {
        br_print!("Split Screen: active GameInstance was not found");
        return;
    }

    let instance = game_instance as *mut UGameInstance;
    let existing = (*instance).LocalPlayers.num;
    if existing >= 2 {
        br_print!("Split Screen: second local player already exists");
        return;
    }

    configure_split_viewport(game_instance);

    let mut controller_id = PLAYER_TWO_CONTROLLER_ID;
    (*game_instance).CallFunction("DebugCreatePlayer", &mut controller_id);

    let now = (*instance).LocalPlayers.num;
    if now >= 2 {
        br_print!("Split Screen: second local player created (controller id {})", PLAYER_TWO_CONTROLLER_ID);
    } else {
        br_print!("Split Screen: DebugCreatePlayer returned without adding a second local player (count {})", now);
    }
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
}

unsafe fn on_engine_initialized() {
    brickrust::warn_version_mismatch!();
    try_add_menu_button();
    br_print!("Split Screen: engine initialization complete");
}

unsafe fn on_map_loaded() {
    try_add_menu_button();

    // This experimental version enables split-screen automatically in
    // standalone maps. The additional main-menu entry launches the same
    // Quick Game flow and uses the same local-player path.
    if current_game_is_standalone() {
        create_second_local_player();
    }
}
