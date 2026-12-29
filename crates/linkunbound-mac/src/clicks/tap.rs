//! The hold on the main button of the mouse. The mouse of the whole session waits on this thread,
//! so nothing here may block or panic.
#![allow(unsafe_code)]

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use block2::RcBlock;
use linkunbound_core::intercept::{App, Patience, Point, Press, Released, Running, Watched};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2::{ClassType, msg_send};
use objc2_app_kit::{
    NSEvent, NSPopUpMenuWindowLevel, NSRunningApplication, NSWindow, NSWorkspace,
    NSWorkspaceDidActivateApplicationNotification,
};
use objc2_core_foundation::{
    CFArray, CFDictionary, CFMachPort, CFNumber, CFRetained, CFRunLoop, CFString, CGPoint,
    kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGDisplayBounds, CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventTapOptions,
    CGEventTapPlacement, CGEventTapProxy, CGEventType, CGMainDisplayID, CGWindowListCopyWindowInfo,
    CGWindowListOption, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
};
use objc2_foundation::{NSInteger, NSNotification, NSObjectProtocol, NSPoint};

use super::Heard;
use super::eyes::{Ask, PATIENCE, answer_until_done, is_trusted};

/// How far a hand may shake and still click.
const SLACK: Point = (4, 4);
/// How often the permission is checked between clicks; after each one it is checked at once.
const CHECKS_EVERY_SECONDS: f64 = 2.0;

/// Everything is let go of when this is dropped: the tap, the watch on apps and both threads.
pub struct Catching {
    fronts: Retained<ProtocolObject<dyn NSObjectProtocol>>,
    stop: Arc<AtomicBool>,
    turning: Turning,
    running: Option<JoinHandle<()>>,
}

impl Catching {
    /// Not any more once the person takes the permission back.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| !running.is_finished())
    }
}

impl Drop for Catching {
    fn drop(&mut self) {
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(self.fronts.as_ref());
        }
        self.stop.store(true, Ordering::Release);
        self.turning.0.stop();
        if let Some(running) = self.running.take() {
            let _ = running.join();
        }
    }
}

struct Turning(CFRetained<CFRunLoop>);

// SAFETY: a run loop may be stopped from any thread, and nothing else is asked of it.
unsafe impl Send for Turning {}

/// Nothing starts with no app to watch, nor without the permission; it is never asked for here.
/// Call it on the main thread, whose run loop says which app comes to the front.
#[must_use]
pub fn catch(watched: Watched, heard: impl Fn(Heard) + Send + 'static) -> Option<Catching> {
    if watched.is_empty() || !is_trusted() {
        return None;
    }
    let (ask, asked) = channel();
    let (answer, answers) = channel();
    std::thread::Builder::new()
        .name("links".to_owned())
        .spawn(move || {
            hurry();
            answer_until_done(&asked, &answer);
        })
        .ok()?;
    let double = Duration::from_secs_f64(NSEvent::doubleClickInterval().clamp(0.0, 5.0));
    let stop = Arc::new(AtomicBool::new(false));
    let (up, came_up) = channel();
    let running = {
        let (watched, ask, stop) = (watched.clone(), ask.clone(), Arc::clone(&stop));
        std::thread::Builder::new()
            .name("clicks".to_owned())
            .spawn(move || {
                let tap = Tap {
                    watched,
                    heard: Box::new(heard),
                    ask,
                    answers,
                    double,
                    port: OnceCell::new(),
                    press: RefCell::default(),
                    kept: RefCell::default(),
                    patience: RefCell::default(),
                    clicks: Cell::new(0),
                };
                tap.hold_the_mouse(&stop, &up);
            })
            .ok()?
    };
    let turning = came_up.recv().ok()?;
    Some(Catching {
        fronts: wake_what_comes_forward(watched, ask),
        stop,
        turning,
        running: Some(running),
    })
}

/// The mouse of the person waits on both threads.
fn hurry() {
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
}

