from pathlib import Path

ROOT = Path("brickrust-src")

win_path = ROOT / "brickworks_impl" / "src" / "win_universal.rs"
win = win_path.read_text()
if "use std::collections::HashMap;" not in win:
    raise SystemExit("BrickRust loader import block changed; refusing blind patch")
win = win.replace(
    "use std::collections::HashMap;",
    "use std::collections::{HashMap, HashSet};",
    1,
)
start = win.find("#[no_mangle]\nunsafe fn load_mods()")
end = win.find("#[no_mangle]\nunsafe fn load_mod(", start)
if start < 0 or end < 0:
    raise SystemExit("BrickRust load_mods function changed; refusing blind patch")
replacement = r'''
unsafe fn scan_mod_folder(directory: &PathBuf, seen: &mut HashSet<PathBuf>) {
    let identity = directory.canonicalize().unwrap_or_else(|_| directory.clone());
    if !seen.insert(identity) {
        return;
    }

    br_print!("Brickworks loader: scanning mod folder {}", directory.display());
    match fs::read_dir(directory) {
        Ok(entries) => {
            for entry in entries {
                if let Ok(entry) = entry {
                    load_mod(&entry.path());
                }
            }
        }
        Err(error) => {
            br_print!("Brickworks loader: cannot scan {}: {}", directory.display(), error);
        }
    }
}

#[no_mangle]
unsafe fn load_mods() {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("brickworks"));
        candidates.push(cwd.join("BrickRigs").join("Binaries").join("Win64").join("brickworks"));
        candidates.push(cwd.join("BrickRigs").join("Mods"));
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(binary_dir) = exe.parent() {
            candidates.push(binary_dir.join("brickworks"));
        }
        // Brick Rigs ships the executable under BrickRigs/Binaries/Win64.
        // The mod directory documented by BrickRust is beside the BrickRigs folder.
        if let Some(install_root) = exe.ancestors().nth(4) {
            candidates.push(install_root.join("brickworks"));
            candidates.push(install_root.join("BrickRigs").join("Binaries").join("Win64").join("brickworks"));
            candidates.push(install_root.join("BrickRigs").join("Mods"));
        }
    }

    let mut seen = HashSet::new();
    for candidate in candidates.iter() {
        if candidate.file_name().and_then(|name| name.to_str()) == Some("Mods") {
            br_print!("Brickworks loader: scanning mod package folder {}", candidate.display());
            match fs::read_dir(candidate) {
                Ok(entries) => {
                    for entry in entries {
                        let Ok(entry) = entry else { continue };
                        let path = entry.path();
                        if path.is_dir() {
                            let dll_path = path.join("mod.dll");
                            if dll_path.exists() {
                                load_mod(&dll_path);
                            }
                        }
                    }
                }
                Err(error) => {
                    br_print!("Brickworks loader: cannot scan {}: {}", candidate.display(), error);
                }
            }
        } else {
            scan_mod_folder(candidate, &mut seen);
        }
    }
}
'''
win = win[:start] + replacement + win[end:]
win_path.write_text(win)

universal_path = ROOT / "brickworks_impl" / "src" / "universal.rs"
universal = universal_path.read_text()
if "pub(crate) unsafe fn get_logger()" not in universal:
    raise SystemExit("Brickworks logger function changed; refusing blind patch")
if "use std::ffi::CString;" not in universal:
    universal = "use std::ffi::CString;\nuse std::path::PathBuf;\n" + universal
old_logger_start = universal.find("pub(crate) unsafe fn get_logger()")
old_logger_end = universal.find("///\n/// Puts a message into a logger.", old_logger_start)
if old_logger_start < 0 or old_logger_end < 0:
    raise SystemExit("Brickworks logger boundaries changed; refusing blind patch")
