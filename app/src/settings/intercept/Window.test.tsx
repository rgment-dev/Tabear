import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CustomApp, Found, Interception, ListedApp, Standing } from "../../intercept";
import { events, heard } from "../../tests/window";
import InterceptWindow from "./Window";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock("@tauri-apps/api/event", async () => (await import("../../tests/window")).events);

const listed = (name: string, standing: Standing = "off"): ListedApp => ({
  id: name,
  name,
  app: name.toLowerCase(),
  standing,
});

const mine = (nth: number, name: string, on = true): CustomApp => ({
  id: `custom:${nth}`,
  name,
  on,
  app: name.toLowerCase(),
  ui_origins: ["app://main"],
  links: { kind: "all" },
});

const found = (id: string, links = 0, installed = true): Found => ({
  id,
  icon: null,
  installed,
  links,
});

const many = (count: number) =>
  Array.from({ length: count }, (_, at) => `App ${String(at + 1).padStart(2, "0")}`);

type Args = { id: string; on: boolean; draft: Omit<CustomApp, "id" | "on"> };
type Answer = (args: Args) => Promise<unknown>;

let saved: Interception;
/// What macOS answers about the permission.
let allowed = true;

/// What the commands would leave on disk, and what they answer.
function backend(
  initial: Partial<Interception>,
  here: Found[] = (initial.listed ?? []).map((one) => found(one.id)),
  overrides: Record<string, Answer> = {},
  language = "es",
) {
  saved = { on: true, listed: [], customs: [], ...initial };
  const put = (next: Partial<Interception>) => {
    saved = { ...saved, ...next };
    return Promise.resolve(saved);
  };
  const commands: Record<string, Answer> = {
    prefs_get: () => Promise.resolve({ language }),
    intercept_get: () => Promise.resolve(saved),
    intercept_found: () => Promise.resolve(here),
    intercept_apps: () => Promise.resolve([]),
    intercept_pages: () => Promise.resolve(["app://main"]),
    intercept_set_on: ({ on }) => put({ on }),
    intercept_set_app: ({ id, on }) =>
      put({
        listed: saved.listed.map((one) =>
          one.id === id ? { ...one, standing: on ? "on" : "off" } : one,
        ),
        customs: saved.customs.map((one) => (one.id === id ? { ...one, on } : one)),
      }),
    intercept_add: ({ draft }) =>
      put({ customs: [...saved.customs, { ...draft, id: "custom:7", on: true }] }),
    intercept_remove: ({ id }) => put({ customs: saved.customs.filter((one) => one.id !== id) }),
    intercept_allowed: () => Promise.resolve(allowed),
    intercept_open_permission: () => Promise.resolve(null),
    settings_painted: () => Promise.resolve(null),
    ...overrides,
  };
  invoke.mockImplementation((cmd: string, args: Args) => commands[cmd](args));
}

async function mount() {
  render(<InterceptWindow />);
  await screen.findByRole("heading", { level: 1 });
}

const calls = (command: string) =>
  invoke.mock.calls.filter(([cmd]) => cmd === command).map(([, args]) => args);
const lever = () => screen.getByRole("switch", { name: "Interceptar enlaces de otras apps" });
const box = (name: string | RegExp) => screen.getByRole("checkbox", { name });
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const section = (title: string) =>
  screen.getByRole("heading", { name: title }).closest("section") as HTMLElement;
const rowsOf = (title: string) =>
  [...section(title).querySelectorAll("[data-row]")].map((row) => row.getAttribute("data-row"));
const search = () => screen.queryByRole("searchbox", { name: "Buscar una app" });

const system = Object.getOwnPropertyDescriptor(navigator, "platform");
const onAMac = () =>
  Object.defineProperty(navigator, "platform", { value: "MacIntel", configurable: true });

beforeEach(() => {
  invoke.mockReset();
  allowed = true;
});

afterEach(() => {
  vi.useRealTimers();
  if (system) Object.defineProperty(navigator, "platform", system);
  else Reflect.deleteProperty(navigator, "platform");
});