fn wake_what_comes_forward(
    watched: Watched,
    ask: Sender<Ask>,
) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
    let tell = move || {
        let front = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .filter(|app| {
                app.bundleIdentifier()
                    .is_some_and(|id| app_for(&watched, &id.to_string()).is_some())
            });
        if let Some(front) = front {
            let _ = ask.send(Ask::Wake(front.processIdentifier()));
        }
    };
    tell();
    let block = RcBlock::new(move |_: NonNull<NSNotification>| tell());
    unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
                None,
                &block,
            )
    }
}

fn app_for<'a>(watched: &'a Watched, bundle_id: &str) -> Option<&'a App> {
    watched.app_for(&Running::Macos { bundle_id })
}

struct Tap {
    watched: Watched,
    heard: Box<dyn Fn(Heard)>,
    ask: Sender<Ask>,
    answers: Receiver<(u32, Option<String>)>,
    double: Duration,
    port: OnceCell<CFRetained<CFMachPort>>,
    press: RefCell<Press>,
    /// The press the app was not told of, as macOS sent it.
    kept: RefCell<Option<CFRetained<CGEvent>>>,
    patience: RefCell<Patience>,
    clicks: Cell<u32>,
}

unsafe extern "C-unwind" fn on_event(
    stream: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    tap: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: the tap is taken off the run loop before what it points at goes away, on this thread.
    let (tap, seen) = unsafe { (&*tap.cast::<Tap>(), event.as_ref()) };
    // Nobody else empties the pool of this thread, which lives as long as TaBear.
    if autoreleasepool(|_| tap.keeps(stream, kind, seen)) {
        null_mut()
    } else {
        event.as_ptr()
    }
}

/// macOS drops every click of the session while a tap outlives its permission, and goes on calling
/// the process trusted: only a new tap tells.
fn may_hold_the_mouse() -> bool {
    unsafe extern "C-unwind" fn let_by(
        _: CGEventTapProxy,
        _: CGEventType,
        event: NonNull<CGEvent>,
        _: *mut c_void,
    ) -> *mut CGEvent {
        event.as_ptr()
    }
    let port = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::TailAppendEventTap,
            CGEventTapOptions::Default,
            // Never a click: nobody answers this tap, and one that fell in it would wait.
            1 << CGEventType::OtherMouseDragged.0,
            Some(let_by),
            null_mut(),
        )
    };
    port.inspect(|port| port.invalidate()).is_some()
}

/// The mark the end-to-end tests put on a click of theirs, which stands for a person's.
#[cfg(feature = "e2e-seam")]
const PLAYED: Option<i64> = Some(0x5445_5354);
#[cfg(not(feature = "e2e-seam"))]
const PLAYED: Option<i64> = None;

/// What a program sends carries its process; the mouse has none.
fn by_a_person(process: i64, mark: i64) -> bool {
    process == 0 || PLAYED == Some(mark)
}

fn whole(at: CGPoint) -> Point {
    (at.x.round() as i32, at.y.round() as i32)
}

impl Tap {
    fn hold_the_mouse(&self, stop: &AtomicBool, up: &Sender<Turning>) {
        hurry();
        let events = [
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::LeftMouseDragged,
        ];
        let port = unsafe {
            CGEvent::tap_create(
                CGEventTapLocation::SessionEventTap,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::Default,
                events.iter().fold(0, |all, one| all | 1 << one.0),
                Some(on_event),
                std::ptr::from_ref(self).cast_mut().cast(),
            )
        };
        let source = CFMachPort::new_run_loop_source(None, port.as_deref(), 0);
        let (Some(port), Some(source), Some(here)) = (port, source, CFRunLoop::current()) else {
            return;
        };
        // The first look at the windows takes several times longer than the rest.
        let _ = autoreleasepool(|_| falls_on(CGPoint::new(0.0, 0.0), 0));
        let mode = unsafe { kCFRunLoopDefaultMode };
        here.add_source(Some(&source), mode);
        let port = self.port.get_or_init(|| port);
        if up.send(Turning(here)).is_ok() {
            while !stop.load(Ordering::Acquire) && may_hold_the_mouse() {
                CFRunLoop::run_in_mode(mode, CHECKS_EVERY_SECONDS, false);
            }
        }
        CGEvent::tap_enable(port, false);
        port.invalidate();
        self.press.borrow_mut().let_go();
        if let Some(kept) = self.kept.take() {
            CGEvent::post(CGEventTapLocation::SessionEventTap, Some(&kept));
        }
    }

