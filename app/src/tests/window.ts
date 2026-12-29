import { act } from "@testing-library/react";

type Told = (event: { payload?: unknown }) => void;

const told = new Map<string, Set<Told>>();

/// Stands in for `@tauri-apps/api/event`: what the page hears from its own window.
export const events = {
  listen: (name: string, tell: Told) => {
    const all = told.get(name) ?? new Set();
    told.set(name, all.add(tell));
    return Promise.resolve(() => void all.delete(tell));
  },
  emit: (name: string, payload?: unknown) => {
    for (const tell of [...(told.get(name) ?? [])]) tell({ payload });
    return Promise.resolve();
  },
};

/// An event from another window, as the page would hear it.
export async function heard(name: string, payload?: unknown) {
  await act(() => events.emit(name, payload));
}

/// The window comes to the front and the page is told no `focus`, as from the macOS Dock.
export async function comeBackByTheDock() {
  await act(async () => {
    await events.emit("tauri://blur");
    await events.emit("tauri://focus");
  });
}
