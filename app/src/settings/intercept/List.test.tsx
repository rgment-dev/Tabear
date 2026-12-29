import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { CustomApp } from "../../intercept";
import { Columns, type Entry, Tally } from "./List";

const entry = (name: string, more: Partial<Entry> = {}): Entry => ({
  id: name,
  name,
  on: false,
  asks: false,
  icon: null,
  installed: true,
  links: 0,
  custom: null,
  ...more,
});

const custom = (name: string, links: CustomApp["links"]): Entry =>
  entry(name, {
    on: true,
    custom: { id: name, name, on: true, app: "mine", ui_origins: [], links },
  });

function columns(all: Entry[], most = 2) {
  const onMark = vi.fn();
  const onEdit = vi.fn();
  render(<Columns all={all} most={most} onMark={onMark} onEdit={onEdit} />);
  return { onMark, onEdit };
}

const box = (name: string | RegExp) => screen.getByRole("checkbox", { name });

describe("the box that ticks several apps", () => {
  it.each([
    [[false, false], "false", "0 de 2"],
    [[true, false], "mixed", "1 de 2"],
    [[true, true], "true", "2 de 2"],
  ] as const)("shows %j as %s", (on, mark, said) => {
    const all = on.map((one, at) => entry(`app${at}`, { on: one }));
    render(<Tally all={all} label="Mark" onMark={vi.fn()} />);
    expect(box(`Mark: ${said}`)).toHaveAttribute("aria-checked", mark);
  });

  it.each([
    [[true, false], true],
    [[true, true], false],
  ] as const)("asks of %j to be left %s", async (on, wanted) => {
    const all = on.map((one, at) => entry(`app${at}`, { on: one }));
    const onMark = vi.fn();
    render(<Tally whole all={all} label="Mark" onMark={onMark} />);
    await userEvent.click(box(/^Mark: . de 2 marcadas$/));
    expect(onMark).toHaveBeenCalledWith(all, wanted);
  });

  it("counts, shows and changes the same ones: those that wait for no other yes", async () => {
    const on = entry("on", { on: true });
    const onMark = vi.fn();
    render(<Tally all={[on, entry("asks", { asks: true })]} label="Mark" onMark={onMark} />);
    const whole = box("Mark: 1 de 1");
    expect(whole).toHaveAttribute("aria-checked", "true");
    await userEvent.click(whole);
    expect(onMark).toHaveBeenCalledWith([on], false);
  });

  it("is off while all of them wait for another yes", () => {
    render(<Tally all={[entry("asks", { asks: true })]} label="Mark" onMark={vi.fn()} />);
    expect(box("Mark: 0 de 1")).toHaveAttribute("aria-disabled", "true");
  });
});

describe("the apps in columns", () => {
  it("ticks the one clicked and only that one", async () => {
    const slack = entry("Slack");
    const { onMark } = columns([slack, entry("Teams")]);
    await userEvent.click(box("Slack"));
    expect(onMark).toHaveBeenCalledWith([slack], true);
  });

  it("says how many links came from an app, and nothing when none did", () => {
    columns([entry("Slack", { links: 1 }), entry("Teams", { links: 4 }), entry("Zoom")]);
    expect(box(/^Slack/)).toHaveTextContent("1 enlace recibido");
    expect(box(/^Teams/)).toHaveTextContent("4 enlaces recibidos");
    expect(box("Zoom")).not.toHaveTextContent("enlace");
  });

  it("says of an added app its program and which links it hands over, and lets it be edited", async () => {
    const all = custom("All", { kind: "all" });
    const some = custom("Some", { kind: "wildcard", pattern: "*.a.test/*" });
    const { onEdit, onMark } = columns([all, some], 1);
    expect(box(/^All/)).toHaveTextContent("mine · todos los enlaces");
    expect(box(/^Some/)).toHaveTextContent("mine · *.a.test/*");
    await userEvent.click(screen.getByRole("button", { name: "Editar Some" }));
    expect(onEdit).toHaveBeenCalledWith(some.custom);
    expect(onMark).not.toHaveBeenCalled();
  });

  it("walks them with the arrows down one column and across to the next", async () => {
    columns(["a", "b", "c", "d"].map((name) => entry(name)));
    box("a").focus();
    const walk = async (key: string, to: string) => {
      await userEvent.keyboard(`{${key}}`);
      expect(box(to)).toHaveFocus();
    };
    await walk("ArrowDown", "b");
    await walk("ArrowRight", "d");
    await walk("ArrowUp", "c");
    await walk("ArrowLeft", "a");
    await walk("ArrowUp", "a");
    await walk("ArrowLeft", "a");
  });
});
