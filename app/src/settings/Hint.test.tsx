import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import Hint from "./Hint";

const help = () => screen.getByRole("button", { name: "Help" });
const drawn = () =>
  !screen.getByRole("tooltip", { hidden: true }).parentElement?.classList.contains("hidden");

function mount(onEscape = vi.fn()) {
  render(
    // biome-ignore lint/a11y/noStaticElementInteractions: stands for what is around the hint
    <div onKeyDown={(event) => event.key === "Escape" && onEscape()}>
      <Hint label="Help" said="What it is for" />
      <button type="button">Next</button>
    </div>,
  );
  return onEscape;
}

describe("a hint", () => {
  it("is not drawn until asked, though its button is already described by it", () => {
    mount();
    expect(drawn()).toBe(false);
    expect(help()).toHaveAccessibleDescription("What it is for");
  });

  it("shows while the button has the focus", async () => {
    mount();
    await userEvent.tab();
    expect(help()).toHaveFocus();
    expect(drawn()).toBe(true);
    await userEvent.tab();
    expect(drawn()).toBe(false);
  });

  it("shows while the mouse is over it", async () => {
    mount();
    await userEvent.hover(help());
    expect(drawn()).toBe(true);
    await userEvent.unhover(help());
    expect(drawn()).toBe(false);
  });

  it("shows on a click that focuses nothing, as in WebKit", () => {
    mount();
    fireEvent.click(help());
    expect(drawn()).toBe(true);
  });

  it("keeps the first Escape to close itself, and lets the next one through", async () => {
    const outside = mount();
    await userEvent.tab();
    await userEvent.keyboard("{Escape}");
    expect(drawn()).toBe(false);
    expect(outside).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    expect(outside).toHaveBeenCalledOnce();
  });
});
