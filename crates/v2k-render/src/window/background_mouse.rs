//! Device motion of the mouse while the window does not capture the pointer.
//!
//! Retail's mouse thread reads a DirectInput relative mouse in the
//! background and totals every sample (`FUN_004AC430`), so motion made while
//! the window is unfocused, or the pointer is free in a menu, still reaches
//! the total. SDL reports no such motion. On Windows, raw input registered
//! with an input sink delivers the same unaccelerated device counts to a
//! window of our own, in any focus state. Cursor positions would not do: they
//! clamp at the screen edge and carry the pointer's acceleration.
//!
//! The process has one raw mouse registration, which SDL's relative mouse
//! mode takes for itself, so this reader listens only while the pointer is
//! not captured and gives the registration back before SDL captures it.

#[cfg(any(windows, test))]
use std::sync::atomic::{AtomicI32, Ordering};
#[cfg(windows)]
use std::sync::Arc;

/// The motion read since the last [`BackgroundMouse::take`], in device
/// counts (positive right and down).
#[cfg(any(windows, test))]
#[derive(Default)]
struct Motion {
    x: AtomicI32,
    y: AtomicI32,
}

/// Add one raw sample to the running motion. A device that reports an
/// absolute position (remote desktop, a tablet) has no counts to give and is
/// left out.
#[cfg(any(windows, test))]
fn add_raw_sample(motion: &Motion, absolute: bool, x: i32, y: i32) {
    if absolute {
        return;
    }
    motion.x.fetch_add(x, Ordering::Relaxed);
    motion.y.fetch_add(y, Ordering::Relaxed);
}

#[cfg(windows)]
pub struct BackgroundMouse {
    motion: Arc<Motion>,
    window: isize,
    listening: bool,
}

#[cfg(windows)]
mod win32 {
    use super::{add_raw_sample, Motion};
    use std::ffi::c_void;
    use std::sync::Arc;

    const WM_INPUT: u32 = 0x00FF;
    const RID_INPUT: u32 = 0x1000_0003;
    const RIM_TYPEMOUSE: u32 = 0;
    const MOUSE_MOVE_ABSOLUTE: u16 = 1;
    const RIDEV_REMOVE: u32 = 0x0000_0001;
    const RIDEV_INPUTSINK: u32 = 0x0000_0100;
    const HWND_MESSAGE: isize = -3;

    #[repr(C)]
    struct WindowClass {
        style: u32,
        procedure: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
        class_extra: i32,
        window_extra: i32,
        instance: *mut c_void,
        icon: *mut c_void,
        cursor: *mut c_void,
        background: *mut c_void,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[repr(C)]
    struct Message {
        window: isize,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct RawInputDevice {
        usage_page: u16,
        usage: u16,
        flags: u32,
        target: isize,
    }

    #[repr(C)]
    struct RawInputHeader {
        kind: u32,
        size: u32,
        device: usize,
        w_param: usize,
    }

    #[repr(C)]
    struct RawMouse {
        flags: u16,
        buttons: u32,
        raw_buttons: u32,
        last_x: i32,
        last_y: i32,
        extra: u32,
    }

    #[repr(C)]
    struct RawInput {
        header: RawInputHeader,
        mouse: RawMouse,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(class: *const WindowClass) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            window_name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            parent: isize,
            menu: *mut c_void,
            instance: *mut c_void,
            parameter: *mut c_void,
        ) -> isize;
        fn DefWindowProcW(window: isize, message: u32, w_param: usize, l_param: isize) -> isize;
        fn GetMessageW(message: *mut Message, window: isize, min: u32, max: u32) -> i32;
        fn DispatchMessageW(message: *const Message) -> isize;
        fn RegisterRawInputDevices(devices: *const RawInputDevice, count: u32, size: u32) -> i32;
        fn GetRawInputData(
            raw_input: isize,
            command: u32,
            data: *mut c_void,
            size: *mut u32,
            header_size: u32,
        ) -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    }

    // The window procedure has no user data of its own before the window
    // exists, so the one reader's motion is shared through this slot.
    static MOTION: std::sync::OnceLock<Arc<Motion>> = std::sync::OnceLock::new();

    unsafe extern "system" fn procedure(
        window: isize,
        message: u32,
        w_param: usize,
        l_param: isize,
    ) -> isize {
        if message == WM_INPUT {
            let mut input = std::mem::MaybeUninit::<RawInput>::zeroed();
            let mut size = std::mem::size_of::<RawInput>() as u32;
            // SAFETY: `input` is as large as `size` says; the call fills it
            // for the WM_INPUT handle it was given.
            let read = unsafe {
                GetRawInputData(
                    l_param,
                    RID_INPUT,
                    input.as_mut_ptr().cast(),
                    &mut size,
                    std::mem::size_of::<RawInputHeader>() as u32,
                )
            };
            if read != u32::MAX {
                // SAFETY: zero-initialised, and `read` bytes were written.
                let input = unsafe { input.assume_init() };
                if input.header.kind == RIM_TYPEMOUSE {
                    if let Some(motion) = MOTION.get() {
                        let mouse = &input.mouse;
                        add_raw_sample(
                            motion,
                            mouse.flags & MOUSE_MOVE_ABSOLUTE != 0,
                            mouse.last_x,
                            mouse.last_y,
                        );
                    }
                }
            }
        }
        // SAFETY: the arguments are the ones this procedure was called with.
        unsafe { DefWindowProcW(window, message, w_param, l_param) }
    }