    /// Whether the app never hears of this event.
    fn keeps(&self, stream: CGEventTapProxy, kind: CGEventType, event: &CGEvent) -> bool {
        if matches!(
            kind,
            CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput
        ) {
            self.back_on();
            return false;
        }
        if kind == CGEventType::LeftMouseUp
            && let Some(here) = CFRunLoop::current()
        {
            here.stop();
        }
        let field = |field| CGEvent::integer_value_field(Some(event), field);
        if !by_a_person(
            field(CGEventField::EventSourceUnixProcessID),
            field(CGEventField::EventSourceUserData),
        ) {
            return false;
        }
        match kind {
            CGEventType::LeftMouseDown => self.pressed(event),
            CGEventType::LeftMouseDragged => self.dragged(stream, event),
            CGEventType::LeftMouseUp => self.released(),
            _ => false,
        }
    }

    /// macOS takes a tap off once it was slow, and the release of what it kept went by.
    fn back_on(&self) {
        self.press.borrow_mut().let_go();
        self.kept.take();
        if let Some(port) = self.port.get().filter(|_| may_hold_the_mouse()) {
            CGEvent::tap_enable(port, true);
        }
    }

    fn pressed(&self, event: &CGEvent) -> bool {
        let began = Instant::now();
        self.press.borrow_mut().let_go();
        self.kept.take();
        let modifiers = CGEventFlags::MaskControl
            | CGEventFlags::MaskShift
            | CGEventFlags::MaskAlternate
            | CGEventFlags::MaskCommand;
        if CGEvent::flags(Some(event)).intersects(modifiers) {
            return false;
        }
        // An event goes to the active app even when it falls on the window of another, which only
        // comes to the front.
        let front =
            CGEvent::integer_value_field(Some(event), CGEventField::EventTargetUnixProcessID);
        let Ok(front) = i32::try_from(front) else {
            return false;
        };
        let Some(bundle_id) = bundle_of(front) else {
            return false;
        };
        let Some(app) = app_for(&self.watched, &bundle_id) else {
            return false;
        };
        let at = CGEvent::location(Some(event));
        if self.patience.borrow().is_out(&bundle_id) || !falls_on(at, front) {
            return false;
        }
        let Some(answer) = self.link_under(at, front, app, began) else {
            self.ran_late(app, &bundle_id);
            return false;
        };
        self.patience.borrow_mut().answered(&bundle_id);
        let (Some(url), Some(kept)) = (answer, CGEvent::new_copy(Some(event))) else {
            return false;
        };
        self.press
            .borrow_mut()
            .hold(whole(at), SLACK, url, bundle_id);
        self.kept.replace(Some(kept));
        true
    }

    /// Once it proves to be a drag, the app gets the press it was not told of and then this.
    fn dragged(&self, stream: CGEventTapProxy, event: &CGEvent) -> bool {
        let to = whole(CGEvent::location(Some(event)));
        let began = self.press.borrow_mut().dragged_to(to);
        if began.is_none() {
            return self.press.borrow().is_held();
        }
        if let Some(kept) = self.kept.take() {
            unsafe { CGEvent::tap_post_event(stream, Some(&kept)) };
        }
        false
    }

    fn released(&self) -> bool {
        self.kept.take();
        let released = self
            .press
            .borrow_mut()
            .released(Instant::now(), self.double);
        match released {
            Released::NotOurs => false,
            Released::SecondOfADouble => true,
            Released::Opens { url, program } => {
                (self.heard)(Heard::Link {
                    url,
                    bundle_id: program,
                });
                true
            }
        }
    }

