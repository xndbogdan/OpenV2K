use std::cell::Cell;
use std::time::Instant;

use sdl2::controller::{Axis, Button, GameController};
use sdl2::event::Event;
use sdl2::joystick::Joystick;
use sdl2::keyboard::{Keycode, Scancode};
use sdl2::mouse::{MouseButton, MouseWheelDirection};
use sdl2::Sdl;
use sdl2::VideoSubsystem;
use sdl2::{EventPump, GameControllerSubsystem, JoystickSubsystem};

use crate::config::DisplayModes;

mod background_mouse;
mod display;
mod pad;
use background_mouse::BackgroundMouse;
pub use display::{apply_display, display_modes, set_window_keeps_monitor};
use pad::{pad_button, Routing};
pub use pad::{PadButton, PadFamily};

/// Make this process per-monitor DPI aware, so windows, display modes and
/// the desktop are measured in physical pixels, as games are. Call it before
/// any window exists; SDL's own hint covers processes that start SDL first.
pub fn declare_dpi_awareness() {
    #[cfg(windows)]
    {
        use std::ffi::c_void;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetModuleHandleW(name: *const u16) -> *mut c_void;
            fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SetProcessDPIAware() -> i32;
        }
        type SetProcessDpiAwarenessContext = unsafe extern "system" fn(isize) -> i32;
        const PER_MONITOR_AWARE_V2: isize = -4;

        let user32: Vec<u16> = "user32.dll\0".encode_utf16().collect();
        // SAFETY: plain Win32 calls; the looked-up export has the declared
        // signature (Windows 10 1703 and later).
        unsafe {
            let module = GetModuleHandleW(user32.as_ptr());
            let set = if module.is_null() {
                std::ptr::null_mut()
            } else {
                GetProcAddress(module, b"SetProcessDpiAwarenessContext\0".as_ptr())
            };
            if !set.is_null() {
                let set: SetProcessDpiAwarenessContext = std::mem::transmute(set);
                if set(PER_MONITOR_AWARE_V2) != 0 {
                    return;
                }
            }
            // Older Windows: aware of the system DPI at least.
            SetProcessDPIAware();
        }
    }
}

/// Input events consumed by the game loop.
pub enum GameEvent {
    Quit,
    Resize(u32, u32),
    KeyDown(Keycode),
    KeyUp(Keycode),
    /// A character the keyboard layout produced. Controls follow the key's
    /// position (`physical_keycode`); typed text follows the layout, as the
    /// Windows dialog the game hands text entry to does.
    Text(char),
    /// Relative motion, reported only while the pointer is captured.
    MouseMotion {
        xrel: i32,
        yrel: i32,
    },
    /// Device motion read while the pointer is not captured (the window in
    /// the background, or a free pointer), when `PortFixes::
    /// ignore_background_mouse` is off. Retail's mouse reads it in every
    /// state.
    UncapturedMouseMotion {
        xrel: i32,
        yrel: i32,
    },
    MouseButtonDown(MouseButton),
    MouseButtonUp(MouseButton),
    /// Wheel notches, positive away from the player whatever the system's
    /// scrolling direction.
    MouseWheel {
        y: i32,
    },
    /// A positional control of the active game controller changed. Every
    /// press is matched by a release, also when the pad stops being active.
    PadButton {
        button: PadButton,
        pressed: bool,
    },
    /// A controller was plugged in after start-up.
    PadConnected {
        name: String,
    },
    /// A controller went away; `was_active` if it was the one in use.
    PadRemoved {
        name: String,
        was_active: bool,
    },
    /// Another pad became the active one.
    PadInUse {
        family: PadFamily,
    },
    FocusLost,
    FocusGained,
    AuxiliaryWindowClick {
        window_id: u32,
        x: i32,
        y: i32,
    },
    WindowClosed(u32),
}

/// How the game window treats the system pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerMode {
    /// Relative motion for craft control. SDL hides the pointer and keeps it
    /// inside the window.
    Captured,
    /// Free but invisible: V2000 hides the pointer over a full-screen game,
    /// menus included.
    Hidden,
    /// Free and visible.
    Visible,
}

