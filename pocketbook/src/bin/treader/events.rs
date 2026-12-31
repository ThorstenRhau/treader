//! InkView's events as those of `host`, without any call of InkView.

use engine::reader::Turn;
use pocketbook::host::Event;
use pocketbook::inkview::event;

/// What is remembered from one event to the next.
#[derive(Debug, Default, Clone, Copy)]
pub struct Events {
    /// Of show and foreground, the one that says again what the other has
    /// drawn for, if it comes.
    twin: Option<i32>,
}

impl Events {
    /// What an event of InkView means to the reader, or None if it means
    /// nothing. `task` is our own task and `keylock` what `get_keylock` says
    /// now.
    ///
    /// Both `EVT_SHOW` and `EVT_FOREGROUND` draw the screen, since a return may
    /// send only one of them. If both come, at the start or after a hide, only
    /// the first one does, or the screen would flash twice. A touch, a page
    /// button or a save ends the wait for the second one. `EVT_REPAINT` does
    /// nothing.
    ///
    /// Both `EVT_HIDE` and `EVT_BACKGROUND` count, since no device has shown
    /// which of them a lock or Home sends. If both arrive at a lock, the second
    /// one saves again, which writes nothing that has not changed.
    ///
    /// A page button counts when it goes down, as `EVT_KEYPRESS`. The headers do
    /// not say whether a press also arrives as `EVT_KEYPRESS_EXT`. If it does,
    /// it still turns one page. A held button repeats as another event, which
    /// does nothing.
    pub fn event(
        &mut self,
        kind: i32,
        first: i32,
        second: i32,
        task: i32,
        keylock: i32,
    ) -> Option<Event> {
        match kind {
            event::SHOW | event::FOREGROUND => {
                if self.twin.take() == Some(kind) {
                    return None;
                }
                self.twin = Some(match kind {
                    event::SHOW => event::FOREGROUND,
                    _ => event::SHOW,
                });
                Some(Event::Show)
            }
            event::HIDE | event::BACKGROUND => {
                self.twin = None;
                // Going Home ends the program, and a lock does not.
                Some(match keylock > 0 {
                    true => Event::Lock,
                    false => Event::Leave,
                })
            }
            _ => {
                let event = other(kind, first, second, task);
                // Between the two, nothing else happens to the reader.
                if event.is_some() {
                    self.twin = None;
                }
                event
            }
        }
    }
}

