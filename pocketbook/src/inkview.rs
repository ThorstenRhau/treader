//! PocketBook's InkView, loaded when the program runs, so that nothing of it is
//! needed to build. All `unsafe` code for it is here. The names, types and
//! numbers are those of `inkview.h` in both build kits.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem;
use std::time::Duration;

const LIBRARY: &CStr = c"libinkview.so";

/// The event numbers that have a use, and the codes of the page buttons.
pub mod event {
    pub const INIT: i32 = 21;
    pub const EXIT: i32 = 22;
    pub const SHOW: i32 = 23;
    pub const HIDE: i32 = 24;
    pub const KEYPRESS: i32 = 25;
    pub const POINTERUP: i32 = 29;
    pub const POINTERDOWN: i32 = 30;
    pub const POINTERMOVE: i32 = 31;
    pub const POINTERDRAG: i32 = 44;
    pub const POINTERCANCEL: i32 = 45;
    pub const FSCHANGED: i32 = 73;
    pub const FOREGROUND: i32 = 151;
    pub const BACKGROUND: i32 = 152;
    pub const SUBTASKCLOSE: i32 = 153;
    pub const SAVESTATE: i32 = 155;
    pub const USBSTORE_IN: i32 = 163;

    /// The page buttons, as `IV_KEY_*`.
    pub const KEY_PREV: i32 = 0x18;
    pub const KEY_NEXT: i32 = 0x19;
    pub const KEY_PREV2: i32 = 0x1c;
    pub const KEY_NEXT2: i32 = 0x1d;
}

/// `PANEL_DISABLED`: no status bar.
const NO_PANEL: c_int = 0;
/// The library, by the name that Kobalt finds it with.
const BOOKSHELF: &CStr = c"/ebrmain/bin/bookshelf.app";

pub type Handler = extern "C" fn(c_int, c_int, c_int) -> c_int;
pub type Timer = extern "C" fn();

/// `icanvas`: the framebuffer of a task.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Canvas {
    pub width: c_int,
    pub height: c_int,
    /// Bytes from one row to the next.
    pub scanline: c_int,
    /// Bits for each pixel.
    pub depth: c_int,
    clip_x: [c_int; 2],
    clip_y: [c_int; 2],
    address: *mut u8,
}

#[cfg(target_arch = "arm")]
const _: () = assert!(mem::size_of::<Canvas>() == 36);

impl Canvas {
    /// Copies a gray image into the framebuffer. False if it has a form that
    /// this cannot write.
    pub fn draw(&self, gray: &[u8], width: usize) -> bool {
        let bytes = self.depth as usize / 8;
        let row = self.width as usize * bytes;
        let scanline = self.scanline as usize;
        if self.address.is_null() || bytes == 0 || row > scanline {
            return false;
        }
        // SAFETY: the framebuffer has `height` rows of `scanline` bytes, and
        // only this thread draws.
        let target = unsafe {
            std::slice::from_raw_parts_mut(self.address, scanline * self.height as usize)
        };
        copy(gray, width, target, scanline, bytes);
        true
    }
}

/// Opens a library, which stays open until the program ends.
pub(crate) fn open_library(name: &CStr) -> Result<*mut c_void, String> {
    // SAFETY: `name` is a C string. The constructors of a system library that
    // runs here are those that every program linked against it runs.
    let handle = unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL) };
    if handle.is_null() {
        // SAFETY: after a failed dlopen it returns a C string or null.
        let why = unsafe { libc::dlerror() };
        let why = (!why.is_null()).then(|| unsafe { CStr::from_ptr(why) });
        return Err(format!("cannot load {name:?}: {why:?}"));
    }
    Ok(handle)
}

/// A function of a library.
///
/// # Safety
/// `T` must be a function pointer with the signature that the function has.
pub(crate) unsafe fn symbol<T: Copy>(library: *mut c_void, name: &CStr) -> Option<T> {
    assert_eq!(mem::size_of::<T>(), mem::size_of::<*mut c_void>());
    // SAFETY: `library` comes from dlopen and `name` is a C string.
    let address = unsafe { libc::dlsym(library, name.as_ptr()) };
    // SAFETY: the caller promises that `T` is the function's type.
    (!address.is_null()).then(|| unsafe { mem::transmute_copy(&address) })
}