impl PointerMode {
    /// Capture during focused gameplay unless a diagnostics window needs the
    /// pointer. Otherwise hide it over a focused full-screen game, as V2000's
    /// window procedure `FUN_00495A00` does, and show it everywhere else.
    pub fn for_frame(
        gameplay: bool,
        focused: bool,
        diagnostics_open: bool,
        fullscreen: bool,
    ) -> Self {
        if !focused || diagnostics_open {
            Self::Visible
        } else if gameplay {
            Self::Captured
        } else if fullscreen {
            Self::Hidden
        } else {
            Self::Visible
        }
    }
}

/// A standard game-controller pad in SDL's layout: sticks in
/// `-32768..=32767` (negative left and up), triggers in `0..=32767`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PadSnapshot {
    pub left_x: i16,
    pub left_y: i16,
    pub right_x: i16,
    pub right_y: i16,
    pub left_trigger: i16,
    pub right_trigger: i16,
    /// South (A), east (B), west (X), north (Y), left shoulder, right
    /// shoulder, back, start, left stick, right stick.
    pub buttons: [bool; 10],
}

/// One frame's state of the active controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerSample {
    /// A device SDL recognises as a standard game controller.
    Pad(PadSnapshot),
    /// Any other joystick: its first six axes and first 32 buttons, in the
    /// device's own order (bit `n` is button `n + 1`).
    Joystick { axes: [i16; 6], buttons: u32 },
}

const PAD_BUTTONS: [Button; 10] = [
    Button::A,
    Button::B,
    Button::X,
    Button::Y,
    Button::LeftShoulder,
    Button::RightShoulder,
    Button::Back,
    Button::Start,
    Button::LeftStick,
    Button::RightStick,
];

enum OpenController {
    Pad(GameController, PadFamily),
    Joystick(Joystick),
}

impl OpenController {
    fn instance_id(&self) -> u32 {
        match self {
            Self::Pad(pad, _) => pad.instance_id(),
            Self::Joystick(joystick) => joystick.instance_id(),
        }
    }

    fn name(&self) -> String {
        match self {
            Self::Pad(pad, _) => pad.name(),
            Self::Joystick(joystick) => joystick.name(),
        }
    }

    fn sample(&self) -> ControllerSample {
        match self {
            Self::Pad(pad, _) => ControllerSample::Pad(PadSnapshot {
                left_x: pad.axis(Axis::LeftX),
                left_y: pad.axis(Axis::LeftY),
                right_x: pad.axis(Axis::RightX),
                right_y: pad.axis(Axis::RightY),
                left_trigger: pad.axis(Axis::TriggerLeft),
                right_trigger: pad.axis(Axis::TriggerRight),
                buttons: PAD_BUTTONS.map(|button| pad.button(button)),
            }),
            Self::Joystick(joystick) => {
                let axes = std::array::from_fn(|index| joystick.axis(index as u32).unwrap_or(0));
                let buttons = (0..joystick.num_buttons().min(32))
                    .filter(|&index| joystick.button(index).unwrap_or(false))
                    .fold(0, |mask, index| mask | 1 << index);
                ControllerSample::Joystick { axes, buttons }
            }
        }
    }
}

/// Attached pads and joysticks, opened as SDL reports them. This stands in for
/// V2000's WinMM probe (`FUN_004AC110`, up to 16 joysticks) and its 20 ms poll
/// (`FUN_004AC2A0`); the game samples one device once per frame. That is the
/// device used last, or the first attached one until any is used.
struct Controllers {
    pads: GameControllerSubsystem,
    joysticks: JoystickSubsystem,
    open: Vec<OpenController>,
    routing: Routing,
    /// The first poll is over: devices opened from here on were plugged in.
    started: bool,
    /// The small-motor state last sent, and when.
    motor: Option<(bool, Instant)>,
}

/// Each routed change as the game's pad event.
/// The key a physical position has on a US keyboard. V2000 reads the
/// keyboard through DirectInput (`GetDeviceState`, binding rows hold DIK scan
/// codes), so a binding is a position whatever the Windows layout: A stays on
/// the key left of S on an AZERTY keyboard. Keys that carry the same meaning
/// in every layout keep SDL's own keycode.
fn physical_keycode(scancode: Option<Scancode>, layout_keycode: Keycode) -> Keycode {
    let Some(scancode) = scancode else {
        return layout_keycode;
    };
    let code = scancode as i32;
    let us = match code {
        // A..Z, then 1..9 and 0.
        4..=29 => 97 + (code - 4),
        30..=38 => 49 + (code - 30),
        39 => 48,
        // - = [ ] \ ; ' ` , . /
        45 => 45,
        46 => 61,
        47 => 91,
        48 => 93,
        49 => 92,
        51 => 59,
        52 => 39,
        53 => 96,
        54 => 44,
        55 => 46,
        56 => 47,
        _ => return layout_keycode,
    };
    Keycode::from_i32(us).unwrap_or(layout_keycode)
}

