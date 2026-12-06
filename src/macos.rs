//! Quartz window enumeration and user-requested AppKit activation.
//! No injection or input monitoring.
//!
//! All borrowed CF values stay inside the lifetime of the owned window array.
use crate::{Bounds, Window};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationOptions, NSRunningApplication};
use objc2_foundation::NSString;
use std::ffi::{c_char, c_void};

type Ref = *const c_void;
const UTF8: u32 = 0x0800_0100;

#[repr(C)]
#[derive(Default)]
struct Point {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Default)]
struct Size {
    width: f64,
    height: f64,
}
#[repr(C)]
#[derive(Default)]
struct Rect {
    origin: Point,
    size: Size,
}

#[repr(C)]
#[derive(Default)]
struct ProcessSerialNumber {
    high: u32,
    low: u32,
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn GetProcessForPID(pid: i32, process: *mut ProcessSerialNumber) -> i32;
    fn SetFrontProcessWithOptions(process: *const ProcessSerialNumber, options: u32) -> i32;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(options: u32, relative: u32) -> Ref;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRectMakeWithDictionaryRepresentation(dict: Ref, rect: *mut Rect) -> bool;
    static kCGWindowNumber: Ref;
    static kCGWindowOwnerPID: Ref;
    static kCGWindowOwnerName: Ref;
    static kCGWindowName: Ref;
    static kCGWindowLayer: Ref;
    static kCGWindowIsOnscreen: Ref;
    static kCGWindowBounds: Ref;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Ref);
    fn CFGetTypeID(value: Ref) -> usize;
    fn CFArrayGetCount(array: Ref) -> isize;
    fn CFArrayGetValueAtIndex(array: Ref, index: isize) -> Ref;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFDictionaryGetValue(dict: Ref, key: Ref) -> Ref;
    fn CFStringGetTypeID() -> usize;
    fn CFStringGetLength(string: Ref) -> isize;
    fn CFStringGetMaximumSizeForEncoding(length: isize, encoding: u32) -> isize;
    fn CFStringGetCString(string: Ref, buffer: *mut c_char, size: isize, encoding: u32) -> bool;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberGetValue(number: Ref, kind: isize, value: *mut c_void) -> bool;
    fn CFBooleanGetTypeID() -> usize;
    fn CFBooleanGetValue(boolean: Ref) -> bool;
}

struct OwnedArray(Ref);
impl Drop for OwnedArray {
    fn drop(&mut self) {
        // SAFETY: this owns the non-null +1 reference returned by the Copy API.
        unsafe { CFRelease(self.0) }
    }
}

// Private helpers accept only values borrowed from a live Core Foundation array.
unsafe fn number(value: Ref) -> Option<i64> {
    // SAFETY: non-null values originate from a CF container; check their type first.
    unsafe {
        if value.is_null() || CFGetTypeID(value) != CFNumberGetTypeID() {
            return None;
        }
        let mut result = 0_i64;
        CFNumberGetValue(
            value,
            4, /* kCFNumberSInt64Type */
            (&mut result as *mut i64).cast(),
        )
        .then_some(result)
    }
}

pub(crate) unsafe fn string(value: Ref) -> Option<String> {
    // SAFETY: validate the CF type and allocate the documented maximum UTF-8 size.
    unsafe {
        if value.is_null() || CFGetTypeID(value) != CFStringGetTypeID() {
            return None;
        }
        let capacity =
            CFStringGetMaximumSizeForEncoding(CFStringGetLength(value), UTF8).checked_add(1)?;
        let mut bytes = vec![0_u8; usize::try_from(capacity).ok()?];
        if !CFStringGetCString(value, bytes.as_mut_ptr().cast(), capacity, UTF8) {
            return None;
        }
        let end = bytes.iter().position(|byte| *byte == 0)?;
        bytes.truncate(end);
        String::from_utf8(bytes).ok()
    }
}

pub fn screen_recording_authorized() -> bool {
    // SAFETY: this query has no arguments and does not display a permission prompt.
    unsafe { CGPreflightScreenCaptureAccess() }
}

/// A read-only check used to show the actual foreground client in the UI.
pub fn is_client_active(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_some_and(|app| app.isActive())
}

pub fn is_client_running(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .is_some_and(|app| !app.isTerminated())
}

pub struct QuitRequests {
    pub requested: Vec<i32>,
    pub errors: Vec<String>,
}

#[derive(Clone)]
pub struct LauncherTarget {
    pub pid: i32,
    pub bundle_id: String,
    pub name: String,
}

pub fn list_launchers() -> Vec<LauncherTarget> {
    let mut launchers = Vec::new();
    for bundle_id in ["com.ankama.launcher", "com.ankama.zaap"] {
        for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(
            &NSString::from_str(bundle_id),
        )
        .iter()
        {
            if !app.isTerminated() && app.processIdentifier() > 0 {
                launchers.push(LauncherTarget {
                    pid: app.processIdentifier(),
                    bundle_id: bundle_id.into(),
                    name: app
                        .localizedName()
                        .map(|name| name.to_string())
                        .unwrap_or_else(|| "Ankama Launcher".into()),
                });
            }
        }
    }
    launchers.sort_by_key(|target| target.pid);
    launchers.dedup_by_key(|target| target.pid);
    launchers
}

