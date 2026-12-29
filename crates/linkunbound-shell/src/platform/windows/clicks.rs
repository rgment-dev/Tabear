use linkunbound_core::Origin;
use linkunbound_core::intercept::Watched;
use linkunbound_win::clicks::{Catching, Heard, catch};

use crate::platform::{Caught, Clicks, Current};

impl Clicks for Current {
    type Catching = Catching;

    fn catch(&self, apps: &Watched, heard: impl Fn(Caught) + Send + 'static) -> Option<Catching> {
        catch(apps.clone(), move |what| {
            heard(match what {
                Heard::Link { url, program } => Caught::Link { url, program },
                Heard::LetGo { app } => Caught::LetGo { app },
            });
        })
    }

    fn answer_for_the_click(&self) {
        linkunbound_win::clicks::answer_for_the_click();
    }

    fn app_at(&self, program: &str) -> Option<Origin> {
        linkunbound_win::app_at(program)
    }
}
