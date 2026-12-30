//! What an app shows under a point, asked through Accessibility from a thread of its own: an app
//! that does not answer keeps this thread waiting, never the mouse.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use linkunbound_core::intercept::App;
use objc2::rc::autoreleasepool;
use objc2_application_services::{
    AXCopyMultipleAttributeOptions, AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions,
    AXUIElement, AXValue, AXValueType, kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType, CFURL, CGPoint, CGSize,
};

use super::page::{Element, Goes, Read, Size, is_a_block, is_main, link_around, origin_below};

/// How long a click may wait to learn whether it fell on a link.
pub const PATIENCE: Duration = Duration::from_millis(40);
/// Chromium answers at once with the last thing it found if the point is inside it, and only then
/// looks for the right one: asked again within this long, it has it.
const SETTLES_WITHIN: Duration = Duration::from_millis(8);
/// A block of the page, or the page as a whole, is what that old answer tends to be: always, on the
/// first click in a page held by another.
const A_BLOCK_SETTLES_WITHIN: Duration = Duration::from_millis(24);
const ASKING_GIVES_UP_SECONDS: f32 = 0.25;

#[must_use]
pub fn is_trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

/// Shows the notice of macOS that leads to its settings, the first time. Whether it is trusted
/// already.
#[must_use]
pub fn ask_to_be_trusted() -> bool {
    let options = CFDictionary::from_slices(
        &[unsafe { kAXTrustedCheckOptionPrompt }],
        &[CFBoolean::new(true)],
    );
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}

pub struct Ask {
    pub id: u32,
    pub at: CGPoint,
    pub process: i32,
    pub app: App,
    pub asked: Instant,
}

/// For every question this process asks from now on.
fn give_up_soon() {
    unsafe {
        let _ = AXUIElement::new_system_wide().set_messaging_timeout(ASKING_GIVES_UP_SECONDS);
    }
}

/// The largest window of these processes that is not minimised: a smaller one may show a site the
/// person opened, which is not the app.
pub fn largest_window(processes: &[i32]) -> Option<Seen> {
    give_up_soon();
    processes
        .iter()
        .flat_map(|process| {
            let app = Seen::app(*process);
            app.wake();
            app.all("AXWindows")
        })
        .filter(|window| !window.is_minimised())
        .filter_map(|window| Some((window.size()?, window)))
        .max_by(|(one, _), (other, _)| one.area().total_cmp(&other.area()))
        .map(|(_, window)| window)
}

/// Where the main page of a window is served from.
pub fn origin_in(window: &Seen, until: Instant) -> Option<String> {
    autoreleasepool(|_| origin_below(window.clone(), || Instant::now() >= until))
}

/// What a click falls on that TaBear does something about.
pub enum Under {
    Link(String),
    /// The app opens it itself, outside, once told to.
    LinkInATerminal,
}

/// What each click falls on, under the number it was asked with.
pub fn answer_until_done(asks: &Receiver<Ask>, answer: &Sender<(u32, Option<Under>)>) {
    give_up_soon();
    for ask in asks {
        if ask.asked.elapsed() >= PATIENCE {
            continue;
        }
        let under = autoreleasepool(|_| under(ask.at, ask.process, &ask.app, ask.asked));
        if answer.send((ask.id, under)).is_err() {
            return;
        }
    }
}

fn under(at: CGPoint, process: i32, app: &App, asked: Instant) -> Option<Under> {
    let found = Seen::app(process).settled_at(at)?;
    let link = link_around(found, || asked.elapsed() >= PATIENCE)?;
    let main = || is_main(&link.document);
    match &link.goes {
        Goes::To(url) => app
            .catches(&link.page, url)
            .or_else(|| {
                main()
                    .then(|| app.catches_in_main(&link.page, url))
                    .flatten()
            })
            .map(Under::Link),
        Goes::WhereTheTerminalSays => (app.hands_over(&link.page, false)
            || main() && app.hands_over(&link.page, true))
        .then_some(Under::LinkInATerminal),
    }
}

#[derive(Clone, PartialEq)]
pub struct Seen(CFRetained<AXUIElement>);

impl Seen {
    fn app(process: i32) -> Self {
        Self(unsafe { AXUIElement::new_application(process) })
    }

    /// Chromium builds its pages for whoever asks what the app itself is, and for no less.
    fn wake(&self) {
        drop(self.read());
    }

