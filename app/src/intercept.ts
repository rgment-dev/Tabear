import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";

/// Which links of an app the person added go to TaBear. A wildcard covers the whole address, with
/// `*` for any text; a regex, any part of it. Neither minds the case.
export type Links =
  { kind: "all" } | { kind: "wildcard"; pattern: string } | { kind: "regex"; pattern: string };

/// `paused` is on, but a new version asks for more than was accepted: turning it on accepts it.
export type Standing = "off" | "on" | "paused";

export type ListedApp = { id: string; name: string; app: string; standing: Standing };

/// `app` is a program or its path on Windows, a bundle id on a Mac, a desktop entry on Linux;
/// `ui_origins`, the address of the main page of its window.
export type Draft = { name: string; app: string; ui_origins: string[]; links: Links };

export type CustomApp = Draft & { id: string; on: boolean };

export type Interception = { on: boolean; listed: ListedApp[]; customs: CustomApp[] };

export const readInterception = () => invoke<Interception>("intercept_get");

export const setInterception = (on: boolean) => invoke<Interception>("intercept_set_on", { on });

export const setApp = (id: string, on: boolean) =>
  invoke<Interception>("intercept_set_app", { id, on });

export const addApp = (draft: Draft) => invoke<Interception>("intercept_add", { draft });

export const editApp = (id: string, draft: Draft) =>
  invoke<Interception>("intercept_edit", { id, draft });

export const removeApp = (id: string) => invoke<Interception>("intercept_remove", { id });

export const tryLink = (links: Links, link: string) =>
  invoke<boolean>("intercept_try", { links, link });

/// What this computer knows of an app, by the id it has in `Interception`. `links` is what TaBear
/// received from it, in any way.
export type Found = { id: string; icon: string | null; installed: boolean; links: number };

/// An app that can be added; `program` is what goes in `Draft.app`.
export type Addable = { name: string; program: string; icon: string | null };

export const showInterception = () => invoke<null>("intercept_show");

export const findApps = () => invoke<Found[]>("intercept_found");

export const addableApps = () => invoke<Addable[]>("intercept_apps");

/// Reads the open window of the app once, to fill `ui_origins`. What is there is left out of it.
export const readPages = (id: string | null, draft: Draft) =>
  invoke<string[]>("intercept_pages", { id, draft });

/// Whether the system lets TaBear look at other apps now; only macOS may say no.
export const isAllowed = () => invoke<boolean>("intercept_allowed");

/// The page of the system's settings where the person gives the permission.
export const openPermission = () => invoke<null>("intercept_open_permission");

const CHANGED = "intercepted";

/// Settings and the window of its own show the same, whichever of the two changed it.
export const tellInterception = (now: Interception) => emit(CHANGED, now);

export const hearInterception = (hear: (now: Interception) => void) =>
  listen<Interception>(CHANGED, ({ payload }) => hear(payload));
