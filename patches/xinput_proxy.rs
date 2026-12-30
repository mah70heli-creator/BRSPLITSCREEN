#![allow(non_snake_case)]

use core::ffi::c_void;
type BOOL = i32;
type HANDLE = *mut c_void;
type HINSTANCE = HANDLE;
type HMODULE = HANDLE;
type DWORD = u32;
type LPVOID = *mut c_void;
type LPCSTR = *const u8;
type LPCWSTR = *const u16;

const DLL_PROCESS_ATTACH: DWORD = 1;
const DLL_PROCESS_DETACH: DWORD = 0;
const FILE_APPEND_DATA: DWORD = 0x00000004;
const FILE_SHARE_READ: DWORD = 0x00000001;
const FILE_SHARE_WRITE: DWORD = 0x00000002;
const OPEN_ALWAYS: DWORD = 4;
const FILE_ATTRIBUTE_NORMAL: DWORD = 0x00000080;
const INVALID_FILE_ATTRIBUTES: DWORD = 0xFFFFFFFF;
const LOAD_WITH_ALTERED_SEARCH_PATH: DWORD = 0x00000008;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(lib: LPCSTR) -> HMODULE;
    fn LoadLibraryExA(lib: LPCSTR, file: HANDLE, flags: DWORD) -> HMODULE;
    fn GetLastError() -> DWORD;
    fn GetFileAttributesA(filename: LPCSTR) -> DWORD;
    fn GetProcAddress(lib: HMODULE, proc: LPCSTR) -> usize;
    fn GetModuleFileNameA(module: HINSTANCE, filename: *mut u8, size: DWORD) -> DWORD;
    fn GetSystemDirectoryA(buffer: *mut u8, size: DWORD) -> DWORD;
    fn CreateFileA(
        filename: LPCSTR,
        access: DWORD,
        share_mode: DWORD,
        security: LPVOID,
        creation: DWORD,
        flags: DWORD,
        template: HANDLE,
    ) -> HANDLE;
    fn WriteFile(file: HANDLE, buffer: *const c_void, bytes: DWORD, written: *mut DWORD, overlapped: LPVOID) -> BOOL;
    fn CloseHandle(handle: HANDLE) -> BOOL;
    fn AddVectoredExceptionHandler(first: u32, handler: Option<unsafe extern "system" fn(*mut ExceptionPointers) -> i32>) -> *mut c_void;
    fn CreateThread(
        attributes: LPVOID,
        stack_size: usize,
        start: Option<unsafe extern "system" fn(LPVOID) -> DWORD>,
        parameter: LPVOID,
        creation_flags: DWORD,
        thread_id: *mut DWORD,
    ) -> HANDLE;
}

#[repr(C)]
struct ExceptionRecord { code: DWORD, flags: DWORD, nested: *mut ExceptionRecord, address: *mut c_void, parameter_count: DWORD, _padding: DWORD, information: [usize; 15] }
#[repr(C)]
struct ExceptionPointers { record: *mut ExceptionRecord, context: *mut c_void }
static mut PROXY_MODULE: HINSTANCE = core::ptr::null_mut();
static mut XInputEnableFn: usize = 0;
static mut XInputGetBatteryInformationFn: usize = 0;
static mut XInputGetCapabilitiesFn: usize = 0;
static mut XInputGetDSoundAudioDeviceGuidsFn: usize = 0;
static mut XInputGetKeystrokeFn: usize = 0;
static mut XInputGetStateFn: usize = 0;
static mut XInputSetStateFn: usize = 0;

unsafe fn append_log(module: HINSTANCE, message: &[u8]) {
    let mut path = [0u8; 32768];
    let length = GetModuleFileNameA(module, path.as_mut_ptr(), path.len() as DWORD) as usize;
    if length == 0 || length >= path.len() {
        return;
    }

    let mut folder_end = length;
    while folder_end > 0 && path[folder_end - 1] != b'\\' && path[folder_end - 1] != b'/' {
        folder_end -= 1;
    }
    let log_name = b"brickworks_loader.log\0";
    if folder_end + log_name.len() >= path.len() {
        return;
    }
    path[folder_end..folder_end + log_name.len()].copy_from_slice(log_name);

    let file = CreateFileA(
        path.as_ptr(),
        FILE_APPEND_DATA,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        core::ptr::null_mut(),
        OPEN_ALWAYS,
        FILE_ATTRIBUTE_NORMAL,
        core::ptr::null_mut(),
    );
    if file.is_null() || file as isize == -1 {
        return;
    }

    let mut written = 0;
    WriteFile(
        file,
        message.as_ptr() as *const c_void,
        message.len() as DWORD,
        &mut written,
        core::ptr::null_mut(),
    );
    CloseHandle(file);
}

