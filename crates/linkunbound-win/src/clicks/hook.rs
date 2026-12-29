//! The mouse hook, the windows it stands for and the question it asks about a link. The mouse of
//! the whole session waits on the hook's thread, so nothing there may block or panic.
#![allow(unsafe_code)]

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use linkunbound_core::intercept::{
    App, Down, Patience, Point, Press, Released, Running, Watched, belongs_to_terminal,
    interface_of, is_terminal, terminal_is_on_a_link,
};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThread, GetCurrentThreadId,
    SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, HWINEVENTHOOK, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationElement,
    IUIAutomationTreeWalker, NotifyWinEvent, SetWinEventHook, TreeScope_Descendants,
    UIA_BoundingRectanglePropertyId, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID,
    UIA_ClassNamePropertyId, UIA_ControlTypePropertyId, UIA_CustomControlTypeId,
    UIA_DocumentControlTypeId, UIA_EditControlTypeId, UIA_FrameworkIdPropertyId,
    UIA_GroupControlTypeId, UIA_HyperlinkControlTypeId, UIA_ListControlTypeId,
    UIA_ListItemControlTypeId, UIA_PaneControlTypeId, UIA_ProcessIdPropertyId,
    UIA_TableControlTypeId, UIA_ValueIsReadOnlyPropertyId, UIA_ValueValuePropertyId,
    UIA_WindowControlTypeId, UnhookWinEvent,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetSystemMetricsForDpi,
    SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetDoubleClickTime, INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS,
    MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN,
    VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSORINFO, CallNextHookEx, DispatchMessageW, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_FOREGROUND, EnumChildWindows, EnumWindows, GA_ROOT,
    GUI_INMENUMODE, GUI_POPUPMENUMODE, GUI_SYSTEMMENUMODE, GUITHREADINFO, GW_OWNER, GWL_EXSTYLE,
    GetAncestor, GetClassNameW, GetClientRect, GetCursorInfo, GetForegroundWindow,
    GetGUIThreadInfo, GetMessageW, GetShellWindow, GetSystemMetrics, GetWindow, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowThreadProcessId, HC_ACTION, HHOOK, IDC_HAND, IsHungAppWindow,
    IsIconic, IsWindowVisible, LLMHF_INJECTED, LoadCursorW, MSG, MSLLHOOKSTRUCT, OBJID_WINDOW,
    PM_NOREMOVE, PeekMessageW, PostMessageW, PostThreadMessageW, SM_CXDRAG, SM_CXVIRTUALSCREEN,
    SM_CYDRAG, SM_CYVIRTUALSCREEN, SM_SWAPBUTTON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_QUIT, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WindowFromPoint,
};
use windows::core::{BOOL, BSTR};

use super::Heard;
use crate::native::{image_path, integrity_of, known};
use crate::package_of;

/// How long a click may wait to learn whether it fell on a link.
const PATIENCE: Duration = Duration::from_millis(40);
/// Chromium answers at once with the last thing it found if the point is inside it, and only then
/// looks for the right one: asked again within this long, it has it.
const SETTLES_WITHIN: Duration = Duration::from_millis(8);
/// The page as a whole, or a block of it, is what that old answer tends to be.
const A_BLOCK_SETTLES_WITHIN: Duration = Duration::from_millis(24);
/// A frozen app would otherwise keep the thread that asks for many seconds.
const ASKING_GIVES_UP_MS: u32 = 500;
const DEEPEST: usize = 80;
/// The page of an app is a few steps from its window; past this many it has none of its own.
const NEAREST: usize = 400;
/// A window comes up before its page does, and the first page it shows may not be the one that
/// stays: it is asked several times, further and further apart.
const WAKES: u32 = 7;
const FIRST_WAKE_AGAIN: Duration = Duration::from_millis(300);

/// Everything is let go of when this is dropped: the hook, the watch on windows and both threads.
pub struct Catching {
    thread: u32,
    running: Option<JoinHandle<()>>,
}

impl Drop for Catching {
    fn drop(&mut self) {
        let told = unsafe { PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(running) = self.running.take().filter(|_| told.is_ok()) {
            let _ = running.join();
        }
    }
}

/// With no app to watch nothing starts: no hook and no thread.
#[must_use]
pub fn catch(watched: Watched, heard: impl Fn(Heard) + Send + 'static) -> Option<Catching> {
    if watched.is_empty() {
        return None;
    }
    let (up, came_up) = channel();
    let running = std::thread::Builder::new()
        .name("clicks".to_owned())
        .spawn(move || listen(watched, Box::new(heard), &up))
        .ok()?;
    let thread = came_up.recv().ok()?;
    Some(Catching {
        thread,
        running: Some(running),
    })
}

enum Ask {
    Wake(isize),
    Click(Click),
}

#[derive(Clone, Copy)]
struct Click {
    id: u32,
    at: Point,
    window: isize,
    process: u32,
    /// The pointer says it is over something to click.
    is_hand: bool,
    asked: Instant,
}

/// The page a link belongs to, whether it is the one its window is made of, and what the link is.
struct Link {
    page: String,
    is_main: bool,
    goes: Goes,
}

enum Goes {
    To(String),
    /// Where only the terminal that painted it knows.
    WhereATerminalSays,
}

struct Under {
    window: HWND,
    process: u32,
    program: String,
    app: App,
}

struct Hook {
    watched: Watched,
    heard: Box<dyn Fn(Heard)>,
    ask: SyncSender<Ask>,
    answers: Receiver<(u32, Option<Link>)>,
    press: RefCell<Press>,
    /// The window the press held is for.
    pressed_on: Cell<isize>,
    patience: RefCell<Patience>,
    /// The windows already asked to have their page ready.
    told: RefCell<HashSet<isize>>,
    mouse: Cell<Option<HHOOK>>,
    clicks: Cell<u32>,
    own_level: Option<u32>,
}

thread_local! {
    static HERE: RefCell<Option<Rc<Hook>>> = const { RefCell::new(None) };
}

fn here() -> Option<Rc<Hook>> {
    HERE.with(|here| here.try_borrow().ok().and_then(|hook| hook.clone()))
}

fn listen(watched: Watched, heard: Box<dyn Fn(Heard)>, up: &Sender<u32>) {
    let mut message = MSG::default();
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        // Makes the queue the goodbye is posted to.
        let _ = PeekMessageW(&raw mut message, None, 0, 0, PM_NOREMOVE);
    }
    let (ask, asked) = sync_channel(4);
    let (answer, answers) = channel();
    let looking = std::thread::Builder::new()
        .name("links".to_owned())
        .spawn(move || look_for_links(&asked, &answer));
    if looking.is_err() {
        return;
    }
    let hook = Rc::new(Hook {
        watched,
        heard,
        ask,
        answers,
        press: RefCell::default(),
        pressed_on: Cell::new(0),
        patience: RefCell::default(),
        told: RefCell::default(),
        mouse: Cell::new(None),
        clicks: Cell::new(0),
        own_level: integrity_of(unsafe { GetCurrentProcess() }),
    });
    HERE.set(Some(Rc::clone(&hook)));
    let _ = up.send(unsafe { GetCurrentThreadId() });

