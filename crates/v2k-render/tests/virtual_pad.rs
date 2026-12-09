//! A virtual controller through the real SDL path: plugging in, taking up,
//! pressing and unplugging reach the game as events. Its own binary, since
//! SDL may be initialised from one thread per process.

use sdl2::sys;
use v2k_render::{GameEvent, GameWindow, PadButton};

/// Poll until `done` accepts the events gathered so far.
fn poll_until(window: &mut GameWindow, done: impl Fn(&[GameEvent]) -> bool) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..200 {
        events.extend(window.poll_events());
        if done(&events) {
            return events;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the expected controller events did not arrive");
}

#[test]
fn a_virtual_pad_connects_presses_and_unplugs() {
    // A test run has no focused window.
    sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
    let mut window = GameWindow::new_hidden_with_controllers().expect("SDL");
    window.poll_events();

    // A developer's own pads are listed too: go by the virtual one's name.
    let ours = |name: &str| name.contains("Virtual");
    let index = unsafe {
        sys::SDL_JoystickAttachVirtual(
            sys::SDL_JoystickType::SDL_JOYSTICK_TYPE_GAMECONTROLLER,
            6,
            15,
            0,
        )
    };
    assert!(index >= 0, "{}", sdl2::get_error());
    let id = unsafe { sys::SDL_JoystickGetDeviceInstanceID(index) };
    poll_until(&mut window, |events| {
        events
            .iter()
            .any(|event| matches!(event, GameEvent::PadConnected { name } if ours(name)))
    });

    // SDL button 0 is A, the bottom face button.
    let joystick = unsafe { sys::SDL_JoystickFromInstanceID(id) };
    assert!(!joystick.is_null(), "the game did not open the device");
    assert_eq!(
        unsafe { sys::SDL_JoystickSetVirtualButton(joystick, 0, 1) },
        0
    );
    let events = poll_until(&mut window, |events| {
        events.iter().any(|event| {
            matches!(
                event,
                GameEvent::PadButton {
                    button: PadButton::South,
                    pressed: true
                }
            )
        })
    });
    assert!(events
        .iter()
        .any(|event| matches!(event, GameEvent::PadInUse { .. })));

    assert_eq!(unsafe { sys::SDL_JoystickDetachVirtual(index) }, 0);
    let events = poll_until(&mut window, |events| {
        events
            .iter()
            .any(|event| matches!(event, GameEvent::PadRemoved { name, .. } if ours(name)))
    });
    // The held button is released, then the pad in use is gone.
    let release = events.iter().position(|event| {
        matches!(
            event,
            GameEvent::PadButton {
                button: PadButton::South,
                pressed: false
            }
        )
    });
    let removed = events.iter().position(
        |event| matches!(event, GameEvent::PadRemoved { was_active: true, name } if ours(name)),
    );
    assert!(release.is_some() && release < removed);
}
