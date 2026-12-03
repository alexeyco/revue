//! macOS keyboard-layout adapter: resolves a typed character to the command
//! character on the same physical key in the US layout, via Carbon TIS and
//! UCKeyTranslate. Works for any active layout (no language tables). TIS must
//! be called on the main thread (macOS 14+ asserts otherwise); the terminal
//! event loop is the main thread.

use std::collections::HashMap;
use std::ffi::c_void;

use crate::core::application::ports::LayoutPort;

type TISInputSourceRef = *const c_void;
type CFDataRef = *const c_void;
type CFStringRef = *const c_void;
/// The event-tap state ID (CGEventSourceStateID is a plain C enum).
type CGEventSourceStateID = i32;
/// `kCGEventSourceStateCombinedSessionState`, the state the input system
/// reports for the current login session.
const COMBINED_SESSION_STATE: CGEventSourceStateID = 0;

const KEY_ACTION_DOWN: u16 = 0;
const NO_DEAD_KEYS: u32 = 1;
/// Carbon modifier bits shifted right 8, as UCKeyTranslate expects.
const SHIFT: u32 = 2;

/// Virtual key codes of the Shift keys (Carbon Events.h: kVK_Shift,
/// kVK_RightShift).
const VK_SHIFT: u16 = 0x38;
const VK_RIGHT_SHIFT: u16 = 0x3C;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn TISCopyCurrentKeyboardLayoutInputSource() -> TISInputSourceRef;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> TISInputSourceRef;
    fn TISGetInputSourceProperty(source: TISInputSourceRef, key: CFStringRef) -> *mut c_void;
    fn UCKeyTranslate(
        layout: *const u8,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard_type: u32,
        options: u32,
        dead_key_state: *mut u32,
        max_length: usize,
        actual_length: *mut usize,
        unicode: *mut u16,
    ) -> i32;
    fn LMGetKbdType() -> u32;
    static kTISPropertyUnicodeKeyLayoutData: CFStringRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataGetBytePtr(data: CFDataRef) -> *const u8;
    fn CFRelease(cf: *const c_void);
}

/// True when a Shift key is physically down on this Mac — the pi-style
/// fallback for terminals that report a plain Return for Shift+Enter (Rex,
/// Apple's Terminal): the state is read while the key event is processed,
/// which is while the user still holds Shift. Meaningful only when the
/// terminal runs on the same machine.
pub fn shift_held() -> bool {
    // SAFETY: reads the combined event-tap key state; no side effects.
    unsafe {
        CGEventSourceKeyState(COMBINED_SESSION_STATE, VK_SHIFT)
            || CGEventSourceKeyState(COMBINED_SESSION_STATE, VK_RIGHT_SHIFT)
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state: CGEventSourceStateID, key: u16) -> bool;
}

pub struct LayoutAdapter {
    /// Reverse map cached per active layout (identified by its data pointer).
    cache: Option<(*const u8, HashMap<char, char>)>,
}

impl LayoutAdapter {
    pub fn new() -> Self {
        Self { cache: None }
    }

    fn map(&mut self) -> Option<&HashMap<char, char>> {
        // SAFETY: TIS copies return retained sources we release; the layout
        // bytes stay valid while the source is retained. Main thread only.
        unsafe {
            let source = TISCopyCurrentKeyboardLayoutInputSource();
            if source.is_null() {
                return None;
            }
            let data =
                TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) as CFDataRef;
            let ptr = if data.is_null() {
                std::ptr::null()
            } else {
                CFDataGetBytePtr(data)
            };
            if let Some((cached, _)) = &self.cache
                && *cached == ptr
                && !ptr.is_null()
            {
                CFRelease(source);
                return self.cache.as_ref().map(|(_, m)| m);
            }
            let map = if ptr.is_null() {
                HashMap::new()
            } else {
                build_map(ptr)
            };
            CFRelease(source);
            self.cache = Some((ptr, map));
            self.cache.as_ref().map(|(_, m)| m)
        }
    }
}

impl Default for LayoutAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutPort for LayoutAdapter {
    fn command_char(&mut self, typed: char) -> Option<char> {
        self.map()?.get(&typed).copied()
    }
}

/// Character -> (physical key code, shift) in the active layout, then the
/// same physical key in the ASCII-capable (US) layout -> command character.
unsafe fn build_map(current: *const u8) -> HashMap<char, char> {
    let mut reverse: HashMap<char, (u16, bool)> = HashMap::new();
    for code in 0..128u16 {
        for (modifiers, shifted) in [(0u32, false), (SHIFT, true)] {
            if let Some(c) = unsafe { translate(current, code, modifiers) } {
                reverse.entry(c).or_insert((code, shifted));
            }
        }
    }
    // SAFETY: the ASCII-capable source is retained until released below.
    unsafe {
        let us = TISCopyCurrentASCIICapableKeyboardLayoutInputSource();
        if us.is_null() {
            return HashMap::new();
        }
        let data = TISGetInputSourceProperty(us, kTISPropertyUnicodeKeyLayoutData) as CFDataRef;
        let mut map = HashMap::new();
        if !data.is_null() {
            let us_layout = CFDataGetBytePtr(data);
            for (c, (code, shifted)) in reverse {
                let modifiers = if shifted { SHIFT } else { 0 };
                if let Some(command) = translate(us_layout, code, modifiers) {
                    map.insert(c, command);
                }
            }
        }
        CFRelease(us);
        map
    }
}

unsafe fn translate(layout: *const u8, code: u16, modifiers: u32) -> Option<char> {
    let mut dead_state: u32 = 0;
    let mut buf = [0u16; 4];
    let mut len: usize = 0;
    // SAFETY: `layout` points into retained TIS data; the output buffers are
    // valid for the call's duration.
    let status = unsafe {
        UCKeyTranslate(
            layout,
            code,
            KEY_ACTION_DOWN,
            modifiers,
            LMGetKbdType(),
            NO_DEAD_KEYS,
            &mut dead_state,
            buf.len(),
            &mut len,
            buf.as_mut_ptr(),
        )
    };
    if status != 0 || len == 0 {
        return None;
    }
    char::from_u32(buf[0] as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    /// Live TIS check; run single-threaded so TIS is called on the main thread:
    /// `cargo test --lib layout -- --ignored --test-threads=1`.
    #[test]
    #[ignore]
    fn live_layout_resolves_space_and_letters() {
        let mut adapter = LayoutAdapter::new();
        // Space is layout-independent: physical key 49 is space in the US too.
        assert_eq!(adapter.command_char(' '), Some(' '));
        // The active layout's own letters resolve to US commands; in the US
        // layout this is the identity, in a Cyrillic layout ф -> a.
        let a = adapter.command_char('a');
        assert!(a.is_none() || a == Some('a'));
    }
}