    let told_of = |event, by| {
        let skipping_ours = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        unsafe { SetWinEventHook(event, event, None, by, 0, 0, skipping_ours) }
    };
    let fronts = told_of(EVENT_SYSTEM_FOREGROUND, Some(another_in_front));
    let desktops = told_of(EVENT_SYSTEM_DESKTOPSWITCH, Some(another_desktop));
    hook.stand_where_needed();
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {
        unsafe { DispatchMessageW(&raw const message) };
    }
    for watching in [fronts, desktops] {
        let _ = unsafe { UnhookWinEvent(watching) };
    }
    hook.off_the_mouse();
    HERE.set(None);
}

unsafe extern "system" fn another_in_front(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if let Some(hook) = here() {
        hook.stand_where_needed();
    }
}

/// The lock screen or an elevation prompt took the mouse: the button may come up where it is not
/// heard, and a press still held would later turn into a drag nobody is making.
unsafe extern "system" fn another_desktop(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if let Some(hook) = here() {
        hook.press.borrow_mut().let_go();
    }
}

unsafe extern "system" fn mouse(code: i32, what: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION.cast_signed()
        && let Some(hook) = here()
    {
        // SAFETY: with HC_ACTION Windows hands a MSLLHOOKSTRUCT that lives through the call.
        let event = unsafe { &*(data.0 as *const MSLLHOOKSTRUCT) };
        if hook.keeps(what.0 as u32, event) {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, what, data) }
}

/// The mark the end-to-end tests put on a click of theirs, which stands for a person's.
#[cfg(feature = "e2e-seam")]
const PLAYED: Option<usize> = Some(0x5445_5354);
#[cfg(not(feature = "e2e-seam"))]
const PLAYED: Option<usize> = None;

/// A finger or a pen reaches the app as itself first, and as a mouse only after.
fn is_touch(extra: usize) -> bool {
    extra & 0xFFFF_FF00 == 0xFF51_5700
}

fn by_a_person(flags: u32, extra: usize) -> bool {
    PLAYED == Some(extra) || (flags & LLMHF_INJECTED == 0 && !is_touch(extra))
}

/// A press just inside the time may read as just outside it: the clock of the mouse moves in steps.
fn double_click_time() -> u32 {
    const STEP_MS: u32 = 16;
    unsafe { GetDoubleClickTime() }.saturating_add(STEP_MS)
}

fn a_modifier_is_down() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
        .iter()
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// The next click closes it, and must reach the app that holds it open. What draws its own menus,
/// as Chromium does, holds the mouse while they are up.
fn a_menu_is_open() -> bool {
    let mut front = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    let menus = GUI_INMENUMODE | GUI_POPUPMENUMODE | GUI_SYSTEMMENUMODE;
    unsafe { GetGUIThreadInfo(0, &raw mut front) }.is_ok()
        && ((front.flags & menus).0 != 0 || !front.hwndCapture.is_invalid())
}

/// What a terminal paints has no other sign of being a link.
fn the_pointer_is_a_hand() -> bool {
    let mut pointer = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetCursorInfo(&raw mut pointer).is_ok()
            && LoadCursorW(None, IDC_HAND).is_ok_and(|hand| hand == pointer.hCursor)
    }
}

fn class_of(window: HWND) -> String {
    let mut name = [0u16; 256];
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0).min(name.len())])
}

extern "system" fn gather(window: HWND, into: LPARAM) -> BOOL {
    // SAFETY: whoever asks passes its own vector and waits for the last call.
    unsafe { &mut *(into.0 as *mut Vec<HWND>) }.push(window);
    true.into()
}

fn is_shown(window: HWND) -> bool {
    unsafe { IsWindowVisible(window) }.as_bool()
}

fn every_window() -> Vec<HWND> {
    let mut found: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(gather), LPARAM(&raw mut found as isize)) };
    found
}

fn open_windows() -> Vec<HWND> {
    let mut found = every_window();
    found.retain(|window| is_shown(*window));
    found
}

fn process_of(window: HWND) -> u32 {
    let mut process = 0u32;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    process
}