unsafe extern "system" fn crash_diagnostic_handler(info: *mut ExceptionPointers) -> i32 {
    if info.is_null() || (*info).record.is_null() { return 0; }
    let record = &*(*info).record;
    if record.code == 0xC0000005 || record.code == 0xC000001D || record.code == 0xC00000FD {
        let message = format!("CRASH DIAGNOSTIC: exception=0x{:08X}, address={:p}\r\n", record.code, record.address);
        append_log(PROXY_MODULE, message.as_bytes());
    }
    0
}
unsafe fn load_sibling_brickworks(module: HINSTANCE) -> HMODULE {
    let mut path = [0u8; 32768];
    let length = GetModuleFileNameA(module, path.as_mut_ptr(), path.len() as DWORD) as usize;
    if length == 0 || length >= path.len() {
        append_log(module, b"ERROR: GetModuleFileNameA could not resolve xinput1_3.dll module path\r\n");
        return core::ptr::null_mut();
    }

    let module_path = String::from_utf8_lossy(&path[..length]).into_owned();
    let mut folder_end = length;
    while folder_end > 0 && path[folder_end - 1] != b'\\' && path[folder_end - 1] != b'/' {
        folder_end -= 1;
    }
    let library_name = b"brickworks.dll\0";
    if folder_end + library_name.len() >= path.len() {
        append_log(module, b"ERROR: path buffer too small for brickworks.dll\r\n");
        return core::ptr::null_mut();
    }
    path[folder_end..folder_end + library_name.len()].copy_from_slice(library_name);

    let attempted_path = String::from_utf8_lossy(&path[..folder_end + library_name.len() - 1]).into_owned();
    let attributes = GetFileAttributesA(path.as_ptr());
    let exists = attributes != INVALID_FILE_ATTRIBUTES;

    let mut message = format!(
        "INFO: proxy module path: {}\r\nINFO: attempting Brickworks path: {}\r\nINFO: brickworks.dll exists at target path: {}\r\n",
        module_path,
        attempted_path,
        exists
    );
    append_log(module, message.as_bytes());

    // LOAD_WITH_ALTERED_SEARCH_PATH makes Windows resolve Brickworks' dependent
    // DLLs from the directory containing brickworks.dll before falling back to
    // the process/system search paths. This is important for the MinGW runtime.
    let library = LoadLibraryExA(
        path.as_ptr(),
        core::ptr::null_mut(),
        LOAD_WITH_ALTERED_SEARCH_PATH,
    );
    if library.is_null() {
        let error = GetLastError();
        message = format!(
            "ERROR: LoadLibraryExA(brickworks.dll) failed; GetLastError={}\r\n",
            error
        );
        append_log(module, message.as_bytes());
    } else {
        append_log(module, b"SUCCESS: sibling brickworks.dll mapped; DllMain stayed minimal\r\n");
        append_log(module, b"SUCCESS: sibling brickworks.dll loaded; DllMain queues deferred initialization\\r\\n");
    }
    library
}


unsafe extern "system" fn load_brickworks_worker(parameter: LPVOID) -> DWORD {
    let module = parameter as HINSTANCE;
    append_log(module, b"INFO: asynchronous Brickworks loader worker started\r\n");
    let library = load_sibling_brickworks(module);
    if library.is_null() {
        append_log(module, b"ERROR: Brickworks runtime did not initialize; F8 menu will not be available\r\n");
        return 1;
    }
    append_log(module, b"SUCCESS: Brickworks runtime initialization finished\r\n");
    0
}