fn emit(changes: Vec<pad::Change>, events: &mut Vec<GameEvent>) {
    events.extend(
        changes
            .into_iter()
            .map(|(button, pressed)| GameEvent::PadButton { button, pressed }),
    );
}

impl Controllers {
    fn new(sdl: &Sdl) -> Result<Self, String> {
        Ok(Self {
            pads: sdl.game_controller()?,
            joysticks: sdl.joystick()?,
            open: Vec::new(),
            routing: Routing::default(),
            started: false,
            motor: None,
        })
    }

    fn is_joystick(&self, instance_id: u32) -> bool {
        self.open.iter().any(|open| {
            matches!(open, OpenController::Joystick(_)) && open.instance_id() == instance_id
        })
    }

    fn release_all(&mut self, events: &mut Vec<GameEvent>) {
        let mut changes = Vec::new();
        self.routing.release_all(&mut changes);
        emit(changes, events);
    }

    fn pad_button_changed(
        &mut self,
        instance_id: u32,
        button: Button,
        pressed: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(button) = pad_button(button) {
            self.route(events, |routing, changes| {
                routing.button(instance_id, button, pressed, changes)
            });
        }
    }

    fn pad_axis_moved(
        &mut self,
        instance_id: u32,
        axis: Axis,
        value: i16,
        events: &mut Vec<GameEvent>,
    ) {
        self.route(events, |routing, changes| {
            routing.axis(instance_id, axis, value, changes)
        });
    }

    /// Route one device input, announcing a change of active pad first.
    fn route(
        &mut self,
        events: &mut Vec<GameEvent>,
        input: impl FnOnce(&mut Routing, &mut Vec<pad::Change>),
    ) {
        let before = self.routing.active();
        let mut changes = Vec::new();
        input(&mut self.routing, &mut changes);
        let active = self.routing.active();
        if active != before {
            let family = self.open.iter().find_map(|open| match open {
                OpenController::Pad(_, family) if Some(open.instance_id()) == active => {
                    Some(*family)
                }
                _ => None,
            });
            if let Some(family) = family {
                events.push(GameEvent::PadInUse { family });
            }
        }
        emit(changes, events);
    }

    /// A plain joystick has no pad buttons; using it only makes it active.
    fn joystick_used(&mut self, instance_id: u32, events: &mut Vec<GameEvent>) {
        if self.is_joystick(instance_id) {
            self.route(events, |routing, changes| {
                routing.joystick_used(instance_id, changes)
            });
        }
    }

    /// SDL reports a pad's raw axes here too; `pad_axis_moved` has those.
    fn joystick_axis_moved(
        &mut self,
        instance_id: u32,
        axis: u8,
        value: i16,
        events: &mut Vec<GameEvent>,
    ) {
        if self.is_joystick(instance_id) {
            self.route(events, |routing, changes| {
                routing.joystick_axis(instance_id, axis, value, changes)
            });
        }
    }

    /// The active device, else the first attached one.
    fn sampled(&self) -> Option<&OpenController> {
        self.routing
            .active()
            .and_then(|active| self.open.iter().find(|open| open.instance_id() == active))
            .or_else(|| self.open.first())
    }

    /// Run or stop the sampled pad's small motor: the console pad's on/off
    /// actuator, SDL's high-frequency rumble at full speed (the nearest SDL
    /// equivalent; the DualShock motor has no speed control). SDL ends a rumble
    /// after its duration, so a running motor is renewed before that.
    fn set_small_motor(&mut self, on: bool) {
        const HOLD_MS: u32 = 100;
        let now = Instant::now();
        if self.motor.is_some_and(|(was_on, sent)| {
            was_on == on && (!on || now.duration_since(sent).as_millis() < u128::from(HOLD_MS / 2))
        }) {
            return;
        }
        self.motor = Some((on, now));
        let active = self.sampled().map(OpenController::instance_id);
        if let Some(OpenController::Pad(pad, _)) = self
            .open
            .iter_mut()
            .find(|open| Some(open.instance_id()) == active)
        {
            // A pad without motors refuses; it simply stays still.
            let _ = pad.set_rumble(0, if on { u16::MAX } else { 0 }, HOLD_MS);
        }
    }