    /// The outer `None` is no answer in time; the inner one, no link there.
    #[allow(clippy::option_option)]
    fn link_under(
        &self,
        at: CGPoint,
        process: i32,
        app: &App,
        asked: Instant,
    ) -> Option<Option<String>> {
        while self.answers.try_recv().is_ok() {}
        let id = self.clicks.get().wrapping_add(1);
        self.clicks.set(id);
        let ask = Ask::Click {
            id,
            at,
            process,
            app: app.clone(),
            asked,
        };
        self.ask.send(ask).ok()?;
        loop {
            let left = PATIENCE.saturating_sub(asked.elapsed());
            let (of, link) = self.answers.recv_timeout(left).ok()?;
            if of == id {
                return Some(link);
            }
        }
    }

    fn ran_late(&self, app: &App, bundle_id: &str) {
        if self.patience.borrow_mut().late(bundle_id, Instant::now()) {
            (self.heard)(Heard::LetGo { app: app.clone() });
        }
    }
}

fn bundle_of(process: i32) -> Option<String> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(process)?;
    Some(app.bundleIdentifier()?.to_string())
}

/// Whether a press there goes to a window of that process, and not to close a menu it has open.
fn falls_on(at: CGPoint, process: i32) -> bool {
    let Ok(window) = u32::try_from(window_at(at)) else {
        return false;
    };
    let up = CGWindowListCopyWindowInfo(
        CGWindowListOption::OptionOnScreenAboveWindow | CGWindowListOption::OptionIncludingWindow,
        window,
    );
    let Some(up) = up else {
        return false;
    };
    // SAFETY: each window is told as a dictionary whose keys are strings.
    let up = unsafe { CFRetained::cast_unchecked::<CFArray<CFDictionary<CFString, CFNumber>>>(up) };
    let (number, owner, layer) = unsafe { (kCGWindowNumber, kCGWindowOwnerPID, kCGWindowLayer) };
    let mut falls = false;
    for one in up.iter() {
        let says = |key: &CFString| one.get(key).and_then(|value| value.as_i64());
        if says(owner) != Some(i64::from(process)) {
            continue;
        }
        if says(layer) == i64::try_from(NSPopUpMenuWindowLevel).ok() {
            return false;
        }
        falls |= says(number) == Some(i64::from(window));
    }
    falls
}

/// The window a press there would reach, of whichever app; none below 1.
fn window_at(at: CGPoint) -> NSInteger {
    let tall = CGDisplayBounds(CGMainDisplayID()).size.height;
    let at = NSPoint::new(at.x, tall - at.y);
    // SAFETY: the window server answers, and no window of ours is touched: the main thread, which
    // the binding asks for, is the one that must not keep the mouse waiting.
    unsafe {
        msg_send![NSWindow::class(), windowNumberAtPoint: at, belowWindowWithWindowNumber: 0 as NSInteger]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_MARK: i64 = 0x5445_5354;

    #[test]
    fn a_click_of_the_mouse_is_by_a_person_whatever_its_mark() {
        for mark in [0, 1, TEST_MARK, -1] {
            assert!(by_a_person(0, mark), "{mark}");
        }
    }

    #[test]
    fn a_click_a_program_sends_is_not_by_a_person() {
        for (process, mark) in [(1, 0), (512, 1), (-1, 0), (512, TEST_MARK + 1)] {
            assert!(!by_a_person(process, mark), "{process} {mark}");
        }
    }

    #[test]
    fn the_mark_of_the_tests_stands_for_a_person_only_in_their_build() {
        assert_eq!(by_a_person(512, TEST_MARK), cfg!(feature = "e2e-seam"));
    }

    #[test]
    fn a_point_is_taken_to_the_nearest_whole_one() {
        let cases = [
            ((0.0, 0.0), (0, 0)),
            ((10.4, 20.6), (10, 21)),
            ((10.5, 20.5), (11, 21)),
            ((-10.4, -20.6), (-10, -21)),
            ((-1920.5, 1079.9), (-1921, 1080)),
        ];
        for ((x, y), expected) in cases {
            assert_eq!(whole(CGPoint::new(x, y)), expected, "{x} {y}");
        }
    }

    #[test]
    fn nothing_is_caught_with_no_app_to_watch() {
        assert!(catch(Watched::default(), |_| {}).is_none());
    }
}
