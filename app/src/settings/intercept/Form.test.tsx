import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CustomApp, Interception } from "../../intercept";
import { comeBackByTheDock } from "../../tests/window";
import Form from "./Form";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock("@tauri-apps/api/event", async () => (await import("../../tests/window")).events);

const APPS = [
  { name: "Slack", program: "slack", icon: null },
  { name: "Teams", program: "teams", icon: null },
];

const NOW: Interception = { on: true, listed: [], customs: [] };

const MINE: CustomApp = {
  id: "custom:1",
  name: "Mine",
  on: true,
  app: "mine",
  ui_origins: ["app://old"],
  links: { kind: "all" },
};

type Args = { link: string };
type Answer = (args: Args) => Promise<unknown>;

function answers(overrides: Record<string, Answer> = {}) {
  const commands: Record<string, Answer> = {
    intercept_apps: () => Promise.resolve(APPS),
    intercept_pages: () => Promise.resolve(["app://read"]),
    intercept_add: () => Promise.resolve(NOW),
    intercept_edit: () => Promise.resolve(NOW),
    intercept_try: ({ link }) => Promise.resolve(link.includes("docs")),
    ...overrides,
  };
  invoke.mockImplementation((cmd: string, args: Args) => commands[cmd](args));
}

function deferred<T>() {
  let give: (value: T) => void = () => {};
  const promise = new Promise<T>((resolve) => {
    give = resolve;
  });
  return { promise, give };
}

function mount(custom: CustomApp | null = null) {
  const onSave = vi.fn(() => Promise.resolve(true));
  const onDelete = vi.fn();
  const onDone = vi.fn();
  render(<Form custom={custom} onSave={onSave} onDelete={onDelete} onDone={onDone} />);
  return { onSave, onDelete, onDone };
}

