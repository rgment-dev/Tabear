use serde::Deserialize;

use super::barred::barred;
use super::catalogue::Listed;
use super::chosen::{Chosen, Custom};
use super::links::Links;
use super::program::{Os, Program};
use super::reach::{fits, interface_of};
use crate::{Browser, same_name};

const CUSTOMS_AT_MOST: usize = 50;

/// An app the person adds, as the window hands it over.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Draft {
    pub name: String,
    /// Its program or path on Windows, its bundle id on a Mac, its desktop entry on Linux.
    pub app: String,
    /// Addresses of the main page of its window; only where each is served from is kept.
    pub ui_origins: Vec<String>,
    pub links: Links,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    NoName,
    NameTaken,
    NoApp,
    /// A browser, or an app that keeps passwords or shows another computer.
    Barred,
    /// Without the app's own page, a click inside one it only shows would be taken too.
    NoInterface,
    NoPattern,
    BadPattern,
    TooMany,
    Gone,
}

impl Chosen {
    /// Turning on an app that waits for another yes is that yes.
    pub fn turn(&mut self, listed: &Listed, on: bool) {
        if on {
            self.apps.insert(listed.id.clone(), listed.reach.clone());
        } else {
            self.apps.remove(&listed.id);
        }
    }

    pub fn turn_custom(&mut self, id: &str, on: bool) -> Result<(), Refused> {
        self.custom(id)?.on = on;
        Ok(())
    }

    /// Added is turned on: the person just asked for it.
    pub fn add(&mut self, draft: &Draft, browsers: &[Browser]) -> Result<(), Refused> {
        if self.customs.len() >= CUSTOMS_AT_MOST {
            return Err(Refused::TooMany);
        }
        let made = self.made(draft, None, browsers)?;
        self.customs.push(made);
        Ok(())
    }

    pub fn change(&mut self, id: &str, draft: &Draft, browsers: &[Browser]) -> Result<(), Refused> {
        let on = self.custom(id)?.on;
        let made = self.made(draft, Some(id), browsers)?;
        *self.custom(id)? = Custom { on, ..made };
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> Result<(), Refused> {
        let at = self.customs.iter().position(|one| one.id == id);
        self.customs.remove(at.ok_or(Refused::Gone)?);
        Ok(())
    }

    fn custom(&mut self, id: &str) -> Result<&mut Custom, Refused> {
        self.customs
            .iter_mut()
            .find(|one| one.id == id)
            .ok_or(Refused::Gone)
    }

    fn made(
        &self,
        draft: &Draft,
        id: Option<&str>,
        browsers: &[Browser],
    ) -> Result<Custom, Refused> {
        let name = draft.name.trim();
        if !fits(name) {
            return Err(Refused::NoName);
        }
        let taken = |one: &Custom| Some(one.id.as_str()) != id && same_name(&one.name, name);
        if self.customs.iter().any(taken) {
            return Err(Refused::NameTaken);
        }
        let program = Os::here()
            .and_then(|os| Program::named(&draft.app, os))
            .ok_or(Refused::NoApp)?;
        if barred(&program, browsers) {
            return Err(Refused::Barred);
        }
        let mut ui_origins: Vec<String> = draft
            .ui_origins
            .iter()
            .filter_map(|page| interface_of(page))
            .collect();
        ui_origins.sort();
        ui_origins.dedup();
        if draft.links.is_blank() {
            return Err(Refused::NoPattern);
        }
        if draft.links.matcher().is_none() {
            return Err(Refused::BadPattern);
        }
        let made = Custom {
            id: id.map_or_else(|| self.free_id(), str::to_owned),
            name: name.to_owned(),
            on: true,
            program,
            ui_origins,
            links: draft.links.clone(),
        };
        made.reach()
            .is_some()
            .then_some(made)
            .ok_or(Refused::NoInterface)
    }

    /// Never one the catalogue may use, whose ids carry no colon.
    fn free_id(&self) -> String {
        (1..)
            .map(|nth| format!("custom:{nth}"))
            .find(|id| self.customs.iter().all(|one| one.id != *id))
            .unwrap_or_default()
    }
}