    fn at(&self, at: CGPoint) -> Option<Self> {
        let mut found: *const AXUIElement = std::ptr::null();
        let said = unsafe {
            self.0
                .copy_element_at_position(at.x as f32, at.y as f32, NonNull::from(&mut found))
        };
        let found = NonNull::new(found.cast_mut()).filter(|_| said == AXError::Success)?;
        // SAFETY: a `Copy` function hands over an element that is ours to release.
        Some(Self(unsafe { CFRetained::from_raw(found) }))
    }

    /// What is at the point, once the answer has had time to be the right one.
    fn settled_at(&self, at: CGPoint) -> Option<Self> {
        let first = self.at(at)?;
        let began = Instant::now();
        let settles = if first.read().is_some_and(|read| is_a_block(&read.role)) {
            A_BLOCK_SETTLES_WITHIN
        } else {
            SETTLES_WITHIN
        };
        loop {
            std::thread::sleep(Duration::from_millis(1));
            let now = self.at(at)?;
            if now != first || began.elapsed() >= settles {
                return Some(now);
            }
        }
    }

    fn get(&self, name: &'static str) -> Option<CFRetained<CFType>> {
        let mut value: *const CFType = std::ptr::null();
        let said = unsafe {
            self.0
                .copy_attribute_value(&CFString::from_static_str(name), NonNull::from(&mut value))
        };
        let value = NonNull::new(value.cast_mut()).filter(|_| said == AXError::Success)?;
        // SAFETY: a `Copy` function hands over a value that is ours to release.
        Some(unsafe { CFRetained::from_raw(value) })
    }

    fn all(&self, name: &'static str) -> Vec<Self> {
        let Some(found) = self
            .get(name)
            .and_then(|found| found.downcast::<CFArray>().ok())
        else {
            return Vec::new();
        };
        // SAFETY: an array of the accessibility tree holds objects, each looked at before it is used.
        let found = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(found) };
        found
            .iter()
            .filter_map(|one| one.downcast::<AXUIElement>().ok())
            .map(Self)
            .collect()
    }

    fn is_minimised(&self) -> bool {
        self.get("AXMinimized")
            .and_then(|said| said.downcast::<CFBoolean>().ok())
            .is_some_and(|said| said.as_bool())
    }

    fn measure<T: Default>(&self, name: &'static str, kind: AXValueType) -> Option<T> {
        let value = self.get(name)?.downcast::<AXValue>().ok()?;
        let mut measure = T::default();
        // SAFETY: each caller asks for the kind that names its own `T`.
        unsafe { value.value(kind, NonNull::from(&mut measure).cast::<c_void>()) }
            .then_some(measure)
    }
}

/// None of them where the app says it has no such thing, which macOS tells with a value of its own.
fn names_in(said: CFRetained<CFType>) -> Vec<String> {
    let Ok(said) = said.downcast::<CFArray>() else {
        return Vec::new();
    };
    // SAFETY: an array of the accessibility tree holds objects, each looked at before it is used.
    let said = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(said) };
    said.iter()
        .filter_map(|one| one.downcast::<CFString>().ok())
        .map(|name| name.to_string())
        .collect()
}

impl Element for Seen {
    fn read(&self) -> Option<Read<Self>> {
        let names = ["AXRole", "AXParent", "AXDOMClassList"].map(CFString::from_static_str);
        let names = CFArray::from_retained_objects(&names);
        let mut values: *const CFArray = std::ptr::null();
        let said = unsafe {
            self.0.copy_multiple_attribute_values(
                names.as_opaque(),
                AXCopyMultipleAttributeOptions::empty(),
                NonNull::from(&mut values),
            )
        };
        let values = NonNull::new(values.cast_mut()).filter(|_| said == AXError::Success)?;
        // SAFETY: a `Copy` function hands over an array that is ours, and all it holds is an object.
        let values =
            unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(CFRetained::from_raw(values)) };
        let role = values.get(0)?.downcast::<CFString>().ok()?.to_string();
        Some(Read {
            role,
            classes: values.get(2).map(names_in).unwrap_or_default(),
            holder: values
                .get(1)
                .and_then(|holder| holder.downcast::<AXUIElement>().ok())
                .map(Self),
        })
    }

    fn within(&self) -> Vec<Self> {
        self.all("AXChildren")
    }

    fn address(&self) -> Option<String> {
        let said = self.get("AXURL")?;
        let said = said
            .downcast_ref::<CFURL>()
            .map(|url| url.string().to_string())
            .or_else(|| said.downcast_ref::<CFString>().map(ToString::to_string));
        said.filter(|said| !said.is_empty())
    }

    fn size(&self) -> Option<Size> {
        let size: CGSize = self.measure("AXSize", AXValueType::CGSize)?;
        Some(Size {
            width: size.width,
            height: size.height,
        })
    }
}
