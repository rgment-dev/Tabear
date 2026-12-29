//! What an app shows under a point, asked through Accessibility from a thread of its own: an app
//! that does not answer keeps this thread waiting, never the mouse.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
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

use super::page::{Element, Read, Size, is_a_block, is_main, is_on_a_page, link_around};

/// How long a click may wait to learn whether it fell on a link.
pub const PATIENCE: Duration = Duration::from_millis(40);
/// Chromium answers at once with the last thing it found if the point is inside it, and only then
/// looks for the right one: asked again within this long, it has it.
const SETTLES_WITHIN: Duration = Duration::from_millis(8);
/// A block of the page, or the page as a whole, is what that old answer tends to be: always, on the
/// first click in a page held by another.
const A_BLOCK_SETTLES_WITHIN: Duration = Duration::from_millis(24);
const ASKING_GIVES_UP_SECONDS: f32 = 0.25;
/// Chromium gets its pages ready to be read only once somebody asks about one, too late for the
/// click that asks first: an app that comes to the front is asked this often until it shows one.
const WAKES_EVERY: Duration = Duration::from_millis(200);
const WAKES: u32 = 50;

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

pub enum Ask {
    /// An app turned on came to the front.
    Wake(i32),
    Click {
        id: u32,
        at: CGPoint,
        process: i32,
        app: App,
        asked: Instant,
    },
}

/// The link of each click that TaBear takes, under the number it was asked with.
pub fn answer_until_done(asked: &Receiver<Ask>, answer: &Sender<(u32, Option<String>)>) {
    unsafe {
        let _ = AXUIElement::new_system_wide().set_messaging_timeout(ASKING_GIVES_UP_SECONDS);
    }
    let mut asleep: Option<Asleep> = None;
    loop {
        let ask = if asleep.is_some() {
            asked.recv_timeout(WAKES_EVERY)
        } else {
            asked.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match ask {
            Ok(Ask::Wake(process)) => {
                asleep = autoreleasepool(|_| Asleep::new(process).asked());
            }
            Ok(Ask::Click { asked, .. }) if asked.elapsed() >= PATIENCE => {}
            Ok(Ask::Click {
                id,
                at,
                process,
                app,
                asked,
            }) => {
                let link = autoreleasepool(|_| link_at(at, process, &app, asked));
                if answer.send((id, link)).is_err() {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                asleep = autoreleasepool(|_| asleep.and_then(Asleep::asked));
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

struct Asleep {
    app: Seen,
    tries: u32,
}

impl Asleep {
    fn new(process: i32) -> Self {
        Self {
            app: Seen::app(process),
            tries: WAKES,
        }
    }

    /// Nothing once it is awake, or after too many tries.
    fn asked(mut self) -> Option<Self> {
        self.tries -= 1;
        let awake = self.app.middle_of_its_window().is_some_and(is_on_a_page);
        (!awake && self.tries > 0).then_some(self)
    }
}

fn link_at(at: CGPoint, process: i32, app: &App, asked: Instant) -> Option<String> {
    let found = Seen::app(process).settled_at(at)?;
    let link = link_around(found, || asked.elapsed() >= PATIENCE)?;
    app.catches(&link.page, &link.url).or_else(|| {
        is_main(&link.document)
            .then(|| app.catches_in_main(&link.page, &link.url))
            .flatten()
    })
}

#[derive(PartialEq)]
struct Seen(CFRetained<AXUIElement>);

impl Seen {
    fn app(process: i32) -> Self {
        Self(unsafe { AXUIElement::new_application(process) })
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

    fn middle_of_its_window(&self) -> Option<Self> {
        let window = self
            .get("AXFocusedWindow")?
            .downcast::<AXUIElement>()
            .ok()?;
        let window = Self(window);
        let from: CGPoint = window.measure("AXPosition", AXValueType::CGPoint)?;
        let size = window.size()?;
        self.at(CGPoint::new(
            from.x + size.width / 2.0,
            from.y + size.height / 2.0,
        ))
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

    fn measure<T: Default>(&self, name: &'static str, kind: AXValueType) -> Option<T> {
        let value = self.get(name)?.downcast::<AXValue>().ok()?;
        let mut measure = T::default();
        // SAFETY: each caller asks for the kind that names its own `T`.
        unsafe { value.value(kind, NonNull::from(&mut measure).cast::<c_void>()) }
            .then_some(measure)
    }
}

impl Element for Seen {
    fn read(&self) -> Option<Read<Self>> {
        let names = ["AXRole", "AXURL", "AXParent"].map(CFString::from_static_str);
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
            address: values.get(1).as_deref().and_then(address),
            holder: values
                .get(2)
                .and_then(|holder| holder.downcast::<AXUIElement>().ok())
                .map(Self),
        })
    }

    fn size(&self) -> Option<Size> {
        let size: CGSize = self.measure("AXSize", AXValueType::CGSize)?;
        Some(Size {
            width: size.width,
            height: size.height,
        })
    }
}

fn address(said: &CFType) -> Option<String> {
    let said = said
        .downcast_ref::<CFURL>()
        .map(|url| url.string().to_string())
        .or_else(|| said.downcast_ref::<CFString>().map(ToString::to_string));
    said.filter(|said| !said.is_empty())
}