/// A window a person would call an app's.
pub(super) struct AppWindow {
    window: isize,
    process: u32,
    pub program: String,
    pub is_minimised: bool,
    /// How much of the screen its inside takes.
    pub size: i64,
    /// It runs with more rights than TaBear, or does not say.
    pub is_above: bool,
}

/// Minimised ones too. The desktop and the frames Windows draws for its own apps are none.
pub(super) fn app_windows() -> Vec<AppWindow> {
    let own_level = integrity_of(unsafe { GetCurrentProcess() });
    let mut shell = 0u32;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&raw mut shell)) };
    open_windows()
        .into_iter()
        .filter(|window| is_an_app(*window))
        .filter_map(|window| {
            let mut process = 0u32;
            unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
            let handle = known(process).filter(|_| process != shell)?;
            let level = integrity_of(*handle);
            Some(AppWindow {
                window: window.0 as isize,
                process,
                program: image_path(*handle)?,
                is_minimised: unsafe { IsIconic(window) }.as_bool(),
                size: client_area(window).map_or(0, |area| {
                    i64::from(area.right - area.left) * i64::from(area.bottom - area.top)
                }),
                is_above: level.is_none() || level > own_level,
            })
        })
        .collect()
}

fn is_an_app(window: HWND) -> bool {
    let is_owned = unsafe { GetWindow(window, GW_OWNER) }.is_ok_and(|by| !by.is_invalid());
    style_of(window) & WS_EX_TOOLWINDOW.0 == 0
        && !is_owned
        && unsafe { GetWindowTextLengthW(window) } > 0
        && !["ApplicationFrameWindow", "Windows.UI.Core.CoreWindow"]
            .contains(&class_of(window).as_str())
}

/// Where the main page of a window is served from. A page is only built once somebody asks for
/// it, so it is looked for again until it is found or the time is over.
pub(super) fn origin_in(window: &AppWindow, within: Duration) -> Option<String> {
    let until = Instant::now() + within;
    with_eyes(|eyes| {
        loop {
            let found = eyes.main_origin(window, until);
            if found.is_some() || Instant::now() + FIRST_WAKE_AGAIN >= until {
                return found;
            }
            std::thread::sleep(FIRST_WAKE_AGAIN);
        }
    })?
}

/// Chromium puts a page to sleep, with no tree to read, once other windows cover it whole. One
/// that lets the mouse through does not count, so while this is held those of TaBear are marked
/// so: nothing moves, they look the same, and without layers they still take every click.
pub(super) struct OutOfTheWay(Vec<HWND>);

impl OutOfTheWay {
    pub(super) fn ours() -> Self {
        let us = unsafe { GetCurrentProcessId() };
        Self::of(
            open_windows()
                .into_iter()
                .filter(|window| process_of(*window) == us),
        )
    }

    fn of(windows: impl Iterator<Item = HWND>) -> Self {
        let marked = windows
            .filter(|window| style_of(*window) & WS_EX_TRANSPARENT.0 == 0)
            .collect();
        let held = Self(marked);
        held.mark(|style| style | WS_EX_TRANSPARENT.0);
        held
    }

    /// Chromium looks again only when it hears of a window, and stops listening to one that no
    /// longer covers anything: told after every mark, not after each.
    fn mark(&self, with: impl Fn(u32) -> u32) {
        for window in &self.0 {
            let style = with(style_of(*window));
            unsafe { SetWindowLongPtrW(*window, GWL_EXSTYLE, style as isize) };
        }
        for window in &self.0 {
            unsafe { NotifyWinEvent(EVENT_OBJECT_LOCATIONCHANGE, *window, OBJID_WINDOW.0, 0) };
        }
    }
}

impl Drop for OutOfTheWay {
    fn drop(&mut self) {
        self.mark(|style| style & !WS_EX_TRANSPARENT.0);
    }
}

fn style_of(window: HWND) -> u32 {
    unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 }
}

/// Whether its page is asleep: Chromium takes it out of the window nobody can see and leaves it in
/// one it never shows.
pub(super) fn is_out_of_sight(window: &AppWindow) -> bool {
    !has_a_page(HWND(window.window as *mut _))
        && every_window()
            .into_iter()
            .filter(|one| process_of(*one) == window.process && !is_shown(*one))
            .any(has_a_page)
}

fn has_a_page(window: HWND) -> bool {
    let mut within: Vec<HWND> = Vec::new();
    let into = LPARAM(&raw mut within as isize);
    let _ = unsafe { EnumChildWindows(Some(window), Some(gather), into) };
    within
        .into_iter()
        .any(|one| class_of(one) == "Chrome_RenderWidgetHostHWND")
}

impl Hook {
    /// Whether the app never hears of this event.
    fn keeps(&self, what: u32, event: &MSLLHOOKSTRUCT) -> bool {
        if what == WM_MOUSEMOVE && !self.press.borrow().is_held() {
            return false;
        }
        if !by_a_person(event.flags, event.dwExtraInfo) {
            return false;
        }
        let at = (event.pt.x, event.pt.y);
        match what {
            WM_LBUTTONDOWN => self.pressed(Down {
                at,
                when: event.time,
            }),
            WM_MOUSEMOVE => self.moved(at),
            WM_LBUTTONUP => self.released(),
            _ => false,
        }
    }