const calls = (command: string) =>
  invoke.mock.calls.filter(([cmd]) => cmd === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const field = (name: string) => screen.getByRole("textbox", { name });
const picker = () => button(/^App:/);
const said = () => screen.getByRole("status");
const save = () => userEvent.click(button("Guardar"));

async function pick(name: string) {
  await waitFor(() => expect(calls("intercept_apps")).toHaveLength(1));
  await userEvent.click(picker());
  await userEvent.click(screen.getByRole("menuitemradio", { name }));
}

async function pattern(kind: "Con comodín" | "Regex", text: string) {
  await userEvent.click(screen.getByRole("radio", { name: kind }));
  await userEvent.type(field("Patrón"), text);
}

beforeEach(() => {
  invoke.mockReset();
  answers();
});

describe("adding an app", () => {
  it("reads the pages of its window and sends them with it", async () => {
    const { onDone, onSave } = mount();
    await pick("Slack");
    await save();
    await waitFor(() => expect(onDone).toHaveBeenCalledOnce());
    const draft = { name: "Slack", app: "slack", links: { kind: "all" } };
    expect(calls("intercept_pages")).toEqual([{ id: null, draft: expect.objectContaining(draft) }]);
    expect(calls("intercept_add")).toEqual([{ draft: { ...draft, ui_origins: ["app://read"] } }]);
    expect(onSave).toHaveBeenCalledOnce();
  });

  it("names the app picked only while there is no name", async () => {
    mount();
    await pick("Slack");
    expect(field("Nombre")).toHaveValue("Slack");
    await userEvent.click(picker());
    await userEvent.click(screen.getByRole("menuitemradio", { name: "Teams" }));
    expect(field("Nombre")).toHaveValue("Slack");
    expect(picker()).toHaveAccessibleName("App: Teams");
  });

  it("offers an app opened after the form, on coming back, and keeps what was written", async () => {
    const zoom = { name: "Zoom", program: "zoom", icon: null };
    let open = APPS;
    answers({ intercept_apps: () => Promise.resolve(open) });
    mount();
    await pick("Slack");
    open = [...APPS, zoom];
    await comeBackByTheDock();
    expect(field("Nombre")).toHaveValue("Slack");
    expect(picker()).toHaveAccessibleName("App: Slack");
    await userEvent.click(picker());
    expect(screen.getByRole("menuitemradio", { name: "Zoom" })).toBeVisible();
  });

  it("lets the program of another app be written", async () => {
    mount();
    await pick("Slack");
    expect(screen.queryByRole("textbox", { name: /^Programa/ })).toBeNull();
    await userEvent.click(picker());
    await userEvent.click(screen.getByRole("menuitemradio", { name: "Otra, por su programa…" }));
    const program = field("Programa, como slack.exe");
    expect(program).toHaveValue("");
    await waitFor(() => expect(program).toHaveFocus());
    await userEvent.type(program, "zoom.exe");
    await save();
    await waitFor(() => expect(calls("intercept_add")).toHaveLength(1));
    expect(calls("intercept_add")[0]).toMatchObject({ draft: { app: "zoom.exe" } });
  });

  it("sends the pattern without the blanks around it", async () => {
    mount();
    await pick("Slack");
    await pattern("Con comodín", "  *.a.test/*  ");
    await save();
    await waitFor(() => expect(calls("intercept_add")).toHaveLength(1));
    expect(calls("intercept_add")[0]).toMatchObject({
      draft: { links: { kind: "wildcard", pattern: "*.a.test/*" } },
    });
  });

  it("stays, with what was written, when the window cannot be read", async () => {
    answers({ intercept_pages: () => Promise.reject("interceptElevated") });
    const { onDone, onSave } = mount();
    await pick("Slack");
    await save();
    await waitFor(() => expect(said()).toHaveTextContent("abierta como administrador"));
    expect(field("Nombre")).toHaveValue("Slack");
    expect(calls("intercept_add")).toHaveLength(0);
    expect(onSave).not.toHaveBeenCalled();
    expect(onDone).not.toHaveBeenCalled();
    expect(button("Guardar")).toHaveAttribute("aria-disabled", "false");
  });

  it("stays when the app itself is refused", async () => {
    answers({ intercept_add: () => Promise.reject("interceptNameTaken") });
    const { onDone } = mount();
    await pick("Slack");
    await save();
    await waitFor(() => expect(said()).toHaveTextContent("nombre"));
    expect(field("Nombre")).toHaveValue("Slack");
    expect(onDone).not.toHaveBeenCalled();
  });

  it("can be neither cancelled nor sent twice while it is being saved", async () => {
    const pages = deferred<string[]>();
    answers({ intercept_pages: () => pages.promise });
    const { onDone } = mount();
    await pick("Slack");
    await save();
    expect(said()).toHaveTextContent("Mirando la ventana de la app…");
    await save();
    await userEvent.type(field("Nombre"), "{Enter}");
    await userEvent.click(button("Cancelar"));
    await userEvent.keyboard("{Escape}");
    expect(onDone).not.toHaveBeenCalled();
    expect(calls("intercept_pages")).toHaveLength(1);
    await act(async () => pages.give(["app://read"]));
    expect(calls("intercept_add")).toHaveLength(1);
    expect(onDone).toHaveBeenCalledOnce();
  });

  it.each(["Escape", "Cancel"])("closes with %s, saving nothing", async (way) => {
    const { onDone } = mount();
    if (way === "Escape") await userEvent.keyboard("{Escape}");
    else await userEvent.click(button("Cancelar"));
    expect(onDone).toHaveBeenCalledOnce();
    expect(calls("intercept_add")).toHaveLength(0);
  });

  it("offers nothing to delete", () => {
    mount();
    expect(screen.queryByRole("button", { name: "Eliminar" })).toBeNull();
  });
});

describe("editing an app", () => {
  it("does not read its window again while the app is the same", async () => {
    const { onDone } = mount(MINE);
    await userEvent.type(field("Nombre"), " two");
    await save();
    await waitFor(() => expect(onDone).toHaveBeenCalledOnce());
    expect(calls("intercept_pages")).toHaveLength(0);
    const { id, on: _, ...draft } = MINE;
    expect(calls("intercept_edit")).toEqual([{ id, draft: { ...draft, name: "Mine two" } }]);
  });

  it("reads the window of the app it is changed to", async () => {
    const { onDone } = mount(MINE);
    await pick("Slack");
    expect(field("Nombre")).toHaveValue("Mine");
    await save();
    await waitFor(() => expect(onDone).toHaveBeenCalledOnce());
    expect(calls("intercept_pages")).toMatchObject([{ id: "custom:1" }]);
    expect(calls("intercept_edit")).toMatchObject([
      { id: "custom:1", draft: { app: "slack", ui_origins: ["app://read"] } },
    ]);
  });

  it("knows the app it was saved with, and picking it again reads nothing", async () => {
    const saved = { ...MINE, app: "slack" };
    const { onDone } = mount(saved);
    await waitFor(() => expect(picker()).toHaveAccessibleName("App: Slack"));
    await userEvent.click(picker());
    const same = screen.getByRole("menuitemradio", { name: "Slack" });
    expect(same).toHaveAttribute("aria-checked", "true");
    await userEvent.click(same);
    await save();
    await waitFor(() => expect(onDone).toHaveBeenCalledOnce());
    expect(calls("intercept_pages")).toHaveLength(0);
    expect(calls("intercept_edit")).toMatchObject([
      { draft: { app: "slack", ui_origins: ["app://old"] } },
    ]);
  });

  it("closes before asking for it to be deleted", async () => {
    const { onDelete, onDone } = mount(MINE);
    await userEvent.click(button("Eliminar"));
    expect(onDone).toHaveBeenCalledOnce();
    expect(onDelete).toHaveBeenCalledWith(MINE);
  });

  it("cannot be deleted while it is being saved", async () => {
    answers({ intercept_edit: () => new Promise(() => {}) });
    const { onDelete } = mount(MINE);
    await save();
    await userEvent.click(button("Eliminar"));
    expect(onDelete).not.toHaveBeenCalled();
  });
});

describe("trying a link", () => {
  it("asks nothing while every link is taken", () => {
    mount();
    expect(screen.queryByRole("textbox", { name: "Pega un enlace para probar" })).toBeNull();
    expect(calls("intercept_try")).toHaveLength(0);
  });

  it("says whether it goes to TaBear or stays in the app", async () => {
    mount();
    await pattern("Con comodín", "docs.a.test/*");
    await userEvent.type(field("Pega un enlace para probar"), " https://docs.a.test/x ");
    await waitFor(() => expect(said()).toHaveTextContent("Ese enlace va a TaBear"));
    expect(calls("intercept_try").at(-1)).toEqual({
      links: { kind: "wildcard", pattern: "docs.a.test/*" },
      link: "https://docs.a.test/x",
    });
    await userEvent.clear(field("Pega un enlace para probar"));
    await userEvent.type(field("Pega un enlace para probar"), "https://other.test");
    await waitFor(() => expect(said()).toHaveTextContent("Ese enlace se queda en la app"));
  });

  it("says a pattern is bad before any link is pasted", async () => {
    answers({ intercept_try: () => Promise.reject("interceptBadPattern") });
    mount();
    await pattern("Regex", "(");
    await waitFor(() => expect(said()).toHaveTextContent("Ese patrón no funciona"));
  });

  it("does not let an older answer cover a newer one", async () => {
    const older = deferred<boolean>();
    answers({
      intercept_try: ({ link }) => (link === "old" ? older.promise : Promise.resolve(false)),
    });
    mount();
    await pattern("Con comodín", "a");
    await userEvent.type(field("Pega un enlace para probar"), "old");
    await waitFor(() => expect(calls("intercept_try").at(-1)).toMatchObject({ link: "old" }));
    await userEvent.type(field("Pega un enlace para probar"), "er");
    await waitFor(() => expect(said()).toHaveTextContent("Ese enlace se queda en la app"));
    await act(async () => older.give(true));
    expect(said()).toHaveTextContent("Ese enlace se queda en la app");
  });

  it("answers in place of a refusal once what was refused is being put right", async () => {
    answers({ intercept_add: () => Promise.reject("interceptNameTaken") });
    mount();
    await pick("Slack");
    await pattern("Con comodín", "docs.a.test/*");
    await save();
    await waitFor(() => expect(said()).toHaveTextContent("Ya hay una"));
    await userEvent.type(field("Pega un enlace para probar"), "https://docs.a.test/x");
    await waitFor(() => expect(said()).toHaveTextContent("Ese enlace va a TaBear"));
  });
});