describe("the window to intercept links", () => {
  it("is shown only once what was chosen and what is here are both known", async () => {
    let answer: (all: Found[]) => void = () => {};
    const pending = new Promise<Found[]>((resolve) => {
      answer = resolve;
    });
    backend({ listed: [listed("Slack")] }, [], { intercept_found: () => pending });
    render(<InterceptWindow />);
    await waitFor(() => expect(calls("intercept_get")).toHaveLength(1));
    expect(calls("settings_painted")).toHaveLength(0);
    expect(screen.queryByRole("heading")).toBeNull();
    answer([found("Slack")]);
    await screen.findByRole("heading", { level: 1 });
    await waitFor(() => expect(calls("settings_painted")).toHaveLength(1));
  });

  it("speaks the language of the settings", async () => {
    backend({}, [], {}, "en");
    await mount();
    expect(await screen.findByRole("heading", { name: "Intercept links" })).toBeVisible();
    expect(document.documentElement.lang).toBe("en");
  });

  it("turns the whole of it off and on", async () => {
    backend({});
    await mount();
    expect(lever()).toHaveAttribute("aria-checked", "true");
    await userEvent.click(lever());
    expect(calls("intercept_set_on")).toEqual([{ on: false }]);
    expect(
      await screen.findByText("Apagado: cada app abre sus enlaces donde quiera."),
    ).toBeVisible();
    await userEvent.click(lever());
    expect(calls("intercept_set_on")).toEqual([{ on: false }, { on: true }]);
    expect(await screen.findByText(/se abre TaBear/)).toBeVisible();
  });

  it("ticks and unticks one app", async () => {
    backend({ listed: [listed("Slack")] });
    await mount();
    await userEvent.click(box("Slack"));
    await waitFor(() => expect(box("Slack")).toHaveAttribute("aria-checked", "true"));
    await userEvent.click(box("Slack"));
    await waitFor(() => expect(box("Slack")).toHaveAttribute("aria-checked", "false"));
    expect(calls("intercept_set_app")).toEqual([
      { id: "Slack", on: true },
      { id: "Slack", on: false },
    ]);
  });

  it("ticks a whole group one app at a time and in order, leaving alone the ones already so", async () => {
    backend({ listed: [listed("Alfa"), listed("Beta", "on"), listed("Gama")] });
    await mount();
    const group = () => box(/^Marcar las de este equipo/);
    expect(group()).toHaveAttribute("aria-checked", "mixed");
    await userEvent.click(group());
    await waitFor(() => expect(group()).toHaveAttribute("aria-checked", "true"));
    expect(calls("intercept_set_app")).toEqual([
      { id: "Alfa", on: true },
      { id: "Gama", on: true },
    ]);
    await userEvent.click(group());
    await waitFor(() => expect(group()).toHaveAttribute("aria-checked", "false"));
    expect(calls("intercept_set_app").slice(2)).toEqual(
      ["Alfa", "Beta", "Gama"].map((id) => ({ id, on: false })),
    );
  });

  it("shows and tells what was saved of a group when one of its apps is refused", async () => {
    backend({ listed: [listed("Alfa"), listed("Beta")] });
    const all = invoke.getMockImplementation() as (cmd: string, args: Args) => Promise<unknown>;
    invoke.mockImplementation((cmd: string, args: Args) =>
      cmd === "intercept_set_app" && args.id === "Beta"
        ? Promise.reject("interceptGone")
        : all(cmd, args),
    );
    await mount();
    const told = vi.fn();
    await events.listen("intercepted", told);
    await userEvent.click(box(/^Marcar las de este equipo/));
    expect(await screen.findByRole("alert")).toHaveTextContent("Esa app ya no está en la lista");
    await waitFor(() => expect(box("Alfa")).toHaveAttribute("aria-checked", "true"));
    expect(box("Beta")).toHaveAttribute("aria-checked", "false");
    expect(told).toHaveBeenLastCalledWith({ payload: saved });
  });

  it("never accepts a paused app from its group, only from its own row", async () => {
    backend({ listed: [listed("Alfa"), listed("Beta", "paused")] });
    await mount();
    const group = () => box(/^Marcar las de este equipo/);
    await userEvent.click(group());
    await waitFor(() => expect(box("Alfa")).toHaveAttribute("aria-checked", "true"));
    expect(group()).toHaveAttribute("aria-checked", "true");
    await userEvent.click(group());
    await waitFor(() => expect(box("Alfa")).toHaveAttribute("aria-checked", "false"));
    expect(calls("intercept_set_app")).toEqual([
      { id: "Alfa", on: true },
      { id: "Alfa", on: false },
    ]);
    expect(box(/^Beta/)).toHaveTextContent("Por confirmar");
  });

  it("turns off the box of a group where every app waits for a yes", async () => {
    backend({ listed: [listed("Slack", "paused")] });
    await mount();
    const group = box(/^Marcar las de este equipo/);
    expect(group).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(group);
    expect(calls("intercept_set_app")).toEqual([]);
  });

  it("explains a paused app among the results of a search too", async () => {
    backend({ listed: [...many(8).map((name) => listed(name)), listed("Slack", "paused")] });
    await mount();
    await userEvent.type(search() as HTMLElement, "slack");
    expect(screen.getByText(/^Por confirmar: la app cambió/)).toBeVisible();
  });

  it("asks what is here again when an added app is another one, not when only renamed", async () => {
    backend({ customs: [mine(1, "Mine")] });
    await mount();
    expect(calls("intercept_found")).toHaveLength(1);
    await heard("intercepted", { ...saved, customs: [{ ...mine(1, "Mine"), name: "Other" }] });
    expect(calls("intercept_found")).toHaveLength(1);
    await heard("intercepted", { ...saved, customs: [{ ...mine(1, "Mine"), app: "zoom" }] });
    expect(calls("intercept_found")).toHaveLength(2);
  });

  it("leaves a paused app unticked, says it waits for a yes, and ticking it gives it", async () => {
    backend({ listed: [listed("Slack", "paused")] });
    await mount();
    const slack = box(/^Slack/);
    expect(slack).toHaveAttribute("aria-checked", "false");
    expect(slack).toHaveTextContent("Por confirmar");
    expect(screen.getByText(/^Por confirmar: la app cambió/)).toBeVisible();
    await userEvent.click(slack);
    expect(calls("intercept_set_app")).toEqual([{ id: "Slack", on: true }]);
    await waitFor(() => expect(screen.queryByText(/Por confirmar/)).toBeNull());
  });

  it("says why a change was refused and leaves the tick as it was", async () => {
    backend({ listed: [listed("Slack")] }, undefined, {
      intercept_set_app: () => Promise.reject("interceptGone"),
    });
    await mount();
    await userEvent.click(box("Slack"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Esa app ya no está en la lista");
    expect(box("Slack")).toHaveAttribute("aria-checked", "false");
  });

  it("offers a search only past eight apps", async () => {
    backend({ listed: many(8).map((name) => listed(name)) });
    await mount();
    expect(search()).toBeNull();
  });

  it("searches past eight apps, the installed ones with more links first", async () => {
    const names = many(9);
    const here = names.map((name, at) => found(name, at, at !== 8));
    backend({ listed: names.map((name) => listed(name)) }, here);
    await mount();
    await userEvent.type(search() as HTMLElement, "  app 0 ");
    expect(rowsOf("Resultados")).toEqual([...names.slice(0, 8).reverse(), names[8]]);
    expect(screen.queryByText("Hay más. Sigue escribiendo.")).toBeNull();
    await userEvent.clear(search() as HTMLElement);
    await userEvent.type(search() as HTMLElement, "nothing");
    expect(screen.getByText("Ninguna app coincide")).toBeVisible();
    expect(screen.queryByRole("checkbox", { name: /^Marcar los resultados/ })).toBeNull();
  });

  it("says there are more when a search finds too many to list", async () => {
    backend({ listed: many(23).map((name) => listed(name)) });
    await mount();
    await userEvent.type(search() as HTMLElement, "app");
    expect(rowsOf("Resultados")).toHaveLength(22);
    expect(screen.getByText("Hay más. Sigue escribiendo.")).toBeVisible();
  });

  it("puts the installed apps that sent more links first, and folds past eight", async () => {
    const names = many(10);
    const here = names.map((name, at) => found(name, at));
    backend({ listed: names.map((name) => listed(name)) }, here);
    await mount();
    const byUse = [...names].reverse();
    expect(rowsOf("En este equipo")).toEqual(byUse.slice(0, 8));
    await userEvent.click(button("Ver 2 más"));
    expect(rowsOf("En este equipo")).toEqual(byUse);
    expect(button("Ver menos")).toHaveAttribute("aria-expanded", "true");
    await userEvent.click(button("Ver menos"));
    expect(rowsOf("En este equipo")).toHaveLength(8);
  });

  it("keeps apart what is not installed and what the person added", async () => {
    backend({ listed: [listed("Slack"), listed("Teams")], customs: [mine(1, "Mine")] }, [
      found("Slack"),
      found("Teams", 0, false),
      found("custom:1", 0, false),
    ]);
    await mount();
    expect(rowsOf("En este equipo")).toEqual(["Slack"]);
    expect(rowsOf("No instaladas")).toEqual(["Teams"]);
    expect(rowsOf("Personalizados")).toEqual(["custom:1"]);
  });

  it("shows what was changed in another window", async () => {
    backend({ listed: [listed("Slack")] });
    await mount();
    await heard("intercepted", { on: false, listed: [listed("Slack", "on")], customs: [] });
    expect(box("Slack")).toHaveAttribute("aria-checked", "true");
    expect(lever()).toHaveAttribute("aria-checked", "false");
  });

  it("adds an app from the form and lists it", async () => {
    backend({});
    await mount();
    await userEvent.click(button("Agregar"));
    const form = screen.getByRole("dialog", { name: "Agregar una app" });
    await userEvent.type(within(form).getByRole("textbox", { name: "Nombre" }), "Mine");
    await userEvent.click(within(form).getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("checkbox", { name: /^Mine/ })).toHaveAttribute(
      "aria-checked",
      "true",
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each([
    [true, []],
    [false, [{ id: "custom:7", on: false }]],
  ])("undoes a delete, adding it again as it was: on %s", async (on, turned) => {
    const custom = mine(1, "Mine", on);
    backend({ customs: [custom] });
    await mount();
    await userEvent.click(button("Editar Mine"));
    await userEvent.click(button("Eliminar"));
    expect(screen.queryByRole("dialog")).toBeNull();
    const toast = await screen.findByRole("region", { name: "Mine eliminada" });
    expect(screen.queryByRole("checkbox", { name: /^Mine/ })).toBeNull();
    await userEvent.click(within(toast).getByRole("button", { name: /Deshacer/ }));
    const again = await screen.findByRole("checkbox", { name: /^Mine/ });
    await waitFor(() => expect(again).toHaveAttribute("aria-checked", String(on)));
    const { id: _, on: __, ...draft } = custom;
    expect(calls("intercept_add")).toEqual([{ draft }]);
    expect(calls("intercept_set_app")).toEqual(turned);
  });

  it("offers no undo for a delete that was refused", async () => {
    backend({ customs: [mine(1, "Mine")] }, [], {
      intercept_remove: () => Promise.reject("interceptGone"),
    });
    await mount();
    await userEvent.click(button("Editar Mine"));
    await userEvent.click(button("Eliminar"));
    expect(await screen.findByRole("alert")).toBeVisible();
    expect(screen.queryByRole("region", { name: "Mine eliminada" })).toBeNull();
  });

  describe("the permission macOS asks for", () => {
    const missing = () => screen.queryByText("Falta un permiso", { ignore: "[role=status] *" });
    const later = () => act(() => vi.advanceTimersByTimeAsync(1500));

    it("shows and hides the notice by itself as it is given and taken back", async () => {
      onAMac();
      vi.useFakeTimers({ shouldAdvanceTime: true });
      allowed = false;
      backend({ listed: [listed("Slack", "on")] });
      await mount();
      expect(missing()).toBeVisible();
      expect(screen.getByText("Encendido, pero aún no funciona: falta un permiso.")).toBeVisible();
      allowed = true;
      await later();
      expect(missing()).toBeNull();
      expect(screen.getByText(/Haces clic en un enlace/)).toBeVisible();
      allowed = false;
      await later();
      expect(missing()).toBeVisible();
    });

    it("is not asked about while it is off", async () => {
      onAMac();
      allowed = false;
      backend({ on: false });
      await mount();
      expect(calls("intercept_allowed")).toHaveLength(0);
      expect(missing()).toBeNull();
    });

    it("does not show the notice when nobody can say whether it is there", async () => {
      onAMac();
      backend({}, [], { intercept_allowed: () => Promise.reject("gone") });
      await mount();
      expect(missing()).toBeNull();
    });

    it("leads to where it is given", async () => {
      onAMac();
      allowed = false;
      backend({});
      await mount();
      await userEvent.click(button("Abrir Ajustes del Sistema"));
      expect(calls("intercept_open_permission")).toHaveLength(1);
    });
  });
});
