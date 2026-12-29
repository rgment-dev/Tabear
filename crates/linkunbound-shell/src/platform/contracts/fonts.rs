use linkunbound_core::fonts::{Family, Reading};

pub trait Fonts {
    fn system(&self) -> Option<String>;

    fn installed(&self, name: &str) -> bool;

    fn families(&self) -> Vec<Family>;

    /// The system's own fonts for a reading, best first. None leaves the renderer its own pick.
    fn ideographs(&self, _reading: Reading) -> &'static [&'static str] {
        &[]
    }

    /// The languages the person lists in the system, where that says more than the one it speaks.
    fn languages(&self) -> Vec<String> {
        Vec::new()
    }
}
