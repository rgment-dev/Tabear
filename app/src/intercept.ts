import { invoke } from "@tauri-apps/api/core";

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
