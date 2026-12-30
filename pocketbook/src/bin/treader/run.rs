//! The thin part around InkView: it hands events on and does what comes back.
//! No test reaches it.

use std::cell::{Cell, RefCell};
use std::ffi::{OsStr, c_int};
use std::panic;
use std::path::Path;

use engine::error_log::write_error;
use engine::light::Light;
use engine::settings::Screen;
use pocketbook::firmware;
use pocketbook::host::{Action, Event, Refresh};
use pocketbook::inkview::{Canvas, InkView, event};

use crate::events::Events;
use crate::open;
use crate::shown::Shown;

thread_local! {
    /// InkView's handler has no way to take these. The framebuffer is asked for
    /// once, see [`InkView::canvas`].
    static VIEW: Cell<Option<(InkView, Canvas)>> = const { Cell::new(None) };
    static EVENTS: Cell<Events> = Cell::default();
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

/// Takes the screen, opens the book and runs InkView's loop, which most likely
/// never returns.
pub fn run(view: InkView, folder: &Path, book: Option<&OsStr>) {
    let log_folder = folder.to_owned();
    let print = panic::take_hook();
    panic::set_hook(Box::new(move |panic| {
        write_error(&log_folder, panic);
        print(panic);
        // Here, because going on does not work: a panic in InkView's loop
        // makes a second one, and one before the loop ends with status 0,
        // which InkView forces on every exit.
        std::process::abort();
    }));
    view.open_screen();
    let canvas = view.canvas().expect("no framebuffer");
    let dpi = view.dpi();
    let screen = Screen {
        width: canvas.width as u16,
        height: canvas.height as u16,
        dpi: if dpi > 0 { dpi as u16 } else { 300 },
    };
    VIEW.set(Some((view, canvas)));
    let read_light = move |light| match light {
        Light::Brightness => view.brightness(),
        Light::Warmth => view.warmth(),
    };
    let version = view.software_version();
    let firmware = firmware::check(version.as_deref(), firmware::BUILT_FOR);
    let shown = open::open(firmware, book, folder, screen, view.profile(), read_light);
    SHOWN.set(Some(shown));
    view.main_loop(handler);
}

extern "C" fn handler(kind: c_int, first: c_int, second: c_int) -> c_int {
    let Some((view, canvas)) = VIEW.get() else {
        return 0;
    };
    if kind == event::INIT {
        view.activate();
    }
    let mut events = EVENTS.get();
    let event = events.event(kind, first, second, view.task(), view.keylock());
    EVENTS.set(events);
    if let Some(event) = event {
        handle(view, canvas, event);
    }
    0
}

extern "C" fn prepare() {
    if let Some((view, canvas)) = VIEW.get() {
        handle(view, canvas, Event::Prepare);
    }
}

extern "C" fn notice() {
    if let Some((view, canvas)) = VIEW.get() {
        handle(view, canvas, Event::Notice);
    }
}

extern "C" fn hold() {
    if let Some((view, canvas)) = VIEW.get() {
        handle(view, canvas, Event::Hold);
    }
}

fn handle(view: InkView, canvas: Canvas, event: Event) {
    let actions = SHOWN.with_borrow_mut(|shown| shown.as_mut().map(|shown| shown.handle(event)));
    for action in actions.into_iter().flatten() {
        carry_out(view, canvas, action);
    }
}

fn carry_out(view: InkView, canvas: Canvas, action: Action) {
    match action {
        Action::Draw(refresh) => {
            SHOWN.with_borrow_mut(|shown| {
                if let Some(shown) = shown {
                    canvas.draw(shown.page(), canvas.width as usize);
                }
            });
            match refresh {
                Refresh::Page => view.partial_update(&canvas),
                Refresh::Flash => view.full_update(),
            }
        }
        // A weak timer: InkView does not count it when it chooses how long to
        // suspend, so the count of pages does not wake the device. Its loop
        // waits about 20 ms in each pass, so a part of the count comes that much
        // later, also after a wish for 1 ms.
        Action::StartTimer(after) => view.weak_timer(c"treader-prepare", prepare, after),
        Action::StopTimer => view.clear_timer(prepare),
        Action::SetLight {
            light: Light::Brightness,
            percent,
            is_kept,
        } => view.set_brightness(percent, is_kept),
        // The device stores each value.
        Action::SetLight {
            light: Light::Warmth,
            percent,
            ..
        } => view.set_warmth(percent),
        // InkView tells timers apart by their function.
        Action::StartNotice(after) => view.weak_timer(c"treader-notice", notice, after),
        Action::StopNotice => view.clear_timer(notice),
        Action::StartHold(after) => view.weak_timer(c"treader-hold", hold, after),
        Action::StopHold => view.clear_timer(hold),
        // The sleep mode is a word of our own process, which is on at the start,
        // so there is nothing to ask before, or to give back after a failure.
        Action::HoldAwake => view.hold_awake(),
        Action::LetSleep => view.allow_sleep(),
        Action::TellLibrary => view.tell_library(),
        Action::Close => view.close(),
    }
}
