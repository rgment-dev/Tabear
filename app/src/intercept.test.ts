import { beforeEach, describe, expect, it, vi } from "vitest";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock("@tauri-apps/api/event", async () => (await import("./tests/window")).events);

import signatures from "../src-tauri/tests/ipc/signatures.txt?raw";
import {
  addApp,
  addableApps,
  type Draft,
  editApp,
  findApps,
  hearInterception,
  type Interception,
  isAllowed,
  type Links,
  openPermission,
  readInterception,
  readPages,
  removeApp,
  setApp,
  setInterception,
  showInterception,
  tellInterception,
  tryLink,
} from "./intercept";

const links: Links = { kind: "wildcard", pattern: "*.example.com/*" };
const draft: Draft = { name: "Mine", app: "mine", ui_origins: ["app://main"], links };

const calls: [string, () => Promise<unknown>, unknown[]][] = [
  ["intercept_get", () => readInterception(), ["intercept_get"]],
  ["intercept_set_on", () => setInterception(false), ["intercept_set_on", { on: false }]],
  [
    "intercept_set_app",
    () => setApp("custom:1", true),
    ["intercept_set_app", { id: "custom:1", on: true }],
  ],
  ["intercept_add", () => addApp(draft), ["intercept_add", { draft }]],
  [
    "intercept_edit",
    () => editApp("custom:1", draft),
    ["intercept_edit", { id: "custom:1", draft }],
  ],
  ["intercept_remove", () => removeApp("custom:1"), ["intercept_remove", { id: "custom:1" }]],
  ["intercept_try", () => tryLink(links, "a.test"), ["intercept_try", { links, link: "a.test" }]],
  ["intercept_show", () => showInterception(), ["intercept_show"]],
  ["intercept_found", () => findApps(), ["intercept_found"]],
  ["intercept_apps", () => addableApps(), ["intercept_apps"]],
  ["intercept_allowed", () => isAllowed(), ["intercept_allowed"]],
  ["intercept_open_permission", () => openPermission(), ["intercept_open_permission"]],
  ["intercept_pages", () => readPages(null, draft), ["intercept_pages", { id: null, draft }]],
];

const declared = signatures.split(/\r?\n/).filter((line) => line.startsWith("intercept_"));

const argumentsOf = (command: string) => {
  const line = declared.find((one) => one.startsWith(`${command}(`)) ?? "";
  const inside = line
    .slice(line.indexOf("(") + 1, line.indexOf(")"))
    .replace(/\w+: tauri::AppHandle/, "");
  return [...inside.matchAll(/(\w+):/g)].map((m) => m[1]);
};

describe("intercept links, as the page asks for it", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("calls every command Rust declares for it", () => {
    expect(declared.map((line) => line.split("(")[0]).sort()).toEqual(
      calls.map(([command]) => command).sort(),
    );
  });

  it.each(calls)(
    "calls %s with its arguments and hands back the answer",
    async (name, call, sent) => {
      invoke.mockResolvedValue("answer");
      await expect(call()).resolves.toBe("answer");
      expect(invoke.mock.calls).toEqual([sent]);
      expect(Object.keys(invoke.mock.calls[0][1] ?? {})).toEqual(argumentsOf(name));
    },
  );

  it("hands what one window tells to whoever listens, until it stops", async () => {
    const now: Interception = { on: true, listed: [], customs: [] };
    const heard = vi.fn();
    const stop = await hearInterception(heard);
    await tellInterception(now);
    stop();
    await tellInterception({ ...now, on: false });
    expect(heard.mock.calls).toEqual([[now]]);
  });
});