    fn pressed(&self, down: Down) -> bool {
        let began = Instant::now();
        self.press.borrow_mut().let_go();
        if a_modifier_is_down() || a_menu_is_open() {
            return false;
        }
        if self
            .press
            .borrow_mut()
            .holds_a_second(down, double_click_time())
        {
            return true;
        }
        let at = down.at;
        let point = POINT { x: at.0, y: at.1 };
        let window = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
        let Some(under) = self.app_of(window) else {
            return false;
        };
        if unsafe { IsHungAppWindow(under.window) }.as_bool() {
            return false;
        }
        let Some(answer) = self.link_under(at, &under, began) else {
            self.ran_late(&under.app);
            return false;
        };
        self.patience.borrow_mut().answered(&under.app.origin().key);
        let Some(link) = answer else {
            return false;
        };
        let app = &under.app;
        let url = match &link.goes {
            Goes::To(url) if link.is_main => app.catches_in_main(&link.page, url),
            Goes::To(url) => app.catches(&link.page, url),
            Goes::WhereATerminalSays => None,
        };
        let is_handed_over = matches!(link.goes, Goes::WhereATerminalSays)
            && app.hands_over(&link.page, link.is_main);
        if url.is_none() && !is_handed_over {
            return false;
        }
        let dpi = unsafe { GetDpiForWindow(under.window) };
        let slack = unsafe {
            (
                GetSystemMetricsForDpi(SM_CXDRAG, dpi),
                GetSystemMetricsForDpi(SM_CYDRAG, dpi),
            )
        };
        self.pressed_on.set(under.window.0 as isize);
        let mut press = self.press.borrow_mut();
        match url {
            Some(url) => press.hold(down, slack, url, under.program),
            None => press.hold_in_terminal(down, slack),
        }
        true
    }

    fn moved(&self, to: Point) -> bool {
        // Out of the borrow before anything is sent: `SendInput` comes back through this hook.
        let began = self.press.borrow_mut().dragged_to(to);
        began.is_some_and(|from| {
            give_back(from, Some(to));
            true
        })
    }

    fn released(&self) -> bool {
        let released = self.press.borrow_mut().released(double_click_time());
        match released {
            Released::NotOurs => false,
            Released::SecondOfADouble => true,
            Released::Opens { url, program } => {
                (self.heard)(Heard::Link { url, program });
                true
            }
            Released::HandsOver { at } => {
                hand_over(at, HWND(self.pressed_on.get() as *mut _));
                true
            }
        }
    }

    /// The outer `None` is no answer in time; the inner one, no link there.
    #[allow(clippy::option_option)]
    fn link_under(&self, at: Point, under: &Under, asked: Instant) -> Option<Option<Link>> {
        while self.answers.try_recv().is_ok() {}
        let id = self.clicks.get().wrapping_add(1);
        self.clicks.set(id);
        let ask = Ask::Click(Click {
            id,
            at,
            window: under.window.0 as isize,
            process: under.process,
            is_hand: the_pointer_is_a_hand(),
            asked,
        });
        self.ask.try_send(ask).ok()?;
        loop {
            let left = PATIENCE.saturating_sub(asked.elapsed());
            let (of, link) = self.answers.recv_timeout(left).ok()?;
            if of == id {
                return Some(link);
            }
        }
    }

    fn ran_late(&self, app: &App) {
        if self
            .patience
            .borrow_mut()
            .late(&app.origin().key, Instant::now())
        {
            (self.heard)(Heard::LetGo { app: app.clone() });
        }
    }

    /// Only an app turned on, still answering, and not above us: a click cannot be given back to one
    /// that runs as administrator.
    fn app_of(&self, window: HWND) -> Option<Under> {
        let mut process = 0u32;
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
        let handle = known(process)?;
        let program = image_path(*handle)?;
        let app = self.watched.app_for(&Running::Windows {
            program: &program,
            package_family: package_of(&program).as_deref(),
            window_class: &class_of(window),
        })?;
        if self.patience.borrow().is_out(&app.origin().key)
            || integrity_of(*handle)? > self.own_level?
        {
            return None;
        }
        Some(Under {
            window,
            process,
            app: app.clone(),
            program,
        })
    }

    /// On the mouse only while an app turned on has a window open: a hook that waited for the app to
    /// come to the front would miss the very click that brings it there.
    fn stand_where_needed(&self) {
        let open: HashSet<isize> = open_windows()
            .into_iter()
            .filter(|window| !unsafe { IsIconic(*window) }.as_bool())
            .filter(|window| self.app_of(*window).is_some())
            .map(|window| window.0 as isize)
            .collect();
        if !open.contains(&self.pressed_on.get()) {
            // Its window is gone: given back, the press would fall on whatever was under it.
            self.press.borrow_mut().let_go();
        }
        if open.is_empty() {
            self.off_the_mouse();
        } else if !self.press.borrow().is_held() {
            // Anew each time: Windows takes a hook away without a word once it was slow.
            self.off_the_mouse();
            let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), None, 0) };
            self.mouse.set(hook.ok());
        }
        let told: HashSet<isize> = open
            .into_iter()
            .filter(|window| {
                self.told.borrow().contains(window) || self.ask.try_send(Ask::Wake(*window)).is_ok()
            })
            .collect();
        self.told.replace(told);
    }

    fn off_the_mouse(&self) {
        let began = self.press.borrow_mut().let_go();
        if let Some(from) = began {
            give_back(from, None);
        }
        if let Some(hook) = self.mouse.take() {
            let _ = unsafe { UnhookWindowsHookEx(hook) };
        }
    }
}

/// Windows lets a window forward only for whoever had the last input, and the click swallowed was
/// nobody's: a mouse event with nothing in it makes this process the last.
pub fn answer_for_the_click() {
    let nothing = INPUT {
        r#type: INPUT_MOUSE,
        ..Default::default()
    };
    unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
}

