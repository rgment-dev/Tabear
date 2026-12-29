use linkunbound_core::intercept::Program;

/// An app with a window open now, by the name a person knows it by. Never what its windows say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenApp {
    pub name: String,
    pub program: String,
}

/// Why nothing could be read off the window of an app the person adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// The system asks the person before TaBear may look, and they have not said yes.
    NotAllowed,
    /// Or minimised, or behind the windows of others.
    Closed,
    /// It runs with more rights than TaBear, which may not look inside.
    Elevated,
    /// Its window is there, and shows no page with an address.
    NoPage,
}

/// What «Intercept links» asks of the system about other apps, apart from their clicks. A system
/// that cannot answer says so, and no app of one's own can be added there.
pub trait AppWindows {
    /// A path in the folder of an app of the catalogue, to draw its icon from; nothing when it is not
    /// installed here.
    fn installed(&self, _app: &Program) -> Option<String> {
        None
    }

    fn open_apps(&self) -> Vec<OpenApp> {
        Vec::new()
    }

    /// Where the main page of its open windows is served from. Slow, so never on the main thread.
    fn pages_of(&self, _program: &str) -> Result<Vec<String>, Unread> {
        Err(Unread::NoPage)
    }

    /// Whether the system lets TaBear see the clicks and the windows of other apps now. Only macOS
    /// asks the person first.
    fn may_look(&self) -> bool {
        true
    }

    /// Has the system ask the person, where it does and they have not said yes.
    fn ask_to_look(&self) {}

    /// The page of the system's settings where the person says yes, or takes it back.
    fn open_permission(&self) -> Result<(), String> {
        Err("notOnThisPlatform".to_owned())
    }
}
