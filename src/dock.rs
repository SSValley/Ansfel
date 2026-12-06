//! Targeted Dock cleanup, called only after the combined quit has succeeded.
use std::{
    ffi::{CStr, c_char, c_void},
    ptr::NonNull,
};
type Ref = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Ref);
    fn CFGetTypeID(value: Ref) -> usize;
    fn CFArrayGetTypeID() -> usize;
    fn CFDictionaryGetTypeID() -> usize;
    fn CFArrayGetCount(value: Ref) -> isize;
    fn CFArrayGetValueAtIndex(value: Ref, index: isize) -> Ref;
    fn CFArrayCreateMutableCopy(allocator: Ref, capacity: isize, array: Ref) -> *mut c_void;
    fn CFArrayRemoveValueAtIndex(array: *mut c_void, index: isize);
    fn CFDictionaryGetValue(dict: Ref, key: Ref) -> Ref;
    fn CFStringCreateWithCString(allocator: Ref, text: *const c_char, encoding: u32) -> Ref;
    fn CFPreferencesCopyAppValue(key: Ref, domain: Ref) -> Ref;
    fn CFPreferencesSetAppValue(key: Ref, value: Ref, domain: Ref);
    fn CFPreferencesAppSynchronize(domain: Ref) -> bool;
}

struct Owned(NonNull<c_void>);
impl Owned {
    fn ptr(&self) -> Ref {
        self.0.as_ptr()
    }
    fn from_raw(value: Ref) -> Result<Self, String> {
        NonNull::new(value.cast_mut())
            .map(Self)
            .ok_or_else(|| "Could not allocate Dock preference data".into())
    }
    fn text(value: &CStr) -> Result<Self, String> {
        // SAFETY: input is NUL-terminated; null allocator means default allocator.
        Self::from_raw(unsafe {
            CFStringCreateWithCString(std::ptr::null(), value.as_ptr(), 0x0800_0100)
        })
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: owns a non-null +1 reference from a CF Create/Copy API.
        unsafe { CFRelease(self.ptr()) }
    }
}

/// Removes only matching application IDs from pinned and recently used apps.
/// Keeps the contents, order, and all preferences of unrelated Dock items.
pub fn remove_dofus_and_launcher_icons() -> Result<usize, String> {
    let domain = Owned::text(c"com.apple.dock")?;
    let tile_key = Owned::text(c"tile-data")?;
    let id_key = Owned::text(c"bundle-identifier")?;
    // SAFETY: domain is a valid owned CFString. Refresh the preference cache.
    if !unsafe { CFPreferencesAppSynchronize(domain.ptr()) } {
        return Err("Could not read the Dock preferences".into());
    }
    let mut changes = Vec::new();
    let mut removed = 0;
    for key in [c"persistent-apps", c"recent-apps"] {
        let key = Owned::text(key)?;
        // SAFETY: key and domain are valid CFStrings; result is owned or null.
        let array = unsafe { CFPreferencesCopyAppValue(key.ptr(), domain.ptr()) };
        if array.is_null() {
            continue;
        }
        let array = Owned::from_raw(array)?;
        // SAFETY: every value comes from a live CF container. Validate types
        // before dictionary access; mutable copy owns/retains its own elements.
        unsafe {
            if CFGetTypeID(array.ptr()) != CFArrayGetTypeID() {
                return Err(
                    "The Dock app list has an unexpected format; nothing was changed".into(),
                );
            }
            let copy = Owned::from_raw(CFArrayCreateMutableCopy(std::ptr::null(), 0, array.ptr()))?;
            let mut count = 0;
            for index in (0..CFArrayGetCount(array.ptr())).rev() {
                let entry = CFArrayGetValueAtIndex(array.ptr(), index);
                if entry.is_null() || CFGetTypeID(entry) != CFDictionaryGetTypeID() {
                    continue;
                }
                let tile = CFDictionaryGetValue(entry, tile_key.ptr());
                if tile.is_null() || CFGetTypeID(tile) != CFDictionaryGetTypeID() {
                    continue;
                }
                let id = crate::macos::string(CFDictionaryGetValue(tile, id_key.ptr()));
                if id
                    .as_deref()
                    .is_some_and(crate::is_dofus_or_launcher_dock_id)
                {
                    CFArrayRemoveValueAtIndex(copy.0.as_ptr(), index);
                    count += 1;
                }
            }
            if count > 0 {
                removed += count;
                changes.push((key, copy));
            }
        }
    }
    if removed == 0 {
        return Ok(0);
    }
    // SAFETY: all keys, values, and domain are owned valid CF objects. Only the
    // two changed arrays are written; other Dock settings are never rewritten.
    unsafe {
        for (key, array) in &changes {
            CFPreferencesSetAppValue(key.ptr(), array.ptr(), domain.ptr());
        }
        if !CFPreferencesAppSynchronize(domain.ptr()) {
            return Err("Could not save Dock changes".into());
        }
    }
    // The Dock automatically relaunches; SIGTERM makes it reload its saved lists.
    // No Dock restart is needed if no matching entry was found.
    let result = std::process::Command::new("/usr/bin/killall")
        .args(["-TERM", "Dock"])
        .output()
        .map_err(|error| format!("Dock entries removed, but refresh failed: {error}"))?;
    if !result.status.success() {
        return Err("Dock entries removed, but the Dock could not be refreshed".into());
    }
    Ok(removed)
}