macro_rules! functions {
    (
        needed { $($needed:ident: $needed_type:ty,)* }
        optional { $($optional:ident: $optional_type:ty,)* }
    ) => {
        /// The functions of InkView, looked up once.
        #[allow(non_snake_case)]
        #[derive(Clone, Copy)]
        pub struct InkView {
            $($needed: $needed_type,)*
            $($optional: Option<$optional_type>,)*
        }

        impl InkView {
            /// Fails if the library or a needed function is missing.
            pub fn load() -> Result<Self, String> {
                let library = open_library(LIBRARY)?;
                // SAFETY: each type is that of the function in `inkview.h` or
                // `inkinternal.h`.
                unsafe {
                    Ok(InkView {
                        $($needed: symbol(library, &c_name(concat!(stringify!($needed), "\0")))
                            .ok_or(concat!("InkView has no ", stringify!($needed)))?,)*
                        $($optional: symbol(library, &c_name(concat!(stringify!($optional), "\0"))),)*
                    })
                }
            }
        }
    };
}

fn c_name(name: &'static str) -> &'static CStr {
    CStr::from_bytes_with_nul(name.as_bytes()).unwrap_or_default()
}

functions! {
    needed {
        InkViewMain: unsafe extern "C" fn(Handler),
        CloseApp: unsafe extern "C" fn(),
        OpenScreen: unsafe extern "C" fn(),
        SetPanelType: unsafe extern "C" fn(c_int),
        iv_fullscreen: unsafe extern "C" fn(),
        GetOrientation: unsafe extern "C" fn() -> c_int,
        SetOrientation: unsafe extern "C" fn(c_int),
        GetTaskFramebuffer: unsafe extern "C" fn(c_int) -> *mut Canvas,
        GetCurrentTask: unsafe extern "C" fn() -> c_int,
        get_screen_dpi: unsafe extern "C" fn() -> c_int,
        FullUpdate: unsafe extern "C" fn(),
        PartialUpdate: unsafe extern "C" fn(c_int, c_int, c_int, c_int),
        SetWeakTimer: unsafe extern "C" fn(*const c_char, Timer, c_int),
        ClearTimer: unsafe extern "C" fn(Timer),
        iv_sleepmode: unsafe extern "C" fn(c_int),
        get_keylock: unsafe extern "C" fn() -> c_int,
    }
    optional {
        GetCurrentProfile: unsafe extern "C" fn() -> *const c_char,
        GetSoftwareVersion: unsafe extern "C" fn() -> *const c_char,
        SetActiveTask: unsafe extern "C" fn(c_int, c_int) -> c_int,
        FindTaskByAppName: unsafe extern "C" fn(*const c_char) -> c_int,
        SendEventTo: unsafe extern "C" fn(c_int, c_int, c_int, c_int) -> c_int,
        GetFrontlightState: unsafe extern "C" fn() -> c_int,
        GetFrontlightColor: unsafe extern "C" fn() -> c_int,
        GetFrontlightEnabled: unsafe extern "C" fn() -> c_int,
        SetFrontlightStateEx: unsafe extern "C" fn(c_int, c_int),
        SetFrontlightEnabled: unsafe extern "C" fn(c_int),
        SetFrontlightColor: unsafe extern "C" fn(c_int),
        // The automatic modes, from `inkinternal.h` of the hard-float kit.
        hw_is_frontlight_auto_supported: unsafe extern "C" fn() -> c_int,
        hw_is_frontlight_auto: unsafe extern "C" fn() -> c_int,
        hw_set_frontlight_auto_enabled: unsafe extern "C" fn(c_int),
        hw_is_frontlight_color_auto: unsafe extern "C" fn() -> c_int,
        hw_set_frontlight_color_auto_enabled: unsafe extern "C" fn(c_int),
    }
}

/// The C string at `text`, if there is one.
///
/// # Safety
/// `text` is null or a C string that is not changed while this reads it.
pub(crate) unsafe fn string(text: *const c_char) -> Option<String> {
    // SAFETY: the caller promises it.
    (!text.is_null()).then(|| {
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    })
}

// SAFETY of the calls below, if not said otherwise: the function was looked up
// with the signature of the header, and it takes no pointers from us.
impl InkView {
    /// Takes the screen as Kobalt does: upright, without the status bar.
    /// Returns the orientation from before, which InkView knows only once the
    /// screen is open.
    pub fn open_screen(&self) -> i32 {
        unsafe {
            (self.OpenScreen)();
            let orientation = (self.GetOrientation)();
            if orientation != 0 {
                (self.SetOrientation)(0);
            }
            (self.SetPanelType)(NO_PANEL);
            (self.iv_fullscreen)();
            orientation
        }
    }

    /// Hands every event to `handler`. It most likely never returns: after
    /// [`close`](Self::close), InkView sends hide and exit and ends the process.
    pub fn main_loop(&self, handler: Handler) {
        // SAFETY: `handler` is a function of the type that it takes.
        unsafe { (self.InkViewMain)(handler) }
    }

    pub fn close(&self) {
        unsafe { (self.CloseApp)() }
    }

    pub fn task(&self) -> i32 {
        unsafe { (self.GetCurrentTask)() }
    }

    /// Makes our task the one that is shown. InkView's updates return without
    /// drawing while another task is, and nothing in InkView does this for a
    /// program that starts, so it is called at `EVT_INIT`, as Kobalt does.
    pub fn activate(&self) {
        if let Some(set) = self.SetActiveTask {
            unsafe { set(self.task(), 0) };
        }
    }

    /// Has the library read its database again, if it runs.
    pub fn tell_library(&self) {
        if let (Some(find), Some(send)) = (self.FindTaskByAppName, self.SendEventTo) {
            // SAFETY: the name is a C string that lives as long as the program.
            unsafe {
                let task = find(BOOKSHELF.as_ptr());
                if task > 0 {
                    send(task, event::FSCHANGED, 0, 0);
                }
            }
        }
    }

    pub fn dpi(&self) -> i32 {
        unsafe { (self.get_screen_dpi)() }
    }

    /// The name of the user's profile. It names the user, so it must not leave
    /// the device.
    pub fn profile(&self) -> Option<String> {
        // SAFETY: InkView returns null or its own C string.
        unsafe { string(self.GetCurrentProfile?()) }
    }

    /// The model and the version of the firmware, such as `U710.6.10.3462`.
    pub fn software_version(&self) -> Option<String> {
        // SAFETY: InkView returns null or its own C string.
        unsafe { string(self.GetSoftwareVersion?()) }
    }

    pub fn keylock(&self) -> i32 {
        unsafe { (self.get_keylock)() }
    }

    /// Lets the device sleep between events.
    pub fn allow_sleep(&self) {
        unsafe { (self.iv_sleepmode)(1) }
    }

    /// In percent, 0 while the light is off. None if the device cannot read or
    /// set it.
    pub fn brightness(&self) -> Option<i32> {
        self.SetFrontlightStateEx?;
        self.SetFrontlightEnabled?;
        let (is_on, read) = (self.GetFrontlightEnabled?, self.GetFrontlightState?);
        let percent = unsafe { if is_on() == 0 { 0 } else { read() } };
        (percent >= 0).then_some(percent)
    }

    /// In percent, where 100 is the warmest, as seen on the Q. None if the device
    /// cannot read or set it.
    pub fn warmth(&self) -> Option<i32> {
        self.SetFrontlightColor?;
        let percent = unsafe { self.GetFrontlightColor?() };
        (percent >= 0).then_some(percent)
    }

    /// Changes the brightness, in the order in which Kobalt does, and switches
    /// the automatic one off. Only a kept value is stored, and switches the
    /// light on, or off at 0.
    pub fn set_brightness(&self, percent: i32, is_kept: bool) {
        unsafe {
            if self
                .hw_is_frontlight_auto_supported
                .is_some_and(|read| read() > 0)
                && self.hw_is_frontlight_auto.is_some_and(|read| read() != 0)
                && let Some(set) = self.hw_set_frontlight_auto_enabled
            {
                set(0);
            }
            if let Some(set) = self.SetFrontlightStateEx {
                set(percent, (!is_kept).into());
            }
            if is_kept && let Some(set) = self.SetFrontlightEnabled {
                set((percent > 0).into());
            }
        }
    }

    /// Changes the warmth, which InkView stores, and switches the automatic one
    /// off.
    pub fn set_warmth(&self, percent: i32) {
        unsafe {
            if self
                .hw_is_frontlight_color_auto
                .is_some_and(|read| read() != 0)
                && let Some(set) = self.hw_set_frontlight_color_auto_enabled
            {
                set(0);
            }
            if let Some(set) = self.SetFrontlightColor {
                set(percent);
            }
        }
    }

    /// Sends the whole framebuffer to the panel with a flash.
    pub fn full_update(&self) {
        unsafe { (self.FullUpdate)() }
    }

    /// Sends the whole framebuffer to the panel without one.
    pub fn partial_update(&self, canvas: &Canvas) {
        unsafe { (self.PartialUpdate)(0, 0, canvas.width, canvas.height) }
    }

    /// Keeps the device from sleeping until [`allow_sleep`](Self::allow_sleep).
    pub fn hold_awake(&self) {
        unsafe { (self.iv_sleepmode)(0) }
    }

    /// Runs `timer` once.
    pub fn weak_timer(&self, name: &'static CStr, timer: Timer, after: Duration) {
        // SAFETY: the name lives as long as the program.
        unsafe { (self.SetWeakTimer)(name.as_ptr(), timer, after.as_millis() as c_int) }
    }

    pub fn clear_timer(&self, timer: Timer) {
        // SAFETY: InkView only compares the address.
        unsafe { (self.ClearTimer)(timer) }
    }

    /// The framebuffer of this task. Each call attaches it to the process anew,
    /// and nothing here lets go of it, so a program that draws for long asks
    /// once and keeps the canvas.
    pub fn canvas(&self) -> Option<Canvas> {
        // SAFETY: InkView returns null or a canvas.
        unsafe {
            (self.GetTaskFramebuffer)((self.GetCurrentTask)())
                .as_ref()
                .copied()
        }
    }
}

/// Writes each gray pixel into all bytes of a pixel of `target`, row by row.
fn copy(gray: &[u8], width: usize, target: &mut [u8], scanline: usize, bytes: usize) {
    for (from, to) in gray.chunks(width).zip(target.chunks_mut(scanline)) {
        if bytes == 1 {
            // One copy of the row, not a `memset` for each pixel.
            let length = from.len().min(to.len());
            to[..length].copy_from_slice(&from[..length]);
        } else {
            for (pixel, to) in from.iter().zip(to.chunks_exact_mut(bytes)) {
                to.fill(*pixel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_canvas_is_drawn_into_again_and_again() {
        let mut memory = [9u8; 8];
        let canvas = Canvas {
            width: 2,
            height: 2,
            scanline: 4,
            depth: 8,
            clip_x: [0; 2],
            clip_y: [0; 2],
            address: memory.as_mut_ptr(),
        };
        assert!(canvas.draw(&[1, 2, 3, 4], 2));
        assert!(canvas.draw(&[5, 6, 7, 8], 2));
        assert_eq!(memory, [5, 6, 9, 9, 7, 8, 9, 9]);
    }

    #[test]
    fn rows_are_copied_past_the_gap_after_each_one() {
        let mut target = [9; 8];
        copy(&[1, 2, 3, 4], 2, &mut target, 4, 1);
        assert_eq!(target, [1, 2, 9, 9, 3, 4, 9, 9]);
    }

    #[test]
    fn a_row_that_is_too_long_is_cut_off() {
        let mut target = [9; 4];
        copy(&[1, 2, 3, 4, 5, 6], 3, &mut target, 2, 1);
        assert_eq!(target, [1, 2, 4, 5]);
    }

    #[test]
    fn a_pixel_of_three_bytes_gets_the_gray_value_three_times() {
        let mut target = [9; 8];
        copy(&[1, 2], 2, &mut target, 8, 3);
        assert_eq!(target, [1, 1, 1, 2, 2, 2, 9, 9]);
    }
}