    /// Open device `index` once; SDL announces every device present at
    /// start-up the same way as a later hot-plug.
    fn attach(&mut self, index: u32, events: &mut Vec<GameEvent>) {
        let device = if self.pads.is_game_controller(index) {
            self.pads
                .open(index)
                .map(|pad| OpenController::Pad(pad, pad_family(index)))
                .map_err(|e| e.to_string())
        } else {
            self.joysticks
                .open(index)
                .map(OpenController::Joystick)
                .map_err(|e| e.to_string())
        };
        match device {
            Ok(device) => {
                if self
                    .open
                    .iter()
                    .all(|open| open.instance_id() != device.instance_id())
                {
                    if self.started {
                        events.push(GameEvent::PadConnected {
                            name: device.name(),
                        });
                    }
                    self.open.push(device);
                }
            }
            Err(error) => eprintln!("Controller {index} unavailable: {error}"),
        }
    }

    fn detach(&mut self, instance_id: u32, events: &mut Vec<GameEvent>) {
        let was_active = self.routing.active() == Some(instance_id);
        let mut changes = Vec::new();
        self.routing.removed(instance_id, &mut changes);
        emit(changes, events);
        if let Some(index) = self
            .open
            .iter()
            .position(|open| open.instance_id() == instance_id)
        {
            let name = self.open.remove(index).name();
            events.push(GameEvent::PadRemoved { name, was_active });
        }
    }
}

/// The family of device `index` by SDL's pad type; unknown pads read as Xbox,
/// the layout SDL's names follow.
fn pad_family(index: u32) -> PadFamily {
    use sdl2::sys::SDL_GameControllerType as Type;
    // SAFETY: SDL answers "unknown" for an index it does not have.
    match unsafe { sdl2::sys::SDL_GameControllerTypeForIndex(index as i32) } {
        Type::SDL_CONTROLLER_TYPE_PS3
        | Type::SDL_CONTROLLER_TYPE_PS4
        | Type::SDL_CONTROLLER_TYPE_PS5 => PadFamily::PlayStation,
        _ => PadFamily::Xbox,
    }
}

/// SDL2 lifecycle and event manager.
///
/// Owns the SDL context and event pump. The actual window is owned by
/// the renderer (GL takes ownership, software consumes via into_canvas).
/// Where a replacement game window opens, so a renderer switch does not
/// move the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPlacement {
    /// A windowed game keeps its position and size.
    Windowed {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    },
    /// A full-screen game reopens on the same display.
    FullScreenOn { display: i32 },
}

impl WindowPlacement {
    /// Placement of an existing game window.
    pub fn of(window: &sdl2::video::Window) -> Option<Self> {
        if window.fullscreen_state() != sdl2::video::FullscreenType::Off {
            return window
                .display_index()
                .ok()
                .map(|display| Self::FullScreenOn { display });
        }
        let (x, y) = window.position();
        let (width, height) = window.size();
        Some(Self::Windowed {
            x,
            y,
            width,
            height,
        })
    }

    /// The window size to create: a windowed game's own size, else the
    /// requested one (a full-screen game is sized by its display later).
    pub fn size_or(self, width: u32, height: u32) -> (u32, u32) {
        match self {
            Self::Windowed { width, height, .. } => (width, height),
            Self::FullScreenOn { .. } => (width, height),
        }
    }
}

pub struct GameWindow {
    pub sdl: Sdl,
    pub video: VideoSubsystem,
    event_pump: EventPump,
    mouse_captured: bool,
    /// Device motion while the pointer is not captured, once asked for.
    background_mouse: Option<BackgroundMouse>,
    read_background_mouse: bool,
    /// The mode last applied; `None` forces the next request through.
    pointer_mode: Option<PointerMode>,
    controllers: Option<Controllers>,
    primary_window_id: Cell<Option<u32>>,
    hidden: bool,
    timer: sdl2::TimerSubsystem,
    /// SDL ticks (ms) at the previous and the latest poll, and the SDL
    /// timestamp of each key event the latest poll returned, in order.
    key_times: KeyEventTimes,
}

/// When the latest poll's key events happened: SDL's millisecond clock at
/// the previous poll and at this one, and each `KeyDown`/`KeyUp` event's
/// timestamp in the order the poll returned them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyEventTimes {
    pub previous_poll_ms: u32,
    pub poll_ms: u32,
    pub events_ms: Vec<u32>,
}