/// The events that mean the same whatever came before.
fn other(kind: i32, first: i32, second: i32, task: i32) -> Option<Event> {
    Some(match kind {
        event::EXIT | event::USBSTORE_IN => Event::Leave,
        event::SUBTASKCLOSE if first == task => Event::Leave,
        event::SAVESTATE => Event::Save,
        event::POINTERDOWN => Event::Down((first, second)),
        // By the headers a drag is a move that has left a small zone around
        // the place where the finger came down, so both may come for one
        // movement. The second one then changes nothing.
        event::POINTERMOVE | event::POINTERDRAG => Event::Move((first, second)),
        event::POINTERUP => Event::Up((first, second)),
        event::POINTERCANCEL => Event::Cancel,
        event::KEYPRESS => Event::Key(match first {
            event::KEY_NEXT | event::KEY_NEXT2 => Turn::Next,
            event::KEY_PREV | event::KEY_PREV2 => Turn::Previous,
            _ => return None,
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TASK: i32 = 7;

    /// One event at the start of the program.
    fn event(kind: i32, first: i32, second: i32, task: i32, keylock: i32) -> Option<Event> {
        Events::default().event(kind, first, second, task, keylock)
    }

    fn of(kind: i32, first: i32, second: i32) -> Option<Event> {
        event(kind, first, second, TASK, 0)
    }

    /// Whether each of these events, in this order, draws the screen.
    fn draws(kinds: &[i32]) -> Vec<bool> {
        let mut events = Events::default();
        let draws = |&kind| events.event(kind, 0, 0, TASK, 1) == Some(Event::Show);
        kinds.iter().map(draws).collect()
    }

    const SHOW: i32 = 23;
    const HIDE: i32 = 24;
    const FOREGROUND: i32 = 151;
    const BACKGROUND: i32 = 152;

    #[test]
    fn show_and_foreground_at_the_start_draw_once() {
        assert_eq!(draws(&[SHOW, FOREGROUND]), [true, false]);
        assert_eq!(draws(&[FOREGROUND, SHOW]), [true, false]);
        // Init and repaint.
        assert_eq!(draws(&[21, 43]), [false, false]);
    }

    #[test]
    fn after_hiding_either_of_them_alone_draws() {
        for hidden in [HIDE, BACKGROUND] {
            for back in [SHOW, FOREGROUND] {
                assert_eq!(
                    draws(&[SHOW, hidden, back]),
                    [true, false, true],
                    "{hidden} {back}"
                );
            }
        }
    }

    #[test]
    fn after_hiding_both_of_them_draw_once() {
        assert_eq!(
            draws(&[SHOW, HIDE, BACKGROUND, FOREGROUND, SHOW]),
            [true, false, false, true, false]
        );
        assert_eq!(
            draws(&[SHOW, FOREGROUND, BACKGROUND, HIDE, SHOW, FOREGROUND]),
            [true, false, false, false, true, false]
        );
    }

    #[test]
    fn a_foreground_after_reading_draws() {
        // No second one came at the start, and nothing hid the program.
        for used in [30, 29, 45, 155] {
            assert_eq!(draws(&[SHOW, used, FOREGROUND]), [true, false, true]);
        }
        let mut events = Events::default();
        events.event(SHOW, 0, 0, TASK, 0);
        events.event(25, 0x19, 0, TASK, 0);
        assert_eq!(events.event(FOREGROUND, 0, 0, TASK, 0), Some(Event::Show));
        // An event that means nothing does not come between the two.
        assert_eq!(draws(&[SHOW, 43, FOREGROUND]), [true, false, false]);
    }

    #[test]
    fn the_same_one_again_draws_again() {
        // As after a window of the system over the page, which hides nothing.
        assert_eq!(draws(&[SHOW, FOREGROUND, SHOW]), [true, false, true]);
        assert_eq!(draws(&[SHOW, SHOW]), [true, true]);
    }

    #[test]
    fn hide_and_background_are_a_lock_if_the_device_is_locked_and_else_the_end() {
        for kind in [24, 152] {
            for (keylock, expected) in [
                (0, Event::Leave),
                (1, Event::Lock),
                (2, Event::Lock),
                (-1, Event::Leave),
            ] {
                assert_eq!(
                    event(kind, 0, 0, TASK, keylock),
                    Some(expected),
                    "{kind} {keylock}"
                );
            }
        }
    }

    #[test]
    fn exit_usb_and_a_close_of_our_task_end_the_program() {
        assert_eq!(of(22, 0, 0), Some(Event::Leave));
        assert_eq!(of(163, 0, 0), Some(Event::Leave));
        assert_eq!(of(153, TASK, 0), Some(Event::Leave));
        assert_eq!(of(153, TASK + 1, 0), None);
        assert_eq!(of(155, 0, 0), Some(Event::Save));
    }

    #[test]
    fn a_touch_has_its_point() {
        assert_eq!(of(30, 100, 200), Some(Event::Down((100, 200))));
        assert_eq!(of(29, 300, 400), Some(Event::Up((300, 400))));
        assert_eq!(of(45, 0, 0), Some(Event::Cancel));
        for kind in [31, 44] {
            assert_eq!(of(kind, 100, 200), Some(Event::Move((100, 200))), "{kind}");
        }
    }

    #[test]
    fn a_page_button_turns_when_it_goes_down() {
        for (code, turn) in [
            (0x19, Turn::Next),
            (0x1d, Turn::Next),
            (0x18, Turn::Previous),
            (0x1c, Turn::Previous),
        ] {
            assert_eq!(of(25, code, 0), Some(Event::Key(turn)), "{code:#x}");
            // Release, repeat and the three extended events.
            for kind in [26, 28, 40, 41, 42] {
                assert_eq!(of(kind, code, 0), None, "{kind}");
            }
        }
        // OK, Home and the power button.
        for code in [0x0a, 0x1a, 0x01] {
            assert_eq!(of(25, code, 0), None, "{code:#x}");
        }
    }
}
