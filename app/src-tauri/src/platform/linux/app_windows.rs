use crate::platform::{AppWindows, Current};

/// «Intercept links» is not offered on this system: every answer is the contract's default.
impl AppWindows for Current {}