impl GameWindow {
    /// Initialize SDL2. Call this before creating a window or renderer.
    pub fn new() -> Result<Self, String> {
        Self::create(false, true)
    }

    /// For unattended test runs: game windows stay hidden, nothing plays on
    /// the speakers and no attached controller is read, so only scripted
    /// input reaches the game.
    pub fn new_hidden() -> Result<Self, String> {
        Self::create(true, false)
    }

    /// `new_hidden`, but reading controllers, for the virtual-joystick test.
    #[doc(hidden)]
    pub fn new_hidden_with_controllers() -> Result<Self, String> {
        Self::create(true, true)
    }

    fn create(hidden: bool, read_controllers: bool) -> Result<Self, String> {
        // Physical pixels throughout (see `declare_dpi_awareness`); window
        // sizes stay unscaled pixels too.
        sdl2::hint::set("SDL_WINDOWS_DPI_AWARENESS", "permonitorv2");
        // Name every pad's face buttons by position. Nintendo pads print A/B
        // and X/Y the other way round, and SDL would otherwise follow the
        // print, moving their bottom button to "B".
        sdl2::hint::set("SDL_GAMECONTROLLER_USE_BUTTON_LABELS", "0");
        // Look for plugged devices on a thread of their own; on Windows the
        // scan otherwise runs in the event pump and can stall a frame.
        sdl2::hint::set("SDL_JOYSTICK_THREAD", "1");
        if hidden {
            sdl2::hint::set("SDL_AUDIODRIVER", "dummy");
        }
        let sdl = sdl2::init()?;
        let video = sdl.video()?;
        // Controllers are optional: the keyboard and mouse still play.
        let controllers = read_controllers
            .then(|| {
                Controllers::new(&sdl)
                    .map_err(|error| eprintln!("Controller support unavailable: {error}"))
                    .ok()
            })
            .flatten();
        let event_pump = sdl.event_pump()?;
        let timer = sdl.timer()?;
        let now = timer.ticks();

        Ok(Self {
            sdl,
            video,
            event_pump,
            mouse_captured: false,
            background_mouse: None,
            read_background_mouse: false,
            pointer_mode: None,
            controllers,
            primary_window_id: Cell::new(None),
            hidden,
            timer,
            key_times: KeyEventTimes {
                previous_poll_ms: now,
                poll_ms: now,
                events_ms: Vec::new(),
            },
        })
    }

    /// What `display` offers, in physical pixels.
    pub fn display_modes(&self, display: i32) -> DisplayModes {
        display_modes(&self.video, display)
    }

    /// Create an SDL2 window suitable for the OpenGL backend. Retail's
    /// surface setup (`FUN_004A8920`) adds the Direct3D device and viewport
    /// to its DirectDraw surfaces when the mode's table byte is 1 (Hardware);
    /// with 0 it makes only the surfaces, as [`Self::create_sw_window`] does.
    pub fn create_gl_window(
        &self,
        title: &str,
        width: u32,
        height: u32,
        placement: Option<WindowPlacement>,
    ) -> Result<sdl2::video::Window, String> {
        let gl_attr = self.video.gl_attr();
        gl_attr.set_context_profile(sdl2::video::GLProfile::Compatibility);
        gl_attr.set_context_version(2, 1);
        gl_attr.set_double_buffer(true);
        // SDL asks for 16 depth bits unless told; AMD's drivers give exactly
        // that, and the far terrain and the sea surface then share depths.
        gl_attr.set_depth_size(24);
        self.build_window(title, width, height, placement, true)
    }

    /// Create an SDL2 window suitable for the software backend.
    pub fn create_sw_window(
        &self,
        title: &str,
        width: u32,
        height: u32,
        placement: Option<WindowPlacement>,
    ) -> Result<sdl2::video::Window, String> {
        self.build_window(title, width, height, placement, false)
    }