unsafe fn load_system_xinput(module: HINSTANCE) -> HMODULE {
    let mut path = [0u8; 32768];
    let length = GetSystemDirectoryA(path.as_mut_ptr(), path.len() as DWORD) as usize;
    if length == 0 || length + 20 >= path.len() {
        append_log(module, b"ERROR: could not resolve Windows System32 directory\r\n");
        return core::ptr::null_mut();
    }
    path[length] = b'\\';
    let name = b"xinput1_3.dll\0";
    path[length + 1..length + 1 + name.len()].copy_from_slice(name);

    let library = LoadLibraryA(path.as_ptr());
    if library.is_null() {
        append_log(module, b"ERROR: Windows System32 xinput1_3.dll failed to load\r\n");
    } else {
        append_log(module, b"SUCCESS: Windows System32 xinput1_3.dll loaded\r\n");
    }
    library
}

#[no_mangle]
unsafe extern "system" fn DllMain(
    hinstance: HINSTANCE,
    reason: DWORD,
    _reserved: LPVOID,
) -> BOOL {
    match reason {
        DLL_PROCESS_ATTACH => {
            PROXY_MODULE = hinstance;
            let handler = AddVectoredExceptionHandler(1, Some(crash_diagnostic_handler));
            if handler.is_null() {
                append_log(hinstance, b"WARNING: vectored crash diagnostics could not be installed\r\n");
            } else {
                append_log(hinstance, b"INFO: vectored crash diagnostics installed\r\n");
            }
            let xinput = load_system_xinput(hinstance);
            if !xinput.is_null() {
                XInputEnableFn = GetProcAddress(xinput, b"XInputEnable\0".as_ptr());
                XInputGetBatteryInformationFn = GetProcAddress(xinput, b"XInputGetBatteryInformation\0".as_ptr());
                XInputGetCapabilitiesFn = GetProcAddress(xinput, b"XInputGetCapabilities\0".as_ptr());
                XInputGetDSoundAudioDeviceGuidsFn = GetProcAddress(xinput, b"XInputGetDSoundAudioDeviceGuids\0".as_ptr());
                XInputGetKeystrokeFn = GetProcAddress(xinput, b"XInputGetKeystroke\0".as_ptr());
                XInputGetStateFn = GetProcAddress(xinput, b"XInputGetState\0".as_ptr());
                XInputSetStateFn = GetProcAddress(xinput, b"XInputSetState\0".as_ptr());
            }


            // Load the mod runtime after DllMain returns. Do not initialize Rust
            // hooks or call LoadLibrary for Brickworks while Windows holds the
            // DLL loader lock for DLL_PROCESS_ATTACH.
            let mut thread_id = 0;
            let worker = CreateThread(
                core::ptr::null_mut(),
                0,
                Some(load_brickworks_worker),
                hinstance,
                0,
                &mut thread_id,
            );
            if worker.is_null() {
                let error = GetLastError();
                let message = format!(
                    "ERROR: could not start Brickworks loader thread; GetLastError={}\r\n",
                    error
                );
                append_log(hinstance, message.as_bytes());
            } else {
                append_log(hinstance, b"INFO: Brickworks loader worker queued; proxy DllMain returning\r\n");
                CloseHandle(worker);
            }
        }
        DLL_PROCESS_DETACH => {
            append_log(hinstance, b"Brick Rigs Split Screen loader: xinput1_3 proxy detached\r\n");
        }
        _ => {}
    }
    1
}

#[cfg(target_arch = "x86_64")]
macro_rules! xinput_proxy {
    ($name:ident, $target:ident) => {
        #[unsafe(naked)]
        #[no_mangle]
        pub(crate) unsafe extern "system" fn $name() {
            core::arch::naked_asm!(
                "jmp qword ptr [rip + {addr}]",
                addr = sym $target,
            );
        }
    };
}

xinput_proxy!(XInputEnable, XInputEnableFn);
xinput_proxy!(XInputGetBatteryInformation, XInputGetBatteryInformationFn);
xinput_proxy!(XInputGetCapabilities, XInputGetCapabilitiesFn);
xinput_proxy!(XInputGetDSoundAudioDeviceGuids, XInputGetDSoundAudioDeviceGuidsFn);
xinput_proxy!(XInputGetKeystroke, XInputGetKeystrokeFn);
xinput_proxy!(XInputGetState, XInputGetStateFn);
xinput_proxy!(XInputSetState, XInputSetStateFn);