new_logger = r'''pub(crate) unsafe fn get_logger() -> *mut () {
    #[allow(non_upper_case_globals)]
    static mut brickworks_logger: *mut () = core::ptr::null_mut();

    if brickworks_logger.is_null() {
        // Anchor the log to the actual Brick Rigs install root instead of the
        // process working directory, which varies with Steam launch settings.
        let path = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.ancestors().nth(4).map(|root| root.join("brickworks.txt")))
            .unwrap_or_else(|| PathBuf::from("brickworks.txt"));

        if let Ok(path) = CString::new(path.to_string_lossy().as_bytes()) {
            brickworks_logger = fopen(path.as_ptr() as *const u8, b"wb\0".as_ptr());
        }
    }
    brickworks_logger
}

'''
universal = universal[:old_logger_start] + new_logger + universal[old_logger_end:]
if 'unsafe extern "system"\n{\n    fn OutputDebugStringA' not in universal:
    universal = universal.replace(
        "unsafe extern \"C\"\n{",
        'unsafe extern "system"\n{\n    fn OutputDebugStringA(s: *const u8);\n}\n\nunsafe extern "C"\n{',
        1,
    )
old_puts = r'''    let logger = get_logger();
    _lock_file(logger);
    fprintf(logger,b"[%s] %s\n\0".as_ptr(), modname, value);
    fflush(logger);
    _unlock_file(logger);'''
new_puts = r'''    let logger = get_logger();
    if logger.is_null() {
        OutputDebugStringA(b"[Brickworks] log file could not be opened; see debugger output\r\n\0".as_ptr());
        OutputDebugStringA(value);
        return;
    }
    _lock_file(logger);
    fprintf(logger,b"[%s] %s\n\0".as_ptr(), modname, value);
    fflush(logger);
    _unlock_file(logger);'''
if old_puts not in universal:
    raise SystemExit("Brickworks logger write block changed; refusing blind patch")
universal = universal.replace(old_puts, new_puts, 1)
universal_path.write_text(universal)

print("Patched Brickworks: absolute install-root log path, safe log-open failure, and executable-relative mod discovery.")


# Keep DLL_PROCESS_ATTACH minimal. The original Brickworks implementation
# performed hook initialization and mod loading inside DllMain, under the
# Windows loader lock. Expose an explicit startup function for the proxy to
# call after LoadLibraryExA has returned.
win32_path = ROOT / "brickworks_impl" / "src" / "win32.rs"
win32 = win32_path.read_text()
if "pub unsafe extern \"system\" fn brickworks_startup()" not in win32:
    start = win32.find("#[no_mangle]\nunsafe extern \"system\" fn DllMain(")
    end = win32.find("\nstatic mut BASE_ADDRESS", start)
    if start < 0 or end < 0:
        raise SystemExit("Brickworks Win32 DllMain boundaries changed; refusing blind patch")
    replacement = r"""
#[no_mangle]
pub unsafe extern "system" fn brickworks_startup() -> BOOL {
    static mut INITED: bool = false;
    if INITED {
        return 1;
    }

    let module = GetModuleHandleA(core::ptr::null());
    if module.is_null() {
        return 0;
    }
    let process = GetCurrentProcess();
    let mut modinfo: MODULEINFO = zeroed();
    if GetModuleInformation(process, module, &mut modinfo, size_of::<MODULEINFO>() as u32) == 0
        || modinfo.base.is_null()
        || modinfo.size == 0
    {
        return 0;
    }

    BASE_ADDRESS = modinfo.base;
    BASE_SIZE = modinfo.size as usize;
    INITED = true;
    brickworks_init();
    1
}

#[no_mangle]
unsafe extern "system" fn DllMain(
    _hinstance: HINSTANCE,
    _reason: DWORD,
    _reserved: LPVOID,
) -> BOOL {
    // No Rust runtime, hooks, file scans, or mod initialization under loader lock.
    1
}
"""
    win32 = win32[:start] + replacement + win32[end:]
    win32 = win32.replace("use crate::win_universal::brickworks_deinit;\n", "", 1)
    win32_path.write_text(win32)

print("Patched Brickworks startup: DllMain is minimal; explicit brickworks_startup runs after LoadLibrary.")