    fn build_window(
        &self,
        title: &str,
        width: u32,
        height: u32,
        placement: Option<WindowPlacement>,
        opengl: bool,
    ) -> Result<sdl2::video::Window, String> {
        let (width, height) = placement.map_or((width, height), |placement| {
            placement.size_or(width, height)
        });
        let mut builder = self.video.window(title, width, height);
        match placement {
            Some(WindowPlacement::Windowed { x, y, .. }) => {
                builder.position(x, y);
            }
            Some(WindowPlacement::FullScreenOn { display }) => {
                match self.video.display_bounds(display) {
                    Ok(bounds) => {
                        builder.position(
                            bounds.x() + (bounds.width() as i32 - width as i32) / 2,
                            bounds.y() + (bounds.height() as i32 - height as i32) / 2,
                        );
                    }
                    Err(_) => {
                        builder.position_centered();
                    }
                }
            }
            None => {
                builder.position_centered();
            }
        }
        builder.resizable();
        if opengl {
            builder.opengl();
        }
        if self.hidden {
            builder.hidden();
        }
        let mut window = builder.build().map_err(|e| e.to_string())?;
        apply_app_window_icon(&mut window);
        self.primary_window_id.set(Some(window.id()));
        Ok(window)
    }

    /// The latest poll's key event times (see [`KeyEventTimes`]).
    pub fn key_event_times(&self) -> &KeyEventTimes {
        &self.key_times
    }

    /// Poll all pending SDL2 events, returning game-level events. Retail
    /// FUN_0042D780 pumps one waiting window message; its quit message ends
    /// the game, as `Quit` does here.
    pub fn poll_events(&mut self) -> Vec<GameEvent> {
        // Collect raw SDL events first to avoid borrow conflicts
        let sdl_events: Vec<Event> = self.event_pump.poll_iter().collect();
        self.key_times.previous_poll_ms = self.key_times.poll_ms;
        self.key_times.poll_ms = self.timer.ticks();
        self.key_times.events_ms.clear();

        let mut events = Vec::new();
        for event in sdl_events {
            match event {
                Event::Quit { .. } => events.push(GameEvent::Quit),
                Event::Window {
                    window_id,
                    win_event: sdl2::event::WindowEvent::Resized(w, h),
                    ..
                } if self.primary_window_id.get() == Some(window_id) => {
                    events.push(GameEvent::Resize(w as u32, h as u32));
                }
                Event::Window {
                    window_id,
                    win_event: sdl2::event::WindowEvent::Close,
                    ..
                } => events.push(GameEvent::WindowClosed(window_id)),
                Event::Window {
                    window_id,
                    win_event: sdl2::event::WindowEvent::FocusLost,
                    ..
                } if self.primary_window_id.get() == Some(window_id) => {
                    // Free the pointer at once; the next policy keeps it free
                    // until focus returns.
                    self.release_mouse_capture();
                    // SDL stops sending pad events in the background, so a
                    // button released there would otherwise stay held.
                    if let Some(controllers) = self.controllers.as_mut() {
                        controllers.release_all(&mut events);
                    }
                    events.push(GameEvent::FocusLost);
                }
                Event::Window {
                    window_id,
                    win_event: sdl2::event::WindowEvent::FocusGained,
                    ..
                } if self.primary_window_id.get() == Some(window_id) => {
                    events.push(GameEvent::FocusGained);
                }
                Event::KeyDown {
                    timestamp,
                    window_id,
                    keycode: Some(kc),
                    scancode,
                    repeat: false,
                    ..
                } if self.primary_window_id.get() == Some(window_id) || kc == Keycode::F12 => {
                    self.key_times.events_ms.push(timestamp);
                    events.push(GameEvent::KeyDown(physical_keycode(scancode, kc)));
                }
                Event::TextInput {
                    window_id, text, ..
                } if self.primary_window_id.get() == Some(window_id) => {
                    events.extend(text.chars().map(GameEvent::Text));
                }
                Event::KeyUp {
                    timestamp,
                    window_id,
                    keycode: Some(kc),
                    scancode,
                    repeat: false,
                    ..
                } if self.primary_window_id.get() == Some(window_id) => {
                    self.key_times.events_ms.push(timestamp);
                    events.push(GameEvent::KeyUp(physical_keycode(scancode, kc)));
                }
                Event::MouseMotion {
                    window_id,
                    xrel,
                    yrel,
                    ..
                } if self.primary_window_id.get() == Some(window_id) => {
                    if self.mouse_captured {
                        events.push(GameEvent::MouseMotion { xrel, yrel });
                    }
                }
                Event::MouseButtonDown {
                    window_id,
                    mouse_btn,
                    ..
                } if self.primary_window_id.get() == Some(window_id) => {
                    events.push(GameEvent::MouseButtonDown(mouse_btn));
                }
                Event::MouseButtonDown {
                    window_id, x, y, ..
                } => events.push(GameEvent::AuxiliaryWindowClick { window_id, x, y }),
                Event::MouseButtonUp {
                    window_id,
                    mouse_btn,
                    ..
                } if self.primary_window_id.get() == Some(window_id) => {
                    events.push(GameEvent::MouseButtonUp(mouse_btn));
                }
                Event::MouseWheel {
                    window_id,
                    y,
                    direction,
                    ..
                } if self.primary_window_id.get() == Some(window_id) && y != 0 => {
                    let y = if direction == MouseWheelDirection::Flipped {
                        y.saturating_neg()
                    } else {
                        y
                    };
                    events.push(GameEvent::MouseWheel { y });
                }
                Event::JoyDeviceAdded { which, .. } => {
                    if let Some(controllers) = self.controllers.as_mut() {
                        controllers.attach(which, &mut events);
                    }
                }
                Event::JoyDeviceRemoved { which, .. } => {
                    if let Some(controllers) = self.controllers.as_mut() {
                        controllers.detach(which, &mut events);
                    }
                }
                Event::ControllerButtonDown { which, button, .. } => {
                    if let Some(controllers) = self.controllers.as_mut() {
                        controllers.pad_button_changed(which, button, true, &mut events);
                    }
                }
                Event::ControllerButtonUp { which, button, .. } => {
                    if let Some(controllers) = self.controllers.as_mut() {
                        controllers.pad_button_changed(which, button, false, &mut events);
                    }
                }
                Event::ControllerAxisMotion {
                    which, axis, value, ..
                } => {
                    if let Some(controllers) = self.controllers.as_mut() {
                        controllers.pad_axis_moved(which, axis, value, &mut events);
                    }
                }
                Event::JoyButtonDown { which, .. } => {
                    if let Some(controllers) = self.controllers.as_mut() {
                        controllers.joystick_used(which, &mut events);
                    }
                }
                Event::JoyAxisMotion {
                    which,
                    axis_idx,
                    value,
                    ..
                } => {
                    if let Some(controllers) = self.controllers.as_mut() {
                        controllers.joystick_axis_moved(which, axis_idx, value, &mut events);
                    }
                }
                _ => {}
            }
        }
        if let Some(controllers) = self.controllers.as_mut() {
            controllers.started = true;
        }
        if let Some(background) = self.background_mouse.as_ref() {
            let (xrel, yrel) = background.take();
            if (xrel, yrel) != (0, 0) {
                events.push(GameEvent::UncapturedMouseMotion { xrel, yrel });
            }
        }
        events
    }

