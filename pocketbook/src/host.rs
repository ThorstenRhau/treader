//! The rules of reading on a PocketBook: events come in, actions go out. It
//! calls no InkView and reads no clock, so it runs in tests on the Mac.

use std::time::Duration;

use engine::Error;
use engine::light::Light;
use engine::reader::{Status, Turn};
use engine::session::{Answer, Session};

/// So that the panel gets the page before the work in advance starts.
const FIRST_PAUSE: Duration = Duration::from_millis(50);
/// Between two parts of that work, so that a touch comes first. Not zero,
/// because what InkView does with a timer of 0 ms is not known.
const NEXT_PAUSE: Duration = Duration::from_millis(1);
/// After this time, a part of the count ends.
const PREPARE_TIME: Duration = Duration::from_millis(20);
/// A slide shows the value of its light when that has not changed for this
/// long, because drawing it takes the panel longer than changing the light.
const NOTICE_DELAY: Duration = Duration::from_millis(150);
/// How long the value stays after the finger has left.
const NOTICE_TIME: Duration = Duration::from_millis(1500);
/// A finger that rests this long looks up the word under it, as on the Kobo.
const HOLD_TIME: Duration = Duration::from_millis(350);
/// How far it may move from where it came down in that time, in pixels.
const HOLD_REACH: i32 = 30;

/// What happened on the device. A point is in pixels from the top left corner
/// of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The program is on the screen, at its start and again after a lock.
    Show,
    /// A finger came down.
    Down((i32, i32)),
    /// It moved and is still down.
    Move((i32, i32)),
    /// It left.
    Up((i32, i32)),
    /// The device took the touch back.
    Cancel,
    /// A page button was pressed.
    Key(Turn),
    /// The timer of [`Action::StartTimer`] fired.
    Prepare,
    /// The timer of [`Action::StartNotice`] fired.
    Notice,
    /// The timer of [`Action::StartHold`] fired.
    Hold,
    /// The program left the screen.
    Hidden { is_locked: bool },
    /// The device asks to save.
    Save,
    /// The program has to end, as at USB.
    Leave,
}

/// What to do on the device, in the order given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Show [`Host::page`].
    Draw(Refresh),
    /// Send [`Event::Prepare`] once after this time. It replaces a timer that
    /// has not fired.
    StartTimer(Duration),
    StopTimer,
    /// Change a light at once.
    SetLight {
        light: Light,
        /// As the user sees it. For warmth, 100 is the warmest.
        percent: i32,
        /// Whether the device stores it, at the end of a slide.
        is_kept: bool,
    },
    /// Send [`Event::Notice`] once after this time. It replaces a timer that
    /// has not fired.
    StartNotice(Duration),
    StopNotice,
    /// Send [`Event::Hold`] once after this time. It replaces a timer that has
    /// not fired.
    StartHold(Duration),
    StopHold,
    /// Keep the device from sleeping.
    HoldAwake,
    LetSleep,
    /// Tell the device's library that the progress in its database is new.
    TellLibrary,
    /// End the program.
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refresh {
    /// A change of the page.
    Page,
    /// The whole screen flashes, which clears the traces of old pages.
    Flash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Pages beside the shown one may still have to be drawn.
    Preparing,
    /// The pages of the book are being counted.
    Counting,
    /// Nothing to do, or the program is hidden.
    Idle,
    /// The program is ending.
    Closed,
}

/// The finger that is down.
#[derive(Debug, Clone, Copy)]
enum Finger {
    /// Where it came down.
    Down((i32, i32)),
    /// It changes a light until it leaves.
    Slides(Slide),
}

#[derive(Debug, Clone, Copy)]
struct Slide {
    light: Light,
    /// How far down on the screen the finger was at the start.
    began: i32,
    /// The light then, in percent.
    start: i32,
    /// The light now, in percent.
    percent: i32,
}

pub struct Host {
    session: Session,
    /// Of the screen, in pixels.
    height: i32,
    /// The time since any fixed moment.
    clock: Box<dyn FnMut() -> Duration>,
    log: Box<dyn FnMut(&str)>,
    read_light: Box<dyn FnMut(Light) -> Option<i32>>,
    define: Box<dyn FnMut(&str) -> String>,
    report: Box<dyn FnMut(Status) -> Result<(), String>>,
    /// Whether a page was drawn since the last report.
    is_unreported: bool,
    state: State,
    finger: Option<Finger>,
    /// The light, in percent, whose notice is on the page.
    notice: Option<(Light, i32)>,
    /// Whether the timer of the notice runs.
    is_noticing: bool,
    /// Whether the timer of the hold runs. The finger is down then, and has
    /// stayed where it came down.
    is_holding: bool,
    is_held_awake: bool,
}

impl Host {
    /// `height` is that of the screen. `log` gets the reason of each failure.
    /// `read_light` says what a light is now, as in [`Action::SetLight`], or
    /// None if the device cannot change it. `define` gives what the user's
    /// dictionary has for a word, as [`Session::define`] takes it. `report`
    /// writes the progress for the device's library, or says why it cannot.
    pub fn new(
        session: Session,
        height: u16,
        clock: impl FnMut() -> Duration + 'static,
        log: impl FnMut(&str) + 'static,
        read_light: impl FnMut(Light) -> Option<i32> + 'static,
        define: impl FnMut(&str) -> String + 'static,
        report: impl FnMut(Status) -> Result<(), String> + 'static,
    ) -> Self {
        Host {
            session,
            height: height.into(),
            clock: Box::new(clock),
            log: Box::new(log),
            read_light: Box::new(read_light),
            define: Box::new(define),
            report: Box::new(report),
            is_unreported: false,
            state: State::Idle,
            finger: None,
            notice: None,
            is_noticing: false,
            is_holding: false,
            is_held_awake: false,
        }
    }

    /// The pixels of the screen, as [`Session::page`] gives them, with the
    /// notice of a light while there is one.
    pub fn page(&mut self) -> &[u8] {
        match self.notice {
            Some((light, percent)) => self.session.page_with_light(light, light.level_at(percent)),
            None => self.session.page(),
        }
    }

    pub fn handle(&mut self, event: Event) -> Vec<Action> {
        let mut actions = Vec::new();
        // Closing sends more events, such as a hide and an exit.
        if self.state == State::Closed {
            return actions;
        }
        match event {
            Event::Show => self.draw(Refresh::Flash, &mut actions),
            Event::Down(at) => {
                self.finger = Some(Finger::Down(at));
                actions.push(Action::StartHold(HOLD_TIME));
                self.is_holding = true;
            }
            Event::Move(to) => self.moved(to, &mut actions),
            Event::Up(to) => {
                self.stop_hold(&mut actions);
                match self.finger.take() {
                    Some(Finger::Down(from)) => {
                        let answer = self.session.touch(from, to);
                        self.obey(answer, &mut actions);
                    }
                    Some(Finger::Slides(mut slide)) => {
                        self.slide_to(&mut slide, to.1, &mut actions);
                        self.end(slide, &mut actions);
                    }
                    None => {}
                }
            }
            Event::Cancel => {
                self.stop_hold(&mut actions);
                if let Some(Finger::Slides(slide)) = self.finger.take() {
                    self.end(slide, &mut actions);
                }
            }
            Event::Key(turn) => {
                // Or a thumb that rests on the text looks up or taps on the new
                // page. The slide of a light goes on.
                self.stop_hold(&mut actions);
                if let Some(Finger::Down(_)) = self.finger {
                    self.finger = None;
                }
                let answer = self.session.press(turn);
                self.obey(answer, &mut actions);
            }
            Event::Prepare => self.prepare(&mut actions),
            Event::Notice => self.change_notice(&mut actions),
            Event::Hold => self.look_up(&mut actions),
            // Going Home ends the program, and a lock does not.
            Event::Hidden { is_locked: false } => self.close(&mut actions),
            Event::Hidden { is_locked: true } => self.rest(&mut actions),
            Event::Save => self.save(&mut actions),
            Event::Leave => self.close(&mut actions),
        }
        // The timer of the hold has started or ended.
        self.hold(&mut actions);
        // A font that cannot be read.
        if let Some(problem) = self.session.take_problem() {
            (self.log)(&problem);
        }
        // Also after other events, because a sleep may have lost the timer. Not
        // after a move: its finger has started the timer when it came down, and
        // many moves would put the work off again and again.
        let is_move = matches!(event, Event::Move(_));
        if matches!(self.state, State::Preparing | State::Counting) && !is_move {
            let pause = match event {
                Event::Prepare => NEXT_PAUSE,
                _ => FIRST_PAUSE,
            };
            actions.push(Action::StartTimer(pause));
        }
        actions
    }

