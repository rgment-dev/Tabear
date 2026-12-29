import { type KeyboardEvent, useId, useState } from "react";
import { IconButton, Tip } from "./parts";
import Glyph from "./rules/Glyph";

/// A few words on demand: under the mouse, or when its button has the focus.
export default function Hint({ label, said }: Readonly<{ label: string; said: string }>) {
  const id = useId();
  const [shown, setShown] = useState(false);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only keeps the note open under the mouse
    <span
      className="relative inline-flex"
      onMouseEnter={() => setShown(true)}
      onMouseLeave={() => setShown(false)}
      onKeyDown={(event: KeyboardEvent) => {
        if (event.key !== "Escape" || !shown) return;
        event.stopPropagation();
        setShown(false);
      }}
    >
      <IconButton
        aria-label={label}
        aria-describedby={id}
        onFocus={() => setShown(true)}
        onBlur={() => setShown(false)}
        onClick={() => setShown(true)}
      >
        <Glyph name="info" size={15} />
      </IconButton>
      <span className={`absolute top-full -left-2 z-30 w-[270px] pt-1 ${shown ? "" : "hidden"}`}>
        <Tip id={id}>{said}</Tip>
      </span>
    </span>
  );
}