    /// Whether the game window has keyboard focus.
    pub fn has_focus(&self) -> bool {
        let focused = self.sdl.keyboard().focused_window_id();
        focused.is_some() && focused == self.primary_window_id.get()
    }

    /// Apply a pointer mode. Repeating the current mode costs nothing.
    pub fn set_pointer_mode(&mut self, mode: PointerMode) {
        if self.pointer_mode == Some(mode) {
            return;
        }
        let mouse = self.sdl.mouse();
        let captured = mode == PointerMode::Captured;
        if captured {
            // SDL's relative mode takes the process's raw mouse registration.
            if let Some(background) = self.background_mouse.as_mut() {
                background.set_listening(false);
            }
        }
        mouse.set_relative_mouse_mode(captured);
        mouse.show_cursor(mode == PointerMode::Visible);
        self.mouse_captured = captured;
        self.pointer_mode = Some(mode);
        self.sync_background_mouse();
    }

    /// Read the mouse's device motion while the pointer is not captured, as
    /// retail's background DirectInput mouse does, and report it as
    /// [`GameEvent::UncapturedMouseMotion`]. Windows only; elsewhere, and in
    /// hidden runs, it does nothing.
    pub fn set_background_mouse(&mut self, read: bool) {
        self.read_background_mouse = read;
        if read && self.background_mouse.is_none() && !self.hidden {
            self.background_mouse = BackgroundMouse::new();
        }
        self.sync_background_mouse();
    }

    fn sync_background_mouse(&mut self) {
        let listening = self.read_background_mouse && !self.mouse_captured;
        if let Some(background) = self.background_mouse.as_mut() {
            background.set_listening(listening);
        }
    }

