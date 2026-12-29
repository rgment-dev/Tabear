use linkunbound_core::Origin;
use linkunbound_core::intercept::Watched;
use linkunbound_mac::{Catching, Heard};

use crate::platform::{Caught, Clicks, Current};

impl Clicks for Current {
    type Catching = Catching;

    fn catch(&self, apps: &Watched, heard: impl Fn(Caught) + Send + 'static) -> Option<Catching> {
        linkunbound_mac::catch(apps.clone(), move |what| {
            heard(match what {
                Heard::Link { url, bundle_id } => Caught::Link {
                    url,
                    program: bundle_id,
                },
                Heard::LetGo { app } => Caught::LetGo { app },
            });
        })
    }

    fn holds(&self, catching: &Catching) -> bool {
        catching.holds()
    }

    fn app_at(&self, program: &str) -> Option<Origin> {
        linkunbound_mac::app_at(program)
    }
}