    /// Create the message-only window on its own thread, which then pumps
    /// its messages for the life of the process. `None` if Windows refuses.
    pub fn start(motion: &Arc<Motion>) -> Option<isize> {
        let _ = MOTION.set(Arc::clone(motion));
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("v2k-background-mouse".into())
            .spawn(move || {
                let class_name: Vec<u16> = "V2KBackgroundMouse\0".encode_utf16().collect();
                // SAFETY: plain Win32 calls with valid, NUL-terminated names
                // and a procedure of the declared signature.
                let window = unsafe {
                    let instance = GetModuleHandleW(std::ptr::null());
                    let class = WindowClass {
                        style: 0,
                        procedure,
                        class_extra: 0,
                        window_extra: 0,
                        instance,
                        icon: std::ptr::null_mut(),
                        cursor: std::ptr::null_mut(),
                        background: std::ptr::null_mut(),
                        menu_name: std::ptr::null(),
                        class_name: class_name.as_ptr(),
                    };
                    RegisterClassW(&class);
                    CreateWindowExW(
                        0,
                        class_name.as_ptr(),
                        class_name.as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        HWND_MESSAGE,
                        std::ptr::null_mut(),
                        instance,
                        std::ptr::null_mut(),
                    )
                };
                let _ = sender.send(window);
                if window == 0 {
                    return;
                }
                let mut message = std::mem::MaybeUninit::<Message>::zeroed();
                // SAFETY: `message` is a valid MSG for the calls to fill.
                unsafe {
                    while GetMessageW(message.as_mut_ptr(), 0, 0, 0) > 0 {
                        DispatchMessageW(message.as_ptr());
                    }
                }
            })
            .ok()?;
        match receiver.recv() {
            Ok(window) if window != 0 => Some(window),
            _ => None,
        }
    }

    #[cfg(test)]
    #[test]
    fn raw_input_structs_match_the_windows_layout() {
        // RAWMOUSE is 24 bytes; RAWINPUTHEADER is 16 on 32-bit, 24 on 64-bit.
        assert_eq!(std::mem::size_of::<RawMouse>(), 24);
        assert_eq!(
            std::mem::size_of::<RawInputHeader>(),
            8 + 2 * std::mem::size_of::<usize>()
        );
        assert_eq!(
            std::mem::size_of::<RawInputDevice>(),
            8 + std::mem::size_of::<usize>()
        );
    }

    /// Register (`window` set) or remove the process's raw mouse device.
    pub fn register(window: Option<isize>) -> bool {
        let device = RawInputDevice {
            usage_page: 1,
            usage: 2,
            flags: if window.is_some() {
                RIDEV_INPUTSINK
            } else {
                RIDEV_REMOVE
            },
            target: window.unwrap_or(0),
        };
        // SAFETY: one valid device description of the declared size.
        unsafe {
            RegisterRawInputDevices(&device, 1, std::mem::size_of::<RawInputDevice>() as u32) != 0
        }
    }
}

#[cfg(windows)]
impl BackgroundMouse {
    /// The reader, not yet listening. `None` if its window cannot be made.
    pub fn new() -> Option<Self> {
        let motion = Arc::new(Motion::default());
        let window = win32::start(&motion)?;
        Some(Self {
            motion,
            window,
            listening: false,
        })
    }

    /// Listen (or stop). Stop before SDL captures the pointer: removing the
    /// registration afterwards would take SDL's with it.
    pub fn set_listening(&mut self, listening: bool) {
        if self.listening == listening {
            return;
        }
        if win32::register(listening.then_some(self.window)) {
            self.listening = listening;
        } else {
            eprintln!("Background mouse: raw input registration failed");
        }
    }

    /// The motion since the previous call.
    pub fn take(&self) -> (i32, i32) {
        (
            self.motion.x.swap(0, Ordering::Relaxed),
            self.motion.y.swap(0, Ordering::Relaxed),
        )
    }
}

/// Without background device motion the option has no effect.
#[cfg(not(windows))]
pub struct BackgroundMouse;

#[cfg(not(windows))]
impl BackgroundMouse {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn set_listening(&mut self, _listening: bool) {}

    pub fn take(&self) -> (i32, i32) {
        (0, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_samples_add_up_and_absolute_ones_are_left_out() {
        let motion = Motion::default();
        add_raw_sample(&motion, false, 3, -2);
        add_raw_sample(&motion, false, 4, 5);
        add_raw_sample(&motion, true, 1000, 1000);
        assert_eq!(motion.x.swap(0, Ordering::Relaxed), 7);
        assert_eq!(motion.y.swap(0, Ordering::Relaxed), 3);
        assert_eq!(motion.x.load(Ordering::Relaxed), 0);
    }

    // Registers and removes the process's raw mouse device without moving
    // anything: the plumbing, not the counts, which only a real mouse gives.
    #[cfg(windows)]
    #[test]
    fn the_reader_registers_for_background_input_and_gives_it_back() {
        let mut mouse = BackgroundMouse::new().expect("message-only window");
        mouse.set_listening(true);
        assert!(mouse.listening);
        assert_eq!(mouse.take(), (0, 0));
        mouse.set_listening(false);
        assert!(!mouse.listening);
    }
}