    /// Free and show the pointer now, for example before another window
    /// takes over. The next [`Self::set_pointer_mode`] applies in full.
    pub fn release_mouse_capture(&mut self) {
        let mouse = self.sdl.mouse();
        mouse.set_relative_mouse_mode(false);
        mouse.show_cursor(true);
        self.mouse_captured = false;
        self.pointer_mode = None;
        self.sync_background_mouse();
    }

    /// State of the active controller after the latest poll: the one used
    /// last, or the first attached one until any is used.
    pub fn controller_sample(&self) -> Option<ControllerSample> {
        self.controllers
            .as_ref()?
            .sampled()
            .map(OpenController::sample)
    }

    /// Run or stop the active pad's small motor. Plain joysticks have none,
    /// and a hidden run opens no controller.
    pub fn set_pad_small_motor(&mut self, on: bool) {
        if let Some(controllers) = self.controllers.as_mut() {
            controllers.set_small_motor(on);
        }
    }
}

/// Authored OpenV2K V mark, exported alongside the executable's ICO resource.
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/openv2k.png");

/// Install the authored OpenV2K V icon on an SDL window.
///
/// The EXE resource (Windows Explorer / taskbar) is embedded separately via
/// `windres`. This covers the live window itself on every backend.
pub fn apply_app_window_icon(window: &mut sdl2::video::Window) {
    let Some((width, height, mut rgba)) = app_icon_rgba() else {
        return;
    };
    let Ok(surface) = sdl2::surface::Surface::from_data(
        &mut rgba,
        width,
        height,
        width.saturating_mul(4),
        sdl2::pixels::PixelFormatEnum::RGBA32,
    ) else {
        return;
    };
    window.set_icon(surface);
}

fn app_icon_rgba() -> Option<(u32, u32, Vec<u8>)> {
    // This embedded asset is authored RGBA8. Preserve soft glow alpha; no
    // palette/mask conversion from the old retail ICO is needed.
    let decoder = png::Decoder::new(std::io::Cursor::new(APP_ICON_PNG));
    let mut reader = decoder.read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut rgba).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    rgba.truncate(info.buffer_size());
    Some((info.width, info.height, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_follow_their_physical_position_not_the_layout() {
        // AZERTY: the key left of S reports A's letter 'q' to SDL.
        assert_eq!(physical_keycode(Some(Scancode::A), Keycode::Q), Keycode::A);
        assert_eq!(physical_keycode(Some(Scancode::Q), Keycode::A), Keycode::Q);
        // Punctuation and digits move the same way.
        assert_eq!(
            physical_keycode(Some(Scancode::Comma), Keycode::Semicolon),
            Keycode::Comma
        );
        assert_eq!(
            physical_keycode(Some(Scancode::Num1), Keycode::Ampersand),
            Keycode::Num1
        );
        // Layout-free keys and an unknown position keep SDL's keycode.
        assert_eq!(
            physical_keycode(Some(Scancode::LCtrl), Keycode::LCtrl),
            Keycode::LCtrl
        );
        assert_eq!(physical_keycode(None, Keycode::Q), Keycode::Q);
    }

    #[test]
    fn pointer_is_captured_only_in_focused_gameplay() {
        use PointerMode::*;
        for fullscreen in [false, true] {
            assert_eq!(
                PointerMode::for_frame(true, true, false, fullscreen),
                Captured
            );
            // Losing focus or opening a diagnostics window frees it.
            assert_eq!(
                PointerMode::for_frame(true, false, false, fullscreen),
                Visible
            );
            assert_eq!(
                PointerMode::for_frame(true, true, true, fullscreen),
                Visible
            );
        }
        // Menus: V2000 hides the pointer only over a full-screen game.
        assert_eq!(PointerMode::for_frame(false, true, false, true), Hidden);
        assert_eq!(PointerMode::for_frame(false, true, false, false), Visible);
        assert_eq!(PointerMode::for_frame(false, false, false, true), Visible);
    }

    #[test]
    fn app_icon_keeps_authored_size_and_transparent_glow() {
        let (width, height, rgba) = app_icon_rgba().expect("decode OpenV2K icon");
        assert_eq!((width, height), (256, 256));
        assert_eq!(rgba.len(), 256 * 256 * 4);
        assert_eq!(rgba[3], 0);
        assert!(rgba
            .chunks_exact(4)
            .any(|pixel| pixel[3] > 0 && pixel[3] < 255));
        assert!(rgba
            .chunks_exact(4)
            .any(|pixel| pixel[0] > 200 && pixel[1] > 100 && pixel[3] > 200));
    }
}
