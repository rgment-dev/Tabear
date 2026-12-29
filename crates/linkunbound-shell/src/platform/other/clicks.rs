use std::convert::Infallible;

use linkunbound_core::Origin;
use linkunbound_core::intercept::Watched;

use crate::platform::{Caught, Clicks, Current};

impl Clicks for Current {
    type Catching = Infallible;

    fn catch(
        &self,
        _apps: &Watched,
        _heard: impl Fn(Caught) + Send + 'static,
    ) -> Option<Infallible> {
        None
    }

    fn app_at(&self, _program: &str) -> Option<Origin> {
        None
    }
}
