//! Failure reporting for the GUI: a log file, a message box, and the bundled
//! software OpenGL fallback.
//!
//! The GUI runs with the `windows` subsystem, so it has no console to print to.
//! Without this module a failure to create the window is completely silent.

use std::path::PathBuf;

use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::{LoadLibraryW, SetDllDirectoryW};
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND,
};

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `%LOCALAPPDATA%\rbu`, the folder the app already uses for its own files.
pub fn local_root() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|root| PathBuf::from(root).join("rbu"))
}

/// The folder holding the bundled software OpenGL build, next to the exe.
pub fn software_gl_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let beside = exe.parent()?.to_path_buf();
    if beside.join("opengl32.dll").is_file() {
        return Some(beside);
    }
    let nested = beside.join("sw");
    if nested.join("opengl32.dll").is_file() {
        return Some(nested);
    }
    Some(beside)
}

/// Whether a bundled software OpenGL build is installed.
pub fn software_gl_available() -> bool {
    software_gl_dir().is_some_and(|dir| dir.join("opengl32.dll").is_file())
}

/// Write the failure text where the user and we can find it. Returns the paths
/// that were written.
pub fn write_failure_log(text: &str) -> Vec<PathBuf> {
    let mut targets = Vec::new();
    if let Some(root) = local_root() {
        let _ = std::fs::create_dir_all(&root);
        targets.push(root.join("gui-error.log"));
    }
    targets.push(std::env::temp_dir().join("rbu-gui-error.log"));
    let mut written = Vec::new();
    for path in targets {
        if std::fs::write(&path, text).is_ok() {
            written.push(path);
        }
    }
    written
}

/// Show a blocking error box that belongs to no window.
pub fn show_error_box(title: &str, body: &str) {
    let title = wide(title);
    let body = wide(body);
    // SAFETY: both buffers are null terminated and stay alive for the call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

/// Load the bundled OpenGL build by its full path.
///
/// Windows registers a loaded module under its base name, so anything that asks
/// for `opengl32.dll` afterwards - the window layer included - gets this one
/// instead of the system copy in System32. That is what makes the software
/// renderer win regardless of the DLL search order.
pub fn preload_bundled_opengl() -> bool {
    let Some(dir) = software_gl_dir() else {
        return false;
    };
    let dll = dir.join("opengl32.dll");
    if !dll.is_file() {
        return false;
    }
    let path = wide(&dll.to_string_lossy());
    // SAFETY: the buffer is null terminated and lives for the call.
    unsafe { LoadLibraryW(PCWSTR(path.as_ptr())).is_ok() }
}

/// Make the loader prefer the bundled software OpenGL build next to the exe.
/// Returns true when a bundled build was found and the search directory was set.
pub fn use_software_opengl() -> bool {
    let Some(dir) = software_gl_dir() else {
        return false;
    };
    if !dir.join("opengl32.dll").is_file() {
        return false;
    }
    let dir_wide = wide(&dir.to_string_lossy());
    // SAFETY: the buffer is null terminated and lives for the call.
    unsafe { SetDllDirectoryW(PCWSTR(dir_wide.as_ptr())).is_ok() }
}

/// One line about the machine, for the log.
pub fn system_summary() -> String {
    let exe = std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    format!(
        "arch={} exe={} software_opengl_available={}",
        std::env::consts::ARCH,
        exe,
        software_gl_available()
    )
}