    /// Does what the session answered to a touch or a button.
    fn obey(&mut self, answer: Result<Answer, Error>, actions: &mut Vec<Action>) {
        match answer {
            Ok(Answer::Nothing) => {}
            Ok(Answer::Page) => self.draw(Refresh::Page, actions),
            Ok(Answer::Flash) => self.draw(Refresh::Flash, actions),
            Ok(Answer::Close) => self.close(actions),
            Err(error) => {
                self.close(actions);
                // Last, so that it is the newest reason in the user's log.
                (self.log)(&error.to_string());
            }
        }
    }

    /// Draws the page without a notice.
    fn draw(&mut self, refresh: Refresh, actions: &mut Vec<Action>) {
        // A slide that goes on may still show its value.
        if !matches!(self.finger, Some(Finger::Slides(_))) {
            self.stop_notice(actions);
        }
        self.show(None, refresh, actions);
    }

    /// Draws the page with this notice or none.
    fn show(&mut self, notice: Option<(Light, i32)>, refresh: Refresh, actions: &mut Vec<Action>) {
        self.notice = notice;
        self.is_unreported = true;
        actions.push(Action::Draw(refresh));
        self.enter(State::Preparing, actions);
    }

    /// The finger that is down starts to change a light, or goes on with it.
    fn moved(&mut self, to: (i32, i32), actions: &mut Vec<Action>) {
        match self.finger {
            Some(Finger::Down(from)) => {
                // Not a long press any more. A slide starts much further away.
                let (right, down) = (to.0 - from.0, to.1 - from.1);
                if right * right + down * down > HOLD_REACH * HOLD_REACH {
                    self.stop_hold(actions);
                }
                let Some(light) = self.session.light(from, to) else {
                    return;
                };
                if let Some(start) = (self.read_light)(light) {
                    self.finger = Some(Finger::Slides(Slide {
                        light,
                        began: to.1,
                        start,
                        percent: start,
                    }));
                }
            }
            Some(Finger::Slides(mut slide)) => {
                if self.slide_to(&mut slide, to.1, actions) {
                    self.start_notice(NOTICE_DELAY, actions);
                }
                self.finger = Some(Finger::Slides(slide));
            }
            None => {}
        }
    }

    /// Changes the light for a finger at this height. Returns false if the
    /// percent stays.
    fn slide_to(&self, slide: &mut Slide, y: i32, actions: &mut Vec<Action>) -> bool {
        let light = slide.light;
        let start = light.level_at(slide.start);
        let percent = light.percent(light.level(start, slide.began - y, self.height));
        if percent == slide.percent {
            return false;
        }
        slide.percent = percent;
        actions.push(Action::SetLight {
            light,
            percent,
            is_kept: false,
        });
        true
    }

    /// The finger of a slide left: keeps the light and shows its value a while.
    fn end(&mut self, slide: Slide, actions: &mut Vec<Action>) {
        keep(slide, actions);
        let notice = Some((slide.light, slide.percent));
        self.show(notice, Refresh::Page, actions);
        self.start_notice(NOTICE_TIME, actions);
    }

    /// Shows the value of the light that a finger changes, or takes the notice
    /// away after the finger has left.
    fn change_notice(&mut self, actions: &mut Vec<Action>) {
        // A timer that was already on its way when it was stopped.
        if !self.is_noticing {
            return;
        }
        self.is_noticing = false;
        let notice = match self.finger {
            Some(Finger::Slides(slide)) => Some((slide.light, slide.percent)),
            _ => None,
        };
        self.show(notice, Refresh::Page, actions);
    }

    fn start_notice(&mut self, after: Duration, actions: &mut Vec<Action>) {
        actions.push(Action::StartNotice(after));
        self.is_noticing = true;
        self.hold(actions);
    }

    /// What follows calls [`enter`](Self::enter), which lets the device sleep.
    fn stop_notice(&mut self, actions: &mut Vec<Action>) {
        if self.is_noticing {
            self.is_noticing = false;
            actions.push(Action::StopNotice);
        }
    }

    /// The finger has rested on the page for [`HOLD_TIME`]: shows what the
    /// dictionary has for the word under it. The finger is then forgotten, so
    /// that it does nothing when it leaves. Without a word there, as on white
    /// space or while a panel is open, it stays the tap that it was.
    fn look_up(&mut self, actions: &mut Vec<Action>) {
        // A timer that was already on its way when it was stopped.
        if !self.is_holding {
            return;
        }
        self.is_holding = false;
        let Some(Finger::Down(at)) = self.finger else {
            return;
        };
        match self.session.word(at) {
            Ok(Some((word, _))) => {
                self.finger = None;
                let text = (self.define)(&word);
                let answer = self.session.define(&text);
                self.obey(Ok(answer), actions);
            }
            Ok(None) => {}
            // The place could not be written.
            Err(error) => {
                self.finger = None;
                (self.log)(&error.to_string());
            }
        }
    }

    /// What follows calls [`hold`](Self::hold), which lets the device sleep.
    fn stop_hold(&mut self, actions: &mut Vec<Action>) {
        if self.is_holding {
            self.is_holding = false;
            actions.push(Action::StopHold);
        }
    }

    /// Draws one page beside the current one, or counts for a short time.
    fn prepare(&mut self, actions: &mut Vec<Action>) {
        // Not while hidden, as after a timer that was already on its way.
        if self.state == State::Idle || self.session.prepare_page() {
            return;
        }
        self.enter(State::Counting, actions);
        let clock = &mut self.clock;
        let end = clock() + PREPARE_TIME;
        if self.session.work(&mut || clock() >= end) {
            self.enter(State::Idle, actions);
        }
    }

    fn enter(&mut self, state: State, actions: &mut Vec<Action>) {
        self.state = state;
        self.hold(actions);
    }

    /// Holds the device awake while it prepares pages or the timer of the
    /// notice or of the hold runs, and lets go when all have ended.
    fn hold(&mut self, actions: &mut Vec<Action>) {
        let is_held_awake = self.state == State::Preparing || self.is_noticing || self.is_holding;
        if is_held_awake != self.is_held_awake {
            self.is_held_awake = is_held_awake;
            actions.push(if is_held_awake {
                Action::HoldAwake
            } else {
                Action::LetSleep
            });
        }
    }

    /// Saves, and then reports the progress once for the pages drawn so far.
    fn save(&mut self, actions: &mut Vec<Action>) {
        let saved = self.session.save();
        if self.is_unreported {
            self.is_unreported = false;
            match (self.report)(self.session.status()) {
                Ok(()) => actions.push(Action::TellLibrary),
                Err(why) => (self.log)(&why),
            }
        }
        // Last, so that it is the newest reason in the user's log.
        if let Err(error) = saved {
            (self.log)(&error.to_string());
        }
    }

    /// Saves and stops all work, because the program leaves the screen.
    fn rest(&mut self, actions: &mut Vec<Action>) {
        self.stop_hold(actions);
        // Or a thumb that was down at a lock turns the page when it leaves.
        if let Some(Finger::Slides(slide)) = self.finger.take() {
            keep(slide, actions);
        }
        self.notice = None;
        self.stop_notice(actions);
        self.save(actions);
        self.enter(State::Idle, actions);
        actions.push(Action::StopTimer);
    }

