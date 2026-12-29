//! Chromium gets its pages ready to be read only once somebody asks about one. An app turned on is
//! asked as it comes to the front, with no click yet: without this file, its first click asks.
#![allow(unsafe_code)]

use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use block2::RcBlock;
use linkunbound_core::intercept::{Running, Watched};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSWorkspace, NSWorkspaceDidActivateApplicationNotification};
use objc2_foundation::{NSNotification, NSObjectProtocol};

use super::eyes::Seen;
use super::page::is_on_a_page;

/// A window comes up before its page does: it is asked this often until it shows one.
const EVERY: Duration = Duration::from_millis(200);
const TRIES: u32 = 50;

/// The watch on the apps that come to the front, until this is dropped.
pub struct Waking(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Drop for Waking {
    fn drop(&mut self) {
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver(self.0.as_ref());
        }
    }
}

pub fn wake_what_comes_forward(watched: Watched) -> Option<Waking> {
    let (came, fronts) = channel();
    std::thread::Builder::new()
        .name("waking".to_owned())
        .spawn(move || ask_until_done(&fronts))
        .ok()?;
    tell_the_front(&watched, &came);
    let block = RcBlock::new(move |_: NonNull<NSNotification>| tell_the_front(&watched, &came));
    let observer = unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
                None,
                &block,
            )
    };
    Some(Waking(observer))
}

fn tell_the_front(watched: &Watched, came: &Sender<i32>) {
    let front = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .filter(|app| {
            app.bundleIdentifier().is_some_and(|id| {
                let bundle_id = &id.to_string();
                watched.app_for(&Running::Macos { bundle_id }).is_some()
            })
        });
    if let Some(front) = front {
        let _ = came.send(front.processIdentifier());
    }
}

fn ask_until_done(fronts: &Receiver<i32>) {
    let mut asleep: Option<(i32, u32)> = None;
    loop {
        let came = match asleep {
            Some(_) => fronts.recv_timeout(EVERY),
            None => fronts.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let (process, tries) = match (came, asleep) {
            (Ok(process), _) => (process, TRIES),
            (Err(RecvTimeoutError::Timeout), Some(again)) => again,
            _ => return,
        };
        let awake = autoreleasepool(|_| shows_a_page(process));
        asleep = (!awake && tries > 1).then_some((process, tries - 1));
    }
}

fn shows_a_page(process: i32) -> bool {
    Seen::app(process)
        .middle_of_its_window()
        .is_some_and(is_on_a_page)
}