pub fn request_quit_launchers(
    confirmed: &[LauncherTarget],
    _mtm: MainThreadMarker,
) -> QuitRequests {
    let mut result = QuitRequests {
        requested: Vec::new(),
        errors: Vec::new(),
    };
    for target in confirmed {
        if !crate::is_ankama_launcher_id(&target.bundle_id) {
            continue;
        }
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(target.pid)
            && !app.isTerminated()
            && app
                .bundleIdentifier()
                .is_some_and(|id| id.to_string() == target.bundle_id)
        {
            if app.terminate() {
                result.requested.push(target.pid);
            } else {
                result
                    .errors
                    .push(format!("{} declined the quit request", target.name));
            }
        }
    }
    result
}

/// Send normal quit requests only for the explicitly confirmed clients.
/// The application may defer or decline quitting; callers must monitor exit.
pub fn request_quit_clients(
    confirmed: &[Window],
    _mtm: MainThreadMarker,
) -> Result<QuitRequests, String> {
    let current = list_windows()?;
    let targets = crate::confirmed_quit_targets(confirmed, &current);
    let mut result = QuitRequests {
        requested: Vec::new(),
        errors: Vec::new(),
    };
    for target in targets {
        if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(target.pid)
            && !app.isTerminated()
        {
            if app.terminate() {
                result.requested.push(target.pid);
            } else {
                result.errors.push(format!(
                    "{} declined the quit request",
                    target.character_label().0
                ));
            }
        }
    }
    Ok(result)
}

/// Switch to the selected client's main window using public AppKit APIs.
/// MainThreadMarker prevents calling UI APIs from a worker thread.
pub fn activate_client(window: &Window, mtm: MainThreadMarker) -> Result<(), String> {
    // Re-enumerate at click time: a row may refer to a client that has closed.
    let current = crate::dofus_clients(list_windows()?)
        .into_iter()
        .find(|candidate| candidate.pid == window.pid && candidate.id == window.id)
        .ok_or("This Dofus window closed or changed. Refresh and try again.")?;
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(current.pid)
        .filter(|app| !app.isTerminated())
        .ok_or("This Dofus client is no longer running.")?;
    // Each detected client is a separate process. Activate its main/key window
    // without activating unrelated apps sharing Dofus's bundle identifier.
    app.unhide();
    let own_app = NSRunningApplication::currentApplication();
    let ns_app = NSApplication::sharedApplication(mtm);
    // The GUI bundle targets macOS 14+, which supports cooperative activation.
    ns_app.yieldActivationToApplication(&app);
    let options = NSApplicationActivationOptions::ActivateAllWindows;
    if app.activateFromApplication_options(&own_app, options) || app.activateWithOptions(options) {
        Ok(())
    } else {
        // AppKit can reject activation from a background hotkey handler. The
        // public Process Manager compatibility API can express that this is a
        // direct user action. Keep this deprecated API isolated as a fallback.
        let mut process = ProcessSerialNumber::default();
        // SAFETY: the PID was validated above; process is a correctly sized
        // writable struct, only passed onward if GetProcessForPID succeeds.
        let result = unsafe {
            let lookup = GetProcessForPID(current.pid, &mut process);
            if lookup != 0 {
                lookup
            } else {
                // Front window only | caused by direct user activity.
                SetFrontProcessWithOptions(&process, 1 | 2)
            }
        };
        if result == 0 {
            Ok(())
        } else {
            Err(format!(
                "macOS declined to switch to this Dofus client (error {result}). Try again."
            ))
        }
    }
}

pub fn list_windows() -> Result<Vec<Window>, String> {
    // SAFETY: documented flags and null window ID; returns an owned CFArray or null.
    let array = unsafe { CGWindowListCopyWindowInfo(1 << 4, 0) };
    if array.is_null() {
        return Err(
            "macOS window server is unavailable; run Ansfel in a logged-in desktop session".into(),
        );
    }
    let array = OwnedArray(array);
    let mut windows = Vec::new();
    // SAFETY: the Copy API guarantees a CFArray of window dictionaries. Its owner
    // lives until this function returns; every borrowed value is type-checked.
    unsafe {
        for index in 0..CFArrayGetCount(array.0) {
            let dict = CFArrayGetValueAtIndex(array.0, index);
            if dict.is_null() || CFGetTypeID(dict) != CFDictionaryGetTypeID() {
                continue;
            }
            let get = |key| CFDictionaryGetValue(dict, key);
            let Some(id) = number(get(kCGWindowNumber)).and_then(|n| u32::try_from(n).ok()) else {
                continue;
            };
            let Some(pid) = number(get(kCGWindowOwnerPID)).and_then(|n| i32::try_from(n).ok())
            else {
                continue;
            };
            let bounds = get(kCGWindowBounds);
            let mut rect = Rect::default();
            if bounds.is_null()
                || CFGetTypeID(bounds) != CFDictionaryGetTypeID()
                || !CGRectMakeWithDictionaryRepresentation(bounds, &mut rect)
            {
                continue;
            }
            let visible = get(kCGWindowIsOnscreen);
            windows.push(Window {
                id,
                pid,
                owner: string(get(kCGWindowOwnerName)).unwrap_or_default(),
                title: string(get(kCGWindowName)).filter(|s| !s.is_empty()),
                layer: number(get(kCGWindowLayer)).unwrap_or(-1),
                on_screen: !visible.is_null()
                    && CFGetTypeID(visible) == CFBooleanGetTypeID()
                    && CFBooleanGetValue(visible),
                bounds: Bounds {
                    x: rect.origin.x,
                    y: rect.origin.y,
                    width: rect.size.width,
                    height: rect.size.height,
                },
            });
        }
    }
    windows.sort_by_key(|window| (window.pid, window.id));
    Ok(windows)
}