    fn close(&mut self, actions: &mut Vec<Action>) {
        self.rest(actions);
        self.state = State::Closed;
        actions.push(Action::Close);
    }
}

/// Has the device store what a slide changed.
fn keep(slide: Slide, actions: &mut Vec<Action>) {
    if slide.percent != slide.start {
        actions.push(Action::SetLight {
            light: slide.light,
            percent: slide.percent,
            is_kept: true,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::fs;
    use std::path::PathBuf;
    use std::rc::Rc;

    use engine::choices::Choices;
    use engine::settings::Settings;
    use engine::text::built_in;

    use super::*;
    use crate::test_epub::TestEpub;

    type Swipe = ((i32, i32), (i32, i32));

    const NEXT: Swipe = ((700, 700), (300, 710));
    const PREVIOUS: Swipe = ((300, 700), (700, 710));
    /// Taps: in the text, and on a button of the menu.
    const TEXT: Swipe = ((500, 700), (500, 700));
    const CLOSE_BOOK: Swipe = ((964, 1340), (964, 1340));

    const TURNED: [Action; 3] = [
        Action::Draw(Refresh::Page),
        Action::HoldAwake,
        Action::StartTimer(FIRST_PAUSE),
    ];
    const ON: [Action; 1] = [Action::StartTimer(NEXT_PAUSE)];
    /// A finger came down on a device that was let sleep.
    const HELD: [Action; 2] = [
        Action::StartHold(Duration::from_millis(350)),
        Action::HoldAwake,
    ];
    /// It left before the long press, and changed nothing.
    const RELEASED: [Action; 2] = [Action::StopHold, Action::LetSleep];
    /// It left before the long press, and turned the page or opened a panel.
    /// The device is awake since it came down.
    const SWIPED: [Action; 3] = [
        Action::StopHold,
        Action::Draw(Refresh::Page),
        Action::StartTimer(FIRST_PAUSE),
    ];
    /// On the first word of the page.
    const WORD: (i32, i32) = (60, 48);
    /// White space in the top half: the margin, where a tap opens the menu.
    const MARGIN: (i32, i32) = (500, 4);

    /// On the left edge: where a finger comes down, and where its slide starts.
    const LEFT: Swipe = ((50, 1000), (50, 800));
    const RIGHT: Swipe = ((1060, 1000), (1060, 800));
    /// How far up a slide goes for 10 percent of a screen that is 1448 px high.
    const TEN: i32 = 145;
    /// While the finger is down, after the shown percent has changed.
    const SOON: Action = Action::StartNotice(Duration::from_millis(150));
    /// After it has left.
    const LATER: Action = Action::StartNotice(Duration::from_millis(1500));

    fn set(light: Light, percent: i32) -> Action {
        Action::SetLight {
            light,
            percent,
            is_kept: false,
        }
    }

    fn kept(light: Light, percent: i32) -> Action {
        Action::SetLight {
            light,
            percent,
            is_kept: true,
        }
    }

    /// A book in the temporary folder with a folder for its place, a made-up
    /// clock, made-up lights and what was logged.
    struct Test {
        epub: TestEpub,
        folder: PathBuf,
        /// In milliseconds.
        now: Rc<Cell<u64>>,
        /// How much later it is each time the clock is read.
        step: Rc<Cell<u64>>,
        log: Rc<RefCell<Vec<String>>>,
        /// What the device says the lights are.
        brightness: Rc<Cell<Option<i32>>>,
        warmth: Rc<Cell<Option<i32>>>,
        /// The words that the dictionary was asked for.
        asked: Rc<RefCell<Vec<String>>>,
        /// How many lines its definitions have.
        lines: Rc<Cell<usize>>,
        /// The progress that the library was given, and what comes of it.
        reported: Rc<RefCell<Vec<Status>>>,
        outcome: Rc<RefCell<Result<(), String>>>,
    }

    fn text(paragraphs: usize) -> String {
        let paragraph = "<p>The river ran slowly past the old mill, and nobody in the village
            could remember a summer that had been so extraordinarily quiet.</p>";
        format!("<html><body>{}</body></html>", paragraph.repeat(paragraphs))
    }

    impl Test {
        /// A book long enough that its pages are counted in many parts.
        fn new() -> Self {
            Test::of(TestEpub::files(&[&text(90), &text(90)]))
        }

        fn of(epub: TestEpub) -> Self {
            let folder = epub.path.with_extension("folder");
            fs::create_dir(&folder).unwrap();
            Test {
                epub,
                folder,
                now: Rc::default(),
                step: Rc::new(Cell::new(5)),
                log: Rc::default(),
                brightness: Rc::new(Cell::new(Some(42))),
                warmth: Rc::new(Cell::new(Some(30))),
                asked: Rc::default(),
                lines: Rc::new(Cell::new(2)),
                reported: Rc::default(),
                outcome: Rc::new(RefCell::new(Ok(()))),
            }
        }

        fn session(&self) -> Session {
            let book = self.epub.path.to_str().unwrap();
            let places = self.folder.join("places");
            Session::open(book, places, Settings::default(), built_in()).unwrap()
        }

        fn host_of(&self, session: Session) -> Host {
            let (now, step, log) = (self.now.clone(), self.step.clone(), self.log.clone());
            let clock = move || {
                now.set(now.get() + step.get());
                Duration::from_millis(now.get())
            };
            let (brightness, warmth) = (self.brightness.clone(), self.warmth.clone());
            let read_light = move |light| match light {
                Light::Brightness => brightness.get(),
                Light::Warmth => warmth.get(),
            };
            let (asked, lines) = (self.asked.clone(), self.lines.clone());
            let define = move |word: &str| {
                asked.borrow_mut().push(word.to_owned());
                definition(word, lines.get())
            };
            let (reported, outcome) = (self.reported.clone(), self.outcome.clone());
            let report = move |status| {
                reported.borrow_mut().push(status);
                outcome.borrow().clone()
            };
            let height = Settings::default().screen.height;
            let log = move |line: &str| log.borrow_mut().push(line.to_owned());
            Host::new(session, height, clock, log, read_light, define, report)
        }

        fn host(&self) -> Host {
            self.host_of(self.session())
        }

        /// A host that has shown the book and done all work.
        fn rested(&self) -> Host {
            let mut host = self.host();
            host.handle(Event::Show);
            finish(&mut host);
            host
        }

        fn places(&self) -> PathBuf {
            self.folder.join("places")
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn swipe(host: &mut Host, (from, to): Swipe) -> Vec<Action> {
        host.handle(Event::Down(from));
        host.handle(Event::Up(to))
    }

    /// What the made-up dictionary has for a word.
    fn definition(word: &str, lines: usize) -> String {
        format!("<p><b>{word}</b> A made-up definition.</p>").repeat(lines)
    }

    /// A finger comes down and rests until the timer of the hold fires.
    fn hold(host: &mut Host, at: (i32, i32)) -> Vec<Action> {
        host.handle(Event::Down(at));
        host.handle(Event::Hold)
    }

    /// Starts a slide.
    fn slide(host: &mut Host, (from, start): Swipe) {
        host.handle(Event::Down(from));
        host.handle(Event::Move(start));
    }

    /// Starts one and goes up for 10 percent.
    fn slide_up(host: &mut Host, (from, (x, y)): Swipe) -> Vec<Action> {
        slide(host, (from, (x, y)));
        host.handle(Event::Move((x, y - TEN)))
    }

    /// Lets the timer fire until it is not started again.
    fn finish(host: &mut Host) {
        for _ in 0..100_000 {
            let actions = host.handle(Event::Prepare);
            if !matches!(actions.last(), Some(Action::StartTimer(_))) {
                return;
            }
        }
        panic!("the work does not end");
    }

    /// Lets the timer fire until the pages beside the shown one are drawn.
    fn until_let_go(host: &mut Host) {
        let mut timers = (0..10).map(|_| host.handle(Event::Prepare));
        assert!(timers.any(|actions| actions.contains(&Action::LetSleep)));
    }

    #[test]
    fn a_swipe_and_a_page_button_turn_the_page() {
        let test = Test::new();
        let mut host = test.rested();
        let first = host.page().to_vec();
        assert_eq!(swipe(&mut host, NEXT), SWIPED);
        let second = host.page().to_vec();
        assert_ne!(second, first);
        finish(&mut host);
        assert_eq!(host.handle(Event::Key(Turn::Previous)), TURNED);
        assert!(host.page() == first);
        host.handle(Event::Key(Turn::Next));
        assert!(host.page() == second);
        swipe(&mut host, PREVIOUS);
        assert!(host.page() == first);
    }

    #[test]
    fn a_tap_opens_the_menu_and_a_page_button_closes_it() {
        let test = Test::new();
        let mut host = test.rested();
        let page = host.page().to_vec();
        assert_eq!(swipe(&mut host, TEXT), SWIPED);
        assert!(host.page() != page);
        let closed = host.handle(Event::Key(Turn::Next));
        assert_eq!(closed[0], Action::Draw(Refresh::Flash));
        assert!(host.page() == page);
    }

    #[test]
    fn a_tap_in_the_lower_half_asks_for_nothing() {
        let test = Test::new();
        let mut host = test.rested();
        assert_eq!(swipe(&mut host, ((500, 900), (500, 900))), RELEASED);
    }

    #[test]
    fn a_finger_that_was_cancelled_or_never_came_down_does_nothing() {
        let test = Test::new();
        let mut host = test.rested();
        assert_eq!(host.handle(Event::Up(NEXT.1)), []);
        assert_eq!(host.handle(Event::Down(NEXT.0)), HELD);
        assert_eq!(host.handle(Event::Cancel), RELEASED);
        assert_eq!(host.handle(Event::Up(NEXT.1)), []);
        // A finger counts once.
        swipe(&mut host, NEXT);
        finish(&mut host);
        assert_eq!(host.handle(Event::Up(NEXT.1)), []);
    }

    #[test]
    fn the_sixth_turn_is_a_flash() {
        let test = Test::new();
        let mut host = test.host();
        let shown = host.handle(Event::Show);
        assert_eq!(shown[0], Action::Draw(Refresh::Flash));
        let turns = |host: &mut Host| {
            // After the end of the hold.
            let turn = |_| swipe(host, NEXT)[1];
            (0..6).map(turn).collect::<Vec<_>>()
        };
        let page = Action::Draw(Refresh::Page);
        let flash = Action::Draw(Refresh::Flash);
        let expected = [page, page, page, page, page, flash];
        assert_eq!(turns(&mut host), expected);
        // The count starts again after a lock, which ends with a flash.
        swipe(&mut host, NEXT);
        host.handle(Event::Hidden { is_locked: true });
        assert_eq!(host.handle(Event::Show)[0], flash);
        assert_eq!(turns(&mut host), expected);
    }

    #[test]
    fn a_shown_book_is_prepared_after_50_ms_until_nothing_is_left() {
        let test = Test::new();
        let mut host = test.host();
        assert_eq!(
            host.handle(Event::Show),
            [
                Action::Draw(Refresh::Flash),
                Action::HoldAwake,
                Action::StartTimer(Duration::from_millis(50)),
            ]
        );
        assert_eq!(
            host.handle(Event::Prepare),
            [Action::StartTimer(Duration::from_millis(1))]
        );
        finish(&mut host);
        assert!(host.session.is_counted());
        assert_eq!(host.handle(Event::Prepare), []);
    }

    #[test]
    fn it_is_held_awake_until_both_pages_beside_are_drawn_and_not_to_count() {
        let test = Test::new();
        let mut session = test.session();
        for _ in 0..2 {
            session.press(Turn::Next).unwrap();
        }
        session.save().unwrap();
        // Opened on the third page, which has a page on both sides.
        let mut host = test.host();
        host.handle(Event::Show);
        assert_eq!(host.handle(Event::Prepare), ON, "the next page");
        assert_eq!(host.handle(Event::Prepare), ON, "the page before");
        assert_eq!(
            host.handle(Event::Prepare),
            [Action::LetSleep, Action::StartTimer(NEXT_PAUSE)]
        );
        let parts = (0..1000).take_while(|_| host.handle(Event::Prepare) == ON);
        let parts = parts.count();
        assert!(parts > 1 && host.session.is_counted());
        // The first turn after the count draws both again, for their progress
        // boxes. After the next one, the page before is there already.
        assert_eq!(swipe(&mut host, NEXT), SWIPED);
        finish(&mut host);
        assert_eq!(swipe(&mut host, NEXT), SWIPED);
        assert_eq!(host.handle(Event::Prepare), ON);
        assert_eq!(host.handle(Event::Prepare), [Action::LetSleep]);
    }

    #[test]
    fn a_part_of_the_count_takes_20_ms() {
        let test = Test::new();
        test.step.set(1);
        let mut host = test.host();
        host.handle(Event::Show);
        until_let_go(&mut host);
        let before = test.now.get();
        assert_eq!(host.handle(Event::Prepare), ON);
        assert_eq!(test.now.get() - before, 21, "with the reading at its start");

        // While the made-up time stands, one part does it all.
        test.step.set(0);
        assert_eq!(host.handle(Event::Prepare), []);
        assert!(host.session.is_counted());
    }

    #[test]
    fn an_event_starts_the_timer_again_while_work_is_left() {
        let test = Test::new();
        let mut host = test.host();
        host.handle(Event::Show);
        until_let_go(&mut host);
        // The device may have slept and lost the timer.
        let again = Action::StartTimer(FIRST_PAUSE);
        let expected = [
            (Event::Down(TEXT.0), &[HELD[0], HELD[1], again][..]),
            (Event::Cancel, &[RELEASED[0], RELEASED[1], again]),
            (Event::Up(TEXT.1), &[again]),
            (Event::Save, &[Action::TellLibrary, again]),
        ];
        for (event, expected) in expected {
            assert_eq!(host.handle(event), expected, "{event:?}");
        }
        finish(&mut host);
        let expected = [
            (Event::Down(TEXT.0), &HELD[..]),
            (Event::Cancel, &RELEASED),
            (Event::Save, &[]),
        ];
        for (event, expected) in expected {
            assert_eq!(host.handle(event), expected, "{event:?}");
        }
    }

    #[test]
    fn page_turns_write_no_file() {
        let test = Test::new();
        let mut session = test.session();
        session.keep_choices(Choices {
            file: test.folder.join("settings.txt"),
            fonts: test.folder.join("fonts"),
            font: "Amaron".into(),
        });
        let mut host = test.host_of(session);
        host.handle(Event::Show);
        for turn in 0..20 {
            swipe(&mut host, NEXT);
            host.page();
            // With and without the work in between, the count included.
            if turn % 7 == 0 {
                finish(&mut host);
            }
        }
        assert_eq!(fs::read_dir(&test.folder).unwrap().count(), 0);
    }

    #[test]
    fn the_place_and_the_progress_are_written_at_a_lock_at_home_at_a_save_and_at_leaving() {
        let tell = Action::TellLibrary;
        let rested = [tell, Action::LetSleep, Action::StopTimer];
        let closed = [rested[0], rested[1], rested[2], Action::Close];
        for (event, expected) in [
            (Event::Hidden { is_locked: true }, &rested[..]),
            (Event::Hidden { is_locked: false }, &closed),
            (Event::Save, &[tell, Action::StartTimer(FIRST_PAUSE)]),
            (Event::Leave, &closed),
        ] {
            let test = Test::new();
            let mut host = test.host();
            host.handle(Event::Show);
            swipe(&mut host, NEXT);
            let page = host.page().to_vec();
            assert!(!test.places().exists());
            assert!(test.reported.borrow().is_empty());
            assert_eq!(host.handle(event), expected, "{event:?}");
            assert!(test.places().exists(), "{event:?}");
            assert!(test.host().page() == page, "{event:?}");
            assert_eq!(*test.reported.borrow(), [host.session.status()]);
            assert!(test.log.borrow().is_empty());
        }
    }

    #[test]
    fn only_a_new_draw_makes_a_new_report() {
        let test = Test::new();
        let mut host = test.host();
        let lock = Event::Hidden { is_locked: true };
        host.handle(lock);
        assert!(test.reported.borrow().is_empty(), "nothing was drawn");
        host.handle(Event::Show);
        finish(&mut host);
        host.handle(lock);
        for event in [lock, Event::Save] {
            assert!(!host.handle(event).contains(&Action::TellLibrary));
        }
        assert_eq!(test.reported.borrow().len(), 1);
        host.handle(Event::Show);
        swipe(&mut host, NEXT);
        assert!(host.handle(lock).contains(&Action::TellLibrary));
        let pages: Vec<usize> = test.reported.borrow().iter().map(|at| at.page).collect();
        assert_eq!(pages, [1, 2]);
    }

    #[test]
    fn a_failed_report_is_logged_and_the_book_goes_on_and_closes() {
        let test = Test::new();
        *test.outcome.borrow_mut() = Err("a made-up reason".into());
        let mut host = test.rested();
        assert_eq!(host.handle(Event::Save), []);
        assert_eq!(*test.log.borrow(), ["a made-up reason"]);
        assert_eq!(swipe(&mut host, NEXT), SWIPED);
        let closed = [Action::LetSleep, Action::StopTimer, Action::Close];
        assert_eq!(host.handle(Event::Leave), closed);
        assert!(test.places().exists());
        assert_eq!(test.log.borrow().len(), 2);
    }

    #[test]
    fn a_failed_report_does_not_hide_another_reason() {
        // Both are logged, and why a book closed comes last.
        let test = Test::of(TestEpub::files(&[&text(90), "<html><body>"]));
        *test.outcome.borrow_mut() = Err("a made-up reason".into());
        let mut host = test.rested();
        let mut swipes = (0..100).map(|_| swipe(&mut host, NEXT));
        assert!(swipes.any(|actions| actions.last() == Some(&Action::Close)));
        let last = test.log.borrow().last().unwrap().clone();
        assert!(last.starts_with("OEBPS/1 is malformed"), "{last}");

        let test = Test::new();
        *test.outcome.borrow_mut() = Err("a made-up reason".into());
        let mut host = test.rested();
        swipe(&mut host, NEXT);
        // A folder is where the file should be.
        fs::create_dir(test.places()).unwrap();
        host.handle(Event::Save);
        assert_eq!(test.log.borrow().len(), 2);
        assert_eq!(test.log.borrow()[0], "a made-up reason");
    }

    #[test]
    fn a_locked_device_keeps_the_book_and_does_no_work() {
        let test = Test::new();
        let mut host = test.rested();
        swipe(&mut host, TEXT);
        let menu = host.page().to_vec();
        host.handle(Event::Hidden { is_locked: true });
        // A timer that was already on its way.
        assert_eq!(host.handle(Event::Prepare), []);
        assert_eq!(host.handle(Event::Show)[0], Action::Draw(Refresh::Flash));
        assert!(host.page() == menu);
    }

    #[test]
    fn a_lock_during_the_count_stops_it_also_for_a_late_timer() {
        let test = Test::new();
        let mut host = test.host();
        host.handle(Event::Show);
        until_let_go(&mut host);
        host.handle(Event::Hidden { is_locked: true });
        assert_eq!(host.handle(Event::Prepare), []);
        assert!(!host.session.is_counted());
    }

    #[test]
    fn a_finger_that_was_down_at_a_lock_is_forgotten() {
        let test = Test::new();
        let mut host = test.rested();
        host.handle(Event::Down(NEXT.0));
        host.handle(Event::Hidden { is_locked: true });
        assert_eq!(host.handle(Event::Up(NEXT.1)), []);
    }

    #[test]
    fn nothing_is_asked_for_after_the_end() {
        let test = Test::new();
        let mut host = test.rested();
        host.handle(Event::Leave);
        // Closing sends a hide and an exit, and more may be on their way.
        for event in [
            Event::Hidden { is_locked: false },
            Event::Leave,
            Event::Save,
            Event::Show,
            Event::Down(NEXT.0),
            Event::Up(NEXT.1),
            Event::Key(Turn::Next),
            Event::Prepare,
            Event::Down(LEFT.0),
            Event::Move(LEFT.1),
            Event::Move((50, 500)),
            Event::Notice,
            Event::Down(WORD),
            Event::Hold,
        ] {
            assert_eq!(host.handle(event), [], "{event:?}");
        }
    }

    #[test]
    fn a_slide_counts_from_where_it_starts_and_from_the_light_then() {
        let test = Test::new();
        let mut host = test.rested();
        assert_eq!(host.handle(Event::Down((50, 1000))), HELD);
        // 1 px too short for a slide, and too far for a long press.
        assert_eq!(host.handle(Event::Move((50, 801))), RELEASED);
        test.brightness.set(Some(20));
        assert_eq!(host.handle(Event::Move((50, 700))), []);
        // Read once, at the start.
        test.brightness.set(Some(90));
        let up = host.handle(Event::Move((50, 700 - TEN)));
        assert_eq!(up, [set(Light::Brightness, 30), SOON, Action::HoldAwake]);
        // Down again, now outside the edge.
        let down = host.handle(Event::Move((600, 700 + TEN)));
        assert_eq!(down, [set(Light::Brightness, 10), SOON]);
    }

    #[test]
    fn the_right_edge_changes_the_warmth_and_up_is_warmer() {
        let test = Test::new();
        let mut host = test.rested();
        let up = slide_up(&mut host, RIGHT);
        assert_eq!(up, [set(Light::Warmth, 40), SOON, Action::HoldAwake]);
        let ends = [-700, 2300].map(|y| host.handle(Event::Move((1060, y)))[0]);
        assert_eq!(ends, [set(Light::Warmth, 100), set(Light::Warmth, 0)]);
    }

    #[test]
    fn the_light_is_set_only_when_its_percent_changes() {
        let test = Test::new();
        for (edge, light, percent) in [(LEFT, Light::Brightness, 42), (RIGHT, Light::Warmth, 30)] {
            let mut host = test.rested();
            slide(&mut host, edge);
            let (x, y) = edge.1;
            let mut shown = vec![percent];
            for up in 0..=TEN {
                let actions = host.handle(Event::Move((x, y - up)));
                if let [Action::SetLight { percent, .. }, SOON, ..] = actions[..] {
                    assert_eq!(actions[0], set(light, percent));
                    shown.push(percent);
                } else {
                    assert_eq!(actions, []);
                }
            }
            assert_eq!(shown, (percent..=percent + 10).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_finger_of_a_slide_does_nothing_else_when_it_leaves() {
        // It would open the menu, turn the page or set a bookmark.
        for (down, up) in [
            ((50, 700), (50, 700)),
            ((1060, 700), (300, 700)),
            ((1060, 20), (1060, 20)),
        ] {
            let test = Test::new();
            let mut host = test.rested();
            let page = host.page().to_vec();
            host.handle(Event::Down(down));
            host.handle(Event::Move((down.0, down.1 + 300)));
            host.handle(Event::Up(up));
            host.handle(Event::Notice);
            assert!(host.page() == page, "{down:?}");
            swipe(&mut host, (down, up));
            assert!(host.page() != page, "{down:?}");
        }
    }

    #[test]
    fn a_touch_that_moves_but_starts_no_slide_works_as_before() {
        let test = Test::new();
        let mut host = test.rested();
        host.handle(Event::Down(NEXT.0));
        // Only the long press is over.
        assert_eq!(host.handle(Event::Move((500, 705))), RELEASED);
        assert_eq!(host.handle(Event::Up(NEXT.1)), TURNED);
        // While work is left, moves do not put it off.
        assert_eq!(host.handle(Event::Move((500, 705))), []);
        host.handle(Event::Down(NEXT.0));
        assert_eq!(host.handle(Event::Move((500, 705))), [Action::StopHold]);
        assert_eq!(host.handle(Event::Move((300, 705))), []);
    }

    #[test]
    fn a_light_that_cannot_be_read_starts_no_slide() {
        let test = Test::new();
        test.warmth.set(None);
        let mut host = test.rested();
        assert_eq!(slide_up(&mut host, RIGHT), []);
        // It is still a swipe, if it goes further to the side in the end.
        assert_eq!(host.handle(Event::Up((400, 800))), TURNED);
        finish(&mut host);
        assert_ne!(slide_up(&mut host, LEFT), []);
    }

    #[test]
    fn no_slide_starts_while_a_panel_is_open() {
        let test = Test::new();
        let mut host = test.rested();
        swipe(&mut host, TEXT);
        finish(&mut host);
        assert_eq!(slide_up(&mut host, LEFT), []);
    }

    #[test]
    fn a_slide_shows_its_value_and_takes_it_away_after_the_finger_has_left() {
        let test = Test::new();
        let mut host = test.rested();
        let page = host.page().to_vec();
        slide_up(&mut host, LEFT);
        assert!(host.page() == page, "not yet");
        let shown = [Action::Draw(Refresh::Page), Action::StartTimer(FIRST_PAUSE)];
        assert_eq!(host.handle(Event::Notice), shown, "still held awake");
        let mut session = test.session();
        let notice = session.page_with_light(Light::Brightness, 52);
        assert!(host.page() == notice);

        finish(&mut host);
        assert_eq!(
            host.handle(Event::Up((50, 800 - 2 * TEN))),
            [
                set(Light::Brightness, 62),
                kept(Light::Brightness, 62),
                Action::Draw(Refresh::Page),
                Action::HoldAwake,
                LATER,
                Action::StartTimer(FIRST_PAUSE),
            ]
        );
        let notice = session.page_with_light(Light::Brightness, 62);
        assert!(host.page() == notice);
        assert_eq!(host.handle(Event::Notice), shown);
        assert!(host.page() == page);
        // The timer fires once.
        finish(&mut host);
        assert_eq!(host.handle(Event::Notice), []);
    }

    #[test]
    fn the_notice_of_the_warmth_has_its_percent() {
        let test = Test::new();
        let mut host = test.rested();
        slide_up(&mut host, RIGHT);
        host.handle(Event::Notice);
        let mut session = test.session();
        // 40 percent of the way from 6400 to 1500 K.
        assert!(host.page() == session.page_with_light(Light::Warmth, 4440));
    }

    #[test]
    fn a_light_that_ends_where_it_was_is_not_kept() {
        let test = Test::new();
        let mut host = test.rested();
        slide_up(&mut host, LEFT);
        let back = host.handle(Event::Up(LEFT.1));
        assert_eq!(
            back[..3],
            [
                set(Light::Brightness, 42),
                Action::Draw(Refresh::Page),
                LATER
            ]
        );
    }

    #[test]
    fn a_cancelled_slide_ends_at_its_last_value() {
        let test = Test::new();
        let mut host = test.rested();
        slide_up(&mut host, LEFT);
        assert_eq!(
            host.handle(Event::Cancel),
            [
                kept(Light::Brightness, 52),
                Action::Draw(Refresh::Page),
                LATER,
                Action::StartTimer(FIRST_PAUSE),
            ]
        );
        finish(&mut host);
        assert_eq!(host.handle(Event::Move((50, 300))), []);
        assert_eq!(host.handle(Event::Up((50, 300))), []);
    }

    #[test]
    fn another_draw_removes_the_notice() {
        let turned = [
            Action::StopNotice,
            Action::Draw(Refresh::Page),
            Action::StartTimer(FIRST_PAUSE),
        ];
        let shown = [
            Action::StopNotice,
            Action::Draw(Refresh::Flash),
            Action::StartTimer(FIRST_PAUSE),
        ];
        for (event, expected) in [(Event::Key(Turn::Next), turned), (Event::Show, shown)] {
            let test = Test::new();
            let mut host = test.rested();
            slide_up(&mut host, LEFT);
            host.handle(Event::Up((50, 800 - TEN)));
            assert_eq!(host.handle(event), expected, "{event:?}");
            let page = host.page().to_vec();
            // A timer that was already on its way.
            finish(&mut host);
            assert_eq!(host.handle(Event::Notice), [], "{event:?}");
            let mut session = test.session();
            if event != Event::Show {
                session.press(Turn::Next).unwrap();
            }
            assert!(page == session.page(), "{event:?}");
        }
    }

    #[test]
    fn a_page_button_during_a_slide_turns_the_page_and_the_slide_goes_on() {
        let test = Test::new();
        let mut host = test.rested();
        slide_up(&mut host, LEFT);
        host.handle(Event::Notice);
        host.handle(Event::Move((50, 800)));
        let turned = host.handle(Event::Key(Turn::Next));
        let page = Action::Draw(Refresh::Page);
        assert_eq!(turned, [page, Action::StartTimer(FIRST_PAUSE)]);
        let mut session = test.session();
        session.press(Turn::Next).unwrap();
        assert!(host.page() == session.page());
        assert_eq!(host.handle(Event::Notice)[0], page);
        assert!(host.page() == session.page_with_light(Light::Brightness, 42));
        let up = host.handle(Event::Move((50, 800 - TEN)));
        assert_eq!(up[0], set(Light::Brightness, 52));
    }

    #[test]
    fn a_page_button_ends_a_touch_that_is_still_down() {
        // A long press, a tap on a word, a swipe and the slide of a light.
        for (down, late) in [
            (WORD, Event::Hold),
            (WORD, Event::Up(WORD)),
            (NEXT.0, Event::Up(NEXT.1)),
            (LEFT.0, Event::Move(LEFT.1)),
        ] {
            let test = Test::new();
            let mut host = test.rested();
            assert_eq!(host.handle(Event::Down(down)), HELD);
            // The device is awake since the finger came down.
            assert_eq!(host.handle(Event::Key(Turn::Next)), SWIPED, "{late:?}");
            let mut session = test.session();
            session.press(Turn::Next).unwrap();
            finish(&mut host);
            assert_eq!(host.handle(late), [], "{late:?}");
            assert_eq!(host.handle(Event::Move((50, 300))), [], "{late:?}");
            assert!(host.page() == session.page(), "{late:?}");
            assert!(test.asked.borrow().is_empty(), "{late:?}");
        }
    }

    #[test]
    fn a_page_button_ends_a_touch_whose_hold_is_over() {
        // A rest on white space, whose lift is a tap, and the start of a swipe.
        for (down, over, up) in [
            (MARGIN, Event::Hold, MARGIN),
            (NEXT.0, Event::Move((500, 705)), NEXT.1),
        ] {
            let test = Test::new();
            let mut host = test.rested();
            host.handle(Event::Down(down));
            assert_eq!(host.handle(over).last(), Some(&Action::LetSleep));
            assert_eq!(host.handle(Event::Key(Turn::Next)), TURNED, "{over:?}");
            finish(&mut host);
            assert_eq!(host.handle(Event::Up(up)), [], "{over:?}");
        }
    }

    #[test]
    fn a_page_button_without_a_page_to_turn_to_also_ends_the_touch() {
        let test = Test::new();
        let mut host = test.rested();
        host.handle(Event::Down(WORD));
        assert_eq!(host.handle(Event::Key(Turn::Previous)), RELEASED);
        assert_eq!(host.handle(Event::Up(WORD)), []);
    }

    #[test]
    fn leaving_the_screen_during_a_slide_keeps_the_light_and_forgets_the_slide() {
        for (event, is_end) in [
            (Event::Hidden { is_locked: true }, false),
            (Event::Hidden { is_locked: false }, true),
            (Event::Leave, true),
        ] {
            for light in [Some(52), None] {
                let test = Test::new();
                let mut host = test.rested();
                let page = host.page().to_vec();
                slide_up(&mut host, LEFT);
                host.handle(Event::Notice);
                if light.is_none() {
                    host.handle(Event::Move(LEFT.1));
                } else {
                    host.handle(Event::Move((50, 800 - 2 * TEN)));
                    host.handle(Event::Move((50, 800 - TEN)));
                }
                let mut expected = Vec::new();
                expected.extend(light.map(|percent| kept(Light::Brightness, percent)));
                expected.extend([Action::StopNotice, Action::TellLibrary]);
                expected.extend([Action::LetSleep, Action::StopTimer]);
                expected.extend(is_end.then_some(Action::Close));
                assert_eq!(host.handle(event), expected, "{event:?}");
                assert!(host.page() == page, "{event:?}");
                for late in [Event::Notice, Event::Move((50, 300)), Event::Up((50, 300))] {
                    assert_eq!(host.handle(late), [], "{event:?} {late:?}");
                }
            }
        }
    }

    #[test]
    fn a_lock_after_a_slide_takes_the_notice_away() {
        let test = Test::new();
        let mut host = test.rested();
        let page = host.page().to_vec();
        slide_up(&mut host, LEFT);
        host.handle(Event::Up((50, 800 - TEN)));
        assert_eq!(
            host.handle(Event::Hidden { is_locked: true }),
            [
                Action::StopNotice,
                Action::TellLibrary,
                Action::LetSleep,
                Action::StopTimer
            ]
        );
        assert_eq!(host.handle(Event::Notice), []);
        assert!(host.page() == page);
    }

    #[test]
    fn it_is_held_awake_while_the_timer_of_the_notice_runs() {
        let test = Test::new();
        let mut host = test.rested();
        let mut awake = Vec::new();
        let mut handle = |event| {
            let actions = host.handle(event);
            let is_awake = |action: &Action| match action {
                Action::HoldAwake => Some(true),
                Action::LetSleep => Some(false),
                _ => None,
            };
            awake.extend(actions.iter().filter_map(is_awake));
            awake.last().copied()
        };
        for _ in 0..3 {
            assert_eq!(handle(Event::Down(LEFT.0)), Some(true), "for the hold");
            assert_eq!(handle(Event::Move(LEFT.1)), Some(false));
            assert_eq!(handle(Event::Move((50, 700))), Some(true));
            // Nothing is left to prepare, but the timer runs.
            assert_eq!(handle(Event::Prepare), Some(true));
            assert_eq!(handle(Event::Notice), Some(true), "for the page beside");
            assert_eq!(handle(Event::Prepare), Some(false));
            assert_eq!(handle(Event::Move((50, 600))), Some(true));
            assert_eq!(handle(Event::Up((50, 600))), Some(true));
            assert_eq!(handle(Event::Prepare), Some(true));
            assert_eq!(handle(Event::Notice), Some(true));
            assert_eq!(handle(Event::Prepare), Some(false));
        }
        let expected = [true, false].repeat(9);
        assert_eq!(awake, expected, "never two of the same in a row");
    }

    #[test]
    fn a_long_press_on_a_word_shows_its_definition_and_the_release_does_nothing() {
        let test = Test::new();
        let mut host = test.rested();
        assert_eq!(host.handle(Event::Down(WORD)), HELD);
        // Still held awake, now for the page.
        let shown = [Action::Draw(Refresh::Page), Action::StartTimer(FIRST_PAUSE)];
        assert_eq!(host.handle(Event::Hold), shown);
        assert_eq!(*test.asked.borrow(), ["The"]);
        let mut session = test.session();
        session.define(&definition("The", 2));
        let panel = session.page();
        assert!(host.page() == panel);

        finish(&mut host);
        assert_eq!(host.handle(Event::Up(WORD)), []);
        assert!(host.page() == panel);
        // The timer fires once.
        assert_eq!(host.handle(Event::Hold), []);
        assert_eq!(test.asked.borrow().len(), 1);
        // A lock keeps the panel.
        host.handle(Event::Hidden { is_locked: true });
        host.handle(Event::Show);
        assert!(host.page() == panel);
    }

    #[test]
    fn a_text_that_the_session_refuses_draws_nothing_and_the_release_does_nothing() {
        let test = Test::new();
        // The made-up dictionary answers with a body that shows nothing.
        test.lines.set(0);
        let mut host = test.rested();
        let page = host.page().to_vec();
        // Only the hold has ended.
        assert_eq!(hold(&mut host, WORD), [Action::LetSleep]);
        assert_eq!(*test.asked.borrow(), ["The"]);
        assert!(host.page() == page);
        assert_eq!(host.handle(Event::Up(WORD)), []);
        assert!(host.page() == page);
    }

    #[test]
    fn a_long_press_on_white_space_is_a_tap_when_the_finger_leaves() {
        let test = Test::new();
        let mut host = test.rested();
        let page = host.page().to_vec();
        assert_eq!(hold(&mut host, MARGIN), [Action::LetSleep]);
        assert!(test.asked.borrow().is_empty() && host.page() == page);
        // It opens the menu, as always.
        assert_eq!(host.handle(Event::Up(MARGIN)), TURNED);
        assert!(host.page() != page);
    }

    #[test]
    fn a_finger_that_moves_more_than_30_px_presses_no_longer() {
        for (right, down, is_kept) in [
            (30, 0, true),
            (0, -30, true),
            (21, 21, true),
            (31, 0, false),
            (0, 31, false),
            (-22, 22, false),
        ] {
            let test = Test::new();
            let mut host = test.rested();
            host.handle(Event::Down(WORD));
            let moved = host.handle(Event::Move((WORD.0 + right, WORD.1 + down)));
            // Coming back makes no long press of it again.
            assert_eq!(host.handle(Event::Move(WORD)), [], "{right} {down}");
            let held = host.handle(Event::Hold);
            let asked = test.asked.borrow().len();
            let released = host.handle(Event::Up(WORD));
            if is_kept {
                assert_eq!(moved, [], "{right} {down}");
                assert_eq!(held[0], Action::Draw(Refresh::Page), "{right} {down}");
                assert_eq!(asked, 1, "{right} {down}");
            } else {
                assert_eq!(moved, RELEASED, "{right} {down}");
                assert_eq!((held, asked), (vec![], 0), "{right} {down}");
                assert_eq!(released, TURNED, "the tap, {right} {down}");
            }
        }
    }

    #[test]
    fn a_finger_that_leaves_before_350_ms_taps_or_swipes_as_before() {
        let test = Test::new();
        let mut host = test.rested();
        // A tap on a word in the top half opens the menu.
        assert_eq!(swipe(&mut host, (WORD, WORD)), SWIPED);
        finish(&mut host);
        assert_eq!(host.handle(Event::Hold), [], "a timer that was on its way");
        let closed = swipe(&mut host, (WORD, WORD));
        assert_eq!(closed[1], Action::Draw(Refresh::Flash));
        finish(&mut host);
        assert_eq!(swipe(&mut host, (WORD, (WORD.0 + 400, WORD.1))), RELEASED);
        assert_eq!(swipe(&mut host, ((WORD.0 + 400, WORD.1), WORD)), SWIPED);
        assert!(test.asked.borrow().is_empty());
    }

    #[test]
    fn a_slide_of_a_light_is_no_long_press() {
        let test = Test::new();
        let mut host = test.rested();
        // The word is in the left edge.
        host.handle(Event::Down(WORD));
        assert_eq!(host.handle(Event::Move((WORD.0, WORD.1 + 200))), RELEASED);
        let down = host.handle(Event::Move((WORD.0, WORD.1 + 200 + TEN)));
        assert_eq!(down[0], set(Light::Brightness, 32));
        assert_eq!(host.handle(Event::Hold), []);
        assert!(test.asked.borrow().is_empty());
    }

    #[test]
    fn a_long_press_while_a_panel_is_open_looks_nothing_up() {
        let test = Test::new();
        let mut host = test.rested();
        swipe(&mut host, TEXT);
        finish(&mut host);
        let menu = host.page().to_vec();
        assert_eq!(hold(&mut host, WORD), [Action::LetSleep]);
        assert!(test.asked.borrow().is_empty() && host.page() == menu);
        // The release is the tap that closes the menu.
        let closed = host.handle(Event::Up(WORD));
        assert_eq!(closed[0], Action::Draw(Refresh::Flash));

        // A definition is a panel too.
        finish(&mut host);
        hold(&mut host, WORD);
        host.handle(Event::Up(WORD));
        finish(&mut host);
        assert_eq!(hold(&mut host, WORD), [Action::LetSleep]);
        assert_eq!(test.asked.borrow().len(), 1);
        let closed = host.handle(Event::Up(WORD));
        assert_eq!(closed[0], Action::Draw(Refresh::Flash));
    }

    #[test]
    fn a_cancel_a_lock_and_the_end_stop_a_long_press() {
        let rested = [
            Action::StopHold,
            Action::TellLibrary,
            Action::LetSleep,
            Action::StopTimer,
        ];
        let closed = [
            Action::StopHold,
            Action::TellLibrary,
            Action::LetSleep,
            Action::StopTimer,
            Action::Close,
        ];
        for (event, expected) in [
            (Event::Cancel, &RELEASED[..]),
            (Event::Hidden { is_locked: true }, &rested),
            (Event::Hidden { is_locked: false }, &closed),
            (Event::Leave, &closed),
        ] {
            let test = Test::new();
            let mut host = test.rested();
            host.handle(Event::Down(WORD));
            assert_eq!(host.handle(event), expected, "{event:?}");
            assert_eq!(host.handle(Event::Hold), [], "{event:?}");
            assert_eq!(host.handle(Event::Up(WORD)), [], "{event:?}");
            assert!(test.asked.borrow().is_empty(), "{event:?}");
        }
    }

    #[test]
    fn it_is_held_awake_while_the_timer_of_the_hold_runs() {
        let test = Test::new();
        let mut host = test.rested();
        let mut awake = Vec::new();
        let mut handle = |event| {
            let actions = host.handle(event);
            let is_awake = |action: &Action| match action {
                Action::HoldAwake => Some(true),
                Action::LetSleep => Some(false),
                _ => None,
            };
            awake.extend(actions.iter().filter_map(is_awake));
            awake.last().copied()
        };
        // A tap that does nothing.
        assert_eq!(handle(Event::Down((500, 900))), Some(true));
        assert_eq!(handle(Event::Up((500, 900))), Some(false));
        // A finger that moves away and stays down.
        assert_eq!(handle(Event::Down((500, 900))), Some(true));
        assert_eq!(handle(Event::Move((500, 940))), Some(false));
        assert_eq!(handle(Event::Up((500, 940))), Some(false));
        // A long press on white space, whose release opens the menu.
        assert_eq!(handle(Event::Down(MARGIN)), Some(true));
        assert_eq!(handle(Event::Hold), Some(false));
        assert_eq!(handle(Event::Up(MARGIN)), Some(true), "for the menu");
        assert_eq!(handle(Event::Prepare), Some(false));
        assert_eq!(handle(Event::Down(MARGIN)), Some(true));
        assert_eq!(handle(Event::Up(MARGIN)), Some(true), "for the page");
        assert_eq!(handle(Event::Prepare), Some(false));
        // A long press on a word.
        assert_eq!(handle(Event::Down(WORD)), Some(true));
        assert_eq!(handle(Event::Hold), Some(true), "for the definition");
        assert_eq!(handle(Event::Prepare), Some(false));
        assert_eq!(handle(Event::Up(WORD)), Some(false));
        let expected = [true, false].repeat(6);
        assert_eq!(awake, expected, "never two of the same in a row");
    }

    #[test]
    fn swipes_and_buttons_turn_the_parts_of_a_definition_and_a_tap_above_it_closes_it() {
        let test = Test::new();
        test.lines.set(200);
        let mut host = test.rested();
        let page = host.page().to_vec();
        hold(&mut host, WORD);
        host.handle(Event::Up(WORD));
        finish(&mut host);
        let first = host.page().to_vec();
        assert_eq!(swipe(&mut host, NEXT), SWIPED);
        let second = host.page().to_vec();
        assert!(second != first && second != page);
        finish(&mut host);
        assert_eq!(host.handle(Event::Key(Turn::Next)), TURNED);
        assert!(host.page() != second);
        host.handle(Event::Key(Turn::Previous));
        assert!(host.page() == second);
        swipe(&mut host, PREVIOUS);
        assert!(host.page() == first);

        // Nothing is before the first part.
        finish(&mut host);
        assert_eq!(swipe(&mut host, PREVIOUS), RELEASED);
        assert_eq!(host.handle(Event::Key(Turn::Previous)), []);
        assert!(host.page() == first);
        // On the panel, then above it.
        assert_eq!(swipe(&mut host, TEXT), RELEASED);
        assert!(host.page() == first);
        finish(&mut host);
        let closed = swipe(&mut host, ((500, 300), (500, 300)));
        assert_eq!(closed[1], Action::Draw(Refresh::Flash));
        assert!(host.page() == page);
    }

    #[test]
    fn a_place_that_cannot_be_written_is_logged_and_the_finger_forgotten() {
        let test = Test::new();
        let mut host = test.rested();
        swipe(&mut host, NEXT);
        finish(&mut host);
        // A folder is where the file should be, and the place is written before
        // a word is looked up.
        fs::create_dir(test.places()).unwrap();
        // Along the first line of this page, until the finger is on a word.
        let on_a_word = (30..400).step_by(10).find(|&x| {
            host.handle(Event::Cancel);
            hold(&mut host, (x, 48));
            !test.log.borrow().is_empty()
        });
        let x = on_a_word.expect("a word on the first line");
        assert_eq!(test.log.borrow().len(), 1);
        assert!(test.asked.borrow().is_empty());
        assert_eq!(host.handle(Event::Up((x, 48))), []);
    }

    #[test]
    fn the_button_that_closes_the_book_saves_and_ends() {
        let test = Test::new();
        let mut host = test.rested();
        swipe(&mut host, NEXT);
        finish(&mut host);
        swipe(&mut host, TEXT);
        finish(&mut host);
        assert!(!test.places().exists());
        assert_eq!(
            swipe(&mut host, CLOSE_BOOK),
            [
                Action::StopHold,
                Action::TellLibrary,
                Action::LetSleep,
                Action::StopTimer,
                Action::Close
            ]
        );
        assert!(test.places().exists());
    }

    #[test]
    fn a_damaged_chapter_ends_the_program_and_keeps_the_place() {
        let test = Test::of(TestEpub::files(&[&text(90), "<html><body>"]));
        let mut host = test.rested();
        // More swipes than the first file has pages.
        let mut swipes = (0..100).map(|_| swipe(&mut host, NEXT));
        assert!(swipes.any(|actions| actions.last() == Some(&Action::Close)));
        assert!(test.log.borrow()[0].starts_with("OEBPS/1 is malformed"));
        assert!(test.places().exists());
    }

    #[test]
    fn a_save_that_fails_is_logged() {
        let test = Test::new();
        let mut host = test.rested();
        swipe(&mut host, NEXT);
        // A folder is where the file should be.
        fs::create_dir(test.places()).unwrap();
        host.handle(Event::Save);
        assert_eq!(test.log.borrow().len(), 1);
    }

    #[test]
    fn fonts_of_a_book_that_cannot_be_read_are_logged() {
        let css = "@font-face { font-family: one; src: url(r.ttf) } p { font-family: one }";
        let body = "<link rel='stylesheet' href='a.css'/><p>The river ran slowly.</p>";
        let files: [(&str, &[u8]); 2] = [
            ("OEBPS/a.css", css.as_bytes()),
            ("OEBPS/r.ttf", b"no font at all"),
        ];
        let test = Test::of(TestEpub::identified("", body, &files));
        let chosen = format!("{}\n", test.epub.path.display());
        fs::write(test.folder.join("book-fonts"), chosen).unwrap();
        let mut host = test.host();
        host.handle(Event::Show);
        assert_eq!(*test.log.borrow(), ["OEBPS/r.ttf is broken"]);
    }
}