/// A point of the desktop on the 0 to 65535 scale `SendInput` reads, across every screen.
fn on_the_scale(at: i32, start: i32, length: i32) -> i32 {
    let length = i64::from(length.max(1));
    let place = (i64::from(at) - i64::from(start)) * 65_536 + 32_768;
    i32::try_from(place / length).unwrap_or(0)
}

/// The press the app was not told of, and where the pointer is by now. In one go, so nothing the
/// person does lands in between.
fn give_back(from: Point, to: Option<Point>) {
    let (left, top, width, height, swapped) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
            GetSystemMetrics(SM_SWAPBUTTON) != 0,
        )
    };
    let event = |at: Point, flags: MOUSE_EVENT_FLAGS| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: on_the_scale(at.0, left, width),
                dy: on_the_scale(at.1, top, height),
                dwFlags: flags | MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                ..Default::default()
            },
        },
    };
    // What is sent names the button of the mouse; what was heard, the one the person chose as main.
    let main = if swapped {
        MOUSEEVENTF_RIGHTDOWN
    } else {
        MOUSEEVENTF_LEFTDOWN
    };
    let mut events = vec![event(from, main)];
    events.extend(to.map(|to| event(to, MOUSE_EVENT_FLAGS(0))));
    unsafe { SendInput(&events, size_of::<INPUT>() as i32) };
}

/// What a mouse message says is held down.
const MK_LBUTTON: usize = 0x0001;
const MK_CONTROL: usize = 0x0008;

/// The click the app was not told of, as one with Ctrl. Told by a message and not by the keyboard:
/// no key goes down that could stay so, or reach another app.
fn hand_over(at: Point, within: HWND) {
    let point = POINT { x: at.0, y: at.1 };
    let window = unsafe { WindowFromPoint(point) };
    // Something else may have come up there while the button was down.
    if unsafe { GetAncestor(window, GA_ROOT) } != within {
        return;
    }
    let mut inside = point;
    if !unsafe { ScreenToClient(window, &raw mut inside) }.as_bool() {
        return;
    }
    // As the click would have done, and so that the link is known to come from this app.
    if unsafe { GetForegroundWindow() } != within {
        answer_for_the_click();
        let _ = unsafe { SetForegroundWindow(within) };
    }
    for (what, keys) in [
        (WM_LBUTTONDOWN, MK_CONTROL | MK_LBUTTON),
        (WM_LBUTTONUP, MK_CONTROL),
    ] {
        let _ = unsafe { PostMessageW(Some(window), what, WPARAM(keys), packed(inside)) };
    }
}

/// A point as a mouse message carries it: two halves of 16 bits, each with its sign.
fn packed(at: POINT) -> LPARAM {
    let half = |of: i32| of as u32 & 0xFFFF;
    LPARAM((half(at.y) << 16 | half(at.x)) as i32 as isize)
}

fn look_for_links(asked: &Receiver<Ask>, answer: &Sender<(u32, Option<Link>)>) {
    with_eyes(|eyes| answer_until_done(eyes, asked, answer));
}

/// On a thread of its own: it joins the process apartment, and measures in real pixels.
fn with_eyes<T>(look: impl FnOnce(&Eyes) -> T) -> Option<T> {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
    }
    let seen = Eyes::open().ok().map(|eyes| look(&eyes));
    unsafe { CoUninitialize() };
    seen
}

/// A window whose page may still be to come, and when it is asked again.
struct Asleep {
    window: isize,
    tries: u32,
    next: Instant,
}

impl Asleep {
    fn new(window: isize) -> Self {
        Self {
            window,
            tries: 0,
            next: Instant::now(),
        }
    }

    /// Each wait doubles the one before.
    fn again(self, now: Instant) -> Option<Self> {
        let tries = self.tries + 1;
        (tries < WAKES).then(|| Self {
            tries,
            next: now + FIRST_WAKE_AGAIN * 2u32.pow(self.tries),
            ..self
        })
    }
}

fn answer_until_done(eyes: &Eyes, asked: &Receiver<Ask>, answer: &Sender<(u32, Option<Link>)>) {
    let mut asleep: Vec<Asleep> = Vec::new();
    loop {
        let next = asleep.iter().map(|one| one.next).min();
        let ask = match next {
            Some(at) => asked.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match ask {
            Ok(Ask::Wake(window)) => {
                asleep.retain(|one| one.window != window);
                asleep.push(Asleep::new(window));
            }
            Ok(Ask::Click(click)) => {
                let late = click.asked.elapsed() >= PATIENCE;
                if !late && answer.send((click.id, eyes.link_at(&click))).is_err() {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                let (due, later) = asleep.into_iter().partition(|one| one.next <= now);
                asleep = later;
                let due: Vec<Asleep> = due;
                asleep.extend(due.into_iter().filter_map(|one| {
                    eyes.wake(HWND(one.window as *mut _));
                    one.again(now)
                }));
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

struct Eyes {
    asks: IUIAutomation2,
    looks: IUIAutomationCacheRequest,
    tree: IUIAutomationTreeWalker,
    /// Goes from one page to the one that holds it in a single question. Step by step, from a
    /// terminal as deep as they are, takes longer than a click may wait.
    pages: IUIAutomationTreeWalker,
    /// What an element is and whose, never what it holds: it may be text being written.
    reads: IUIAutomationCacheRequest,
}

impl Eyes {
    fn open() -> windows::core::Result<Self> {
        unsafe {
            let asks: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            asks.SetAutoSetFocus(false)?;
            asks.SetConnectionTimeout(ASKING_GIVES_UP_MS)?;
            asks.SetTransactionTimeout(ASKING_GIVES_UP_MS)?;
            let looks = asks.CreateCacheRequest()?;
            looks.AddProperty(UIA_ControlTypePropertyId)?;
            looks.AddProperty(UIA_BoundingRectanglePropertyId)?;
            looks.AddProperty(UIA_ClassNamePropertyId)?;
            let reads = asks.CreateCacheRequest()?;
            reads.AddProperty(UIA_ControlTypePropertyId)?;
            reads.AddProperty(UIA_ProcessIdPropertyId)?;
            reads.AddProperty(UIA_FrameworkIdPropertyId)?;
            reads.AddProperty(UIA_ClassNamePropertyId)?;
            let tree = asks.RawViewWalker()?;
            let kind = VARIANT::from(UIA_DocumentControlTypeId.0);
            let page = asks.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)?;
            let pages = asks.CreateTreeWalker(&page)?;
            Ok(Self {
                asks,
                looks,
                tree,
                pages,
                reads,
            })
        }
    }

    /// Chromium builds the tree of a page only once somebody asks for it, too late for the click
    /// that asks first. Looks for a page and reads nothing of it.
    fn wake(&self, window: HWND) {
        let kind = VARIANT::from(UIA_DocumentControlTypeId.0);
        let _ = unsafe {
            self.asks
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)
                .and_then(|page| {
                    self.asks
                        .ElementFromHandle(window)?
                        .FindFirst(TreeScope_Descendants, &page)
                })
        };
    }

    /// What is at the point, once the answer has had time to be the right one.
    fn settled_at(&self, at: Point, is_hand: bool) -> Option<IUIAutomationElement> {
        let point = POINT { x: at.0, y: at.1 };
        let look = || {
            let found = unsafe { self.asks.ElementFromPointBuildCache(point, &self.looks) }.ok()?;
            let kind = unsafe { found.CachedControlType() }.ok()?;
            let bounds = unsafe { found.CachedBoundingRectangle() }.ok()?;
            Some((found, kind, bounds))
        };
        let began = Instant::now();
        let (first, kind, bounds) = look()?;
        // A hand over something the terminal does not own up to may be over a menu shown on top of it.
        let is_its_own = with_classes(&first, |classes| {
            terminal_is_on_a_link(classes) || (!is_hand && belongs_to_terminal(classes))
        });
        let settles = if is_a_block(kind) && !is_its_own {
            A_BLOCK_SETTLES_WITHIN
        } else {
            SETTLES_WITHIN
        };
        loop {
            std::thread::sleep(Duration::from_millis(1));
            let (found, kind_now, bounds_now) = look()?;
            if (kind_now, bounds_now) != (kind, bounds) || began.elapsed() >= settles {
                return Some(found);
            }
        }
    }

    fn link_at(&self, click: &Click) -> Option<Link> {
        let found = self.settled_at(click.at, click.is_hand)?;
        let mut here = unsafe { found.BuildUpdatedCache(&self.reads) }.ok()?;
        let mut url = None;
        // A button an app puts inside its terminal is no part of what the terminal paints.
        let mut is_painted = true;
        for _ in 0..DEEPEST {
            // Something of another app may lie over the point without taking the click.
            if unsafe { here.CachedProcessId() }.ok()?.cast_unsigned() != click.process {
                return None;
            }
            let kind = unsafe { here.CachedControlType() }.ok()?;
            if kind == UIA_EditControlTypeId {
                return None;
            }
            if kind == UIA_HyperlinkControlTypeId && url.is_none() {
                url = Some(address_of_link(&here)?);
            }
            if url.is_none() {
                if kind == UIA_ButtonControlTypeId {
                    is_painted = false;
                }
                if let Some(is_terminal) = with_classes(&here, is_terminal) {
                    return (is_terminal && is_painted && click.is_hand)
                        .then(|| self.link_in_terminal(&here, click))?;
                }
            }
            // Without a link below, whose page it is does not matter.
            if kind == UIA_DocumentControlTypeId && url.is_none() {
                return None;
            }
            if let Some(page) = address_of_page(&here) {
                return url.map(|url| Link {
                    is_main: self.is_main(&here, click),
                    page,
                    goes: Goes::To(url),
                });
            }
            if click.asked.elapsed() >= PATIENCE {
                return None;
            }
            here = unsafe { self.tree.GetParentElementBuildCache(&here, &self.reads) }.ok()?;
        }
        None
    }

    fn link_in_terminal(&self, terminal: &IUIAutomationElement, click: &Click) -> Option<Link> {
        let (holds, page) = self.page_above(terminal, click)?;
        let is_main = covers(&holds, HWND(click.window as *mut _))
            && !self.is_in_a_page(&holds, click)
            && click.asked.elapsed() < PATIENCE;
        Some(Link {
            page,
            is_main,
            goes: Goes::WhereATerminalSays,
        })
    }

    /// The nearest page with an address that holds this, and the address.
    fn page_above(
        &self,
        inside: &IUIAutomationElement,
        click: &Click,
    ) -> Option<(IUIAutomationElement, String)> {
        let mut here = inside.clone();
        while click.asked.elapsed() < PATIENCE {
            here = unsafe { self.pages.GetParentElementBuildCache(&here, &self.reads) }.ok()?;
            if unsafe { here.CachedProcessId() }.ok()?.cast_unsigned() != click.process {
                return None;
            }
            if let Some(address) = address_of_page(&here) {
                return Some((here, address));
            }
        }
        None
    }

    /// Whether another page holds this one. The first of a window hangs from the window itself, which
    /// spares walking up to the desktop.
    fn is_in_a_page(&self, page: &IUIAutomationElement, click: &Click) -> bool {
        let hangs_from_the_window =
            unsafe { self.tree.GetParentElementBuildCache(page, &self.reads) }
                .and_then(|up| unsafe { up.CachedFrameworkId() })
                .is_ok_and(|framework| framework == "Win32");
        !hangs_from_the_window && self.page_above(page, click).is_some()
    }

    /// From the window down to the first pages with an address, and not into them: of the app only
    /// where it is served from is taken.
    fn main_origin(&self, of: &AppWindow, until: Instant) -> Option<String> {
        let window = HWND(of.window as *mut _);
        let top = unsafe { self.asks.ElementFromHandleBuildCache(window, &self.reads) }.ok()?;
        let mut near = VecDeque::from([top]);
        for _ in 0..NEAREST {
            let here = near.pop_front().filter(|_| Instant::now() < until)?;
            if unsafe { here.CachedProcessId() }.ok()?.cast_unsigned() != of.process {
                continue;
            }
            if let Some(page) = address_of_page(&here) {
                match interface_of(&page).filter(|_| covers(&here, window)) {
                    Some(origin) => return Some(origin),
                    None => continue,
                }
            }
            let mut child =
                unsafe { self.tree.GetFirstChildElementBuildCache(&here, &self.reads) }.ok();
            while let Some(one) = child.filter(|_| near.len() < NEAREST) {
                child =
                    unsafe { self.tree.GetNextSiblingElementBuildCache(&one, &self.reads) }.ok();
                near.push_back(one);
            }
        }
        None
    }

    /// The one no other page holds and that fills the window, so that nothing the app shows inside
    /// itself passes for the app.
    fn is_main(&self, page: &IUIAutomationElement, click: &Click) -> bool {
        if !covers(page, HWND(click.window as *mut _)) {
            return false;
        }
        let mut here = page.clone();
        for _ in 0..DEEPEST {
            let up = unsafe { self.tree.GetParentElementBuildCache(&here, &self.reads) };
            let Ok(up) = up else { return true };
            let process = unsafe { up.CachedProcessId() }.unwrap_or(0);
            if process.cast_unsigned() != click.process {
                return true;
            }
            if address_of_page(&up).is_some() || click.asked.elapsed() >= PATIENCE {
                return false;
            }
            here = up;
        }
        false
    }
}

fn with_classes<T>(element: &IUIAutomationElement, told: impl Fn(&[&str]) -> T) -> T {
    let classes = unsafe { element.CachedClassName() }
        .unwrap_or_default()
        .to_string();
    told(&classes.split_whitespace().collect::<Vec<_>>())
}

fn covers(page: &IUIAutomationElement, window: HWND) -> bool {
    unsafe { page.CurrentBoundingRectangle() }
        .ok()
        .zip(client_area(window))
        .is_some_and(|(page, area)| fills(page, area, unsafe { GetDpiForWindow(window) }))
}

fn client_area(window: HWND) -> Option<RECT> {
    let mut area = RECT::default();
    let mut corner = POINT::default();
    unsafe { GetClientRect(window, &raw mut area) }.ok()?;
    unsafe { ClientToScreen(window, &raw mut corner) }
        .as_bool()
        .then(|| RECT {
            left: corner.x,
            top: corner.y,
            right: corner.x + area.right,
            bottom: corner.y + area.bottom,
        })
}

/// From side to side and down to the bottom, with room for no more than a title bar above.
fn fills(page: RECT, area: RECT, dpi: u32) -> bool {
    const TITLE_BAR: u32 = 40;
    const ROUNDING: i32 = 2;
    let title = i32::try_from(TITLE_BAR * dpi / 96).unwrap_or(0);
    page.left <= area.left + ROUNDING
        && page.right >= area.right - ROUNDING
        && page.bottom >= area.bottom - ROUNDING
        && page.top <= area.top + title + ROUNDING
}

fn is_a_block(kind: UIA_CONTROLTYPE_ID) -> bool {
    [
        UIA_CustomControlTypeId,
        UIA_DocumentControlTypeId,
        UIA_GroupControlTypeId,
        UIA_ListControlTypeId,
        UIA_ListItemControlTypeId,
        UIA_PaneControlTypeId,
        UIA_TableControlTypeId,
        UIA_WindowControlTypeId,
    ]
    .contains(&kind)
}

/// Asked only of a link or a page: anything else may hold what the person is writing.
fn value_of(element: &IUIAutomationElement) -> Option<String> {
    let value = unsafe { element.GetCurrentPropertyValue(UIA_ValueValuePropertyId) }.ok()?;
    let value = BSTR::try_from(&value).ok()?.to_string();
    (!value.is_empty()).then_some(value)
}

/// The value of a page is its address only in Chromium: in an editor it is the text itself.
fn address_of_page(element: &IUIAutomationElement) -> Option<String> {
    let is_a_page = unsafe { element.CachedControlType() }.ok()? == UIA_DocumentControlTypeId
        && unsafe { element.CachedFrameworkId() }.ok()? == "Chrome";
    is_a_page.then(|| value_of(element))?
}

/// Nothing for one inside text being written, where a click puts the caret: that one can be
/// changed, and any other is only to be read.
fn address_of_link(link: &IUIAutomationElement) -> Option<String> {
    let only_read = unsafe { link.GetCurrentPropertyValue(UIA_ValueIsReadOnlyPropertyId) }.ok()?;
    bool::try_from(&only_read).ok()?.then(|| value_of(link))?
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW, WS_CHILD,
        WS_POPUP,
    };
    use windows::core::{PCWSTR, w};

    use super::*;

    #[test]
    fn with_no_app_to_watch_nothing_starts() {
        assert!(catch(Watched::default(), |_| {}).is_none());
        assert!(here().is_none());
    }

    #[test]
    fn a_click_a_program_made_or_a_finger_did_is_left_alone() {
        assert!(by_a_person(0, 0));
        assert!(!by_a_person(LLMHF_INJECTED, 0));
        assert!(!by_a_person(LLMHF_INJECTED, 0x1234));
        for touch in [0xFF51_5700, 0xFF51_5780, 0xFF51_57FF] {
            assert!(!by_a_person(0, touch));
        }
        assert!(by_a_person(0, 0xFF51_5800));
    }

    #[test]
    fn a_window_is_asked_for_its_page_less_and_less_and_then_left() {
        let mut one = Some(Asleep::new(7));
        let (mut tries, mut waited) = (0, Duration::ZERO);
        let now = Instant::now();
        while let Some(asleep) = one {
            tries += 1;
            one = asleep.again(now);
            waited += one.as_ref().map_or(Duration::ZERO, |next| next.next - now);
        }
        assert_eq!(tries, WAKES);
        assert!(waited > Duration::from_secs(15) && waited < Duration::from_secs(30));
    }

    #[test]
    fn a_page_fills_its_window_with_or_without_a_title_bar_above_and_a_panel_does_not() {
        let rect = |left, top, right, bottom| RECT {
            left,
            top,
            right,
            bottom,
        };
        let area = rect(100, 100, 1100, 900);
        assert!(fills(area, area, 96));
        assert!(fills(rect(101, 101, 1099, 899), area, 96));
        assert!(fills(rect(100, 140, 1100, 900), area, 96));
        assert!(!fills(rect(100, 160, 1100, 900), area, 96));
        assert!(fills(rect(100, 160, 1100, 900), area, 144));
        for panel in [
            rect(700, 100, 1100, 900),
            rect(100, 100, 700, 900),
            rect(100, 100, 1100, 600),
            rect(100, 200, 1100, 900),
        ] {
            assert!(!fills(panel, area, 96));
        }
    }

    /// Never shown, so nobody sees it go by.
    fn a_window(class: PCWSTR, inside: Option<HWND>) -> HWND {
        let style = if inside.is_some() { WS_CHILD } else { WS_POPUP };
        unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                w!("tabear-test"),
                style,
                0,
                0,
                10,
                10,
                inside,
                None,
                None,
                None,
            )
        }
        .expect("a window")
    }

    #[test]
    fn a_window_is_out_of_the_way_only_while_that_is_held_and_one_that_already_was_is_left_so() {
        let (plain, already) = (a_window(w!("STATIC"), None), a_window(w!("STATIC"), None));
        let lets_through = |window| style_of(window) & WS_EX_TRANSPARENT.0 != 0;
        let before = style_of(plain);
        let with = style_of(already) | WS_EX_TRANSPARENT.0;
        unsafe { SetWindowLongPtrW(already, GWL_EXSTYLE, with as isize) };

        let held = OutOfTheWay::of([plain, already].into_iter());
        assert!(lets_through(plain) && lets_through(already));
        drop(held);

        assert_eq!(style_of(plain), before);
        assert!(lets_through(already));
        for window in [plain, already] {
            unsafe { DestroyWindow(window) }.expect("closed");
        }
    }

    #[test]
    fn a_window_is_out_of_sight_when_its_page_waits_in_one_never_shown() {
        let page = w!("Chrome_RenderWidgetHostHWND");
        let class = WNDCLASSW {
            lpfnWndProc: Some(does_nothing),
            lpszClassName: page,
            ..Default::default()
        };
        assert_ne!(unsafe { RegisterClassW(&raw const class) }, 0);
        let (top, never_shown) = (a_window(w!("STATIC"), None), a_window(w!("STATIC"), None));
        let app = AppWindow {
            window: top.0 as isize,
            process: process_of(top),
            program: String::new(),
            is_minimised: false,
            size: 0,
            is_above: false,
        };
        assert!(!is_out_of_sight(&app), "it has no page at all");
        a_window(page, Some(never_shown));
        assert!(is_out_of_sight(&app));
        a_window(page, Some(top));
        assert!(!is_out_of_sight(&app), "its page is where it belongs");
        for window in [top, never_shown] {
            unsafe { DestroyWindow(window) }.expect("closed");
        }
    }

    extern "system" fn does_nothing(
        window: HWND,
        what: u32,
        first: WPARAM,
        second: LPARAM,
    ) -> LRESULT {
        unsafe { DefWindowProcW(window, what, first, second) }
    }

    #[test]
    fn a_point_of_a_message_keeps_its_sign_on_both_sides() {
        for (x, y) in [(0, 0), (460, 90), (-3, 12), (12, -3), (-1, -1)] {
            let packed = packed(POINT { x, y }).0 as u32;
            let half = |of: u32| i32::from((of & 0xFFFF) as u16 as i16);
            assert_eq!((half(packed), half(packed >> 16)), (x, y));
        }
    }

    #[test]
    fn a_point_lands_on_the_scale_of_every_screen_together() {
        assert_eq!(on_the_scale(0, 0, 1920), 17);
        assert_eq!(on_the_scale(-1920, -1920, 3840), 8);
        for (start, length) in [(0, 1920), (-1920, 3840), (-2560, 6400), (0, 15_360)] {
            for at in [start, start + 1, start + length / 2, start + length - 1] {
                let sent = on_the_scale(at, start, length);
                let landed = i64::from(sent) * i64::from(length) / 65_536 + i64::from(start);
                assert_eq!(landed, i64::from(at), "{at} of {length} from {start}");
            }
        }
        assert_eq!(
            on_the_scale(10, 0, 0),
            i32::try_from(10i64 * 65_536 + 32_768).unwrap()
        );
    }
}
