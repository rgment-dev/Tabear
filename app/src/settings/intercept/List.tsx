import type { KeyboardEvent } from "react";
import { useWords } from "../../i18n";
import type { CustomApp } from "../../intercept";
import { CheckButton, IconButton, type Mark, Tag, Text } from "../parts";
import Glyph, { AppIcon } from "../rules/Glyph";

/// One app as the list draws it, from the catalogue or added by the person.
export type Entry = {
  id: string;
  name: string;
  on: boolean;
  /// It was on, and now asks for more than was accepted.
  asks: boolean;
  icon: string | null;
  installed: boolean;
  links: number;
  custom: CustomApp | null;
};

export const markOf = (all: Entry[]): Mark => {
  const on = all.filter((one) => one.on).length;
  if (on === 0) return false;
  return on === all.length || "mixed";
};

/// Ticks or unticks the ones it counts. One that asks for more is left out: only its own row accepts it.
export function Tally({
  all,
  label,
  whole,
  onMark,
}: Readonly<{
  all: Entry[];
  label: string;
  /// Says that they are ticked, where no title does.
  whole?: boolean;
  onMark: (all: Entry[], on: boolean) => void;
}>) {
  const t = useWords();
  const settled = all.filter((one) => !one.asks);
  const mark = markOf(settled);
  const on = settled.filter((one) => one.on).length;
  const total = settled.length || all.length;
  const said = whole ? t("interceptMarkedAll", { on, total }) : t("interceptMarked", { on, total });
  return (
    <CheckButton
      mark={mark}
      aria-label={`${label}: ${said}`}
      aria-disabled={settled.length === 0}
      onClick={() => onMark(settled, mark !== true)}
    >
      <Text as="span" kind="text" className="tabular-nums">
        {said}
      </Text>
    </CheckButton>
  );
}

function Received({ links }: Readonly<{ links: number }>) {
  const t = useWords();
  if (links === 0) return null;
  return (
    <Text as="span" kind="note" className="ml-auto shrink-0 pl-1 tabular-nums">
      {t("interceptLinks", { count: links })}
    </Text>
  );
}

function Takes({ custom }: Readonly<{ custom: CustomApp }>) {
  const t = useWords();
  const { app, links } = custom;
  const which = links.kind === "all" ? t("interceptAllLinks") : links.pattern;
  return (
    <Text as="span" kind="data" className="ml-auto min-w-0 truncate pl-1">
      {`${app} · ${which}`}
    </Text>
  );
}

/// What a list does with its apps.
export type Does = {
  onMark: (all: Entry[], on: boolean) => void;
  onEdit: (custom: CustomApp) => void;
};

function Row({ entry, onMark, onEdit }: Readonly<{ entry: Entry } & Does>) {
  const t = useWords();
  const { name, on, asks, icon, custom } = entry;
  return (
    <div data-row={entry.id} className="flex min-w-0 items-center">
      <CheckButton
        row
        mark={on}
        onClick={() => onMark([entry], !on)}
        className="min-w-0 flex-1"
        data-tick=""
      >
        <AppIcon src={icon} />
        <span title={name} className={`truncate ${custom ? "max-w-[55%] shrink-0" : "min-w-0"}`}>
          <Text as="span" kind="title">
            {name}
          </Text>
        </span>
        {asks && <Tag tone="caution">{t("interceptAsks")}</Tag>}
        {custom ? <Takes custom={custom} /> : <Received links={entry.links} />}
      </CheckButton>
      {custom && (
        <IconButton
          data-part="edit"
          className="mr-2"
          aria-label={t("interceptEditTitle", { app: name })}
          onClick={() => onEdit(custom)}
        >
          <Glyph name="pencil" size={13} />
        </IconButton>
      )}
    </div>
  );
}

const TICKS = "[data-tick]";

/// Its rows down one column and then the next, walked with the arrows as they are seen.
export function Columns({
  all,
  most,
  onMark,
  onEdit,
}: Readonly<{ all: Entry[]; most: number } & Does>) {
  const across = Math.max(1, Math.min(most, all.length));
  const down = Math.ceil(all.length / across);
  const keys = (event: KeyboardEvent<HTMLDivElement>) => {
    const by = { ArrowDown: 1, ArrowUp: -1, ArrowRight: down, ArrowLeft: -down }[event.key];
    const ticks = [...event.currentTarget.querySelectorAll<HTMLElement>(TICKS)];
    const here = ticks.indexOf(document.activeElement as HTMLElement);
    if (!by || here < 0) return;
    event.preventDefault();
    ticks[here + by]?.focus();
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the arrows walk the rows it holds
    <div
      onKeyDown={keys}
      className="grid grid-flow-col"
      style={{
        gridTemplateRows: `repeat(${down}, auto)`,
        gridTemplateColumns: `repeat(${across}, minmax(0, 1fr))`,
      }}
    >
      {all.map((entry, at) => {
        const under = at % down > 0;
        const beside = at >= down;
        return (
          <div
            key={entry.id}
            className={`min-w-0 border-hair ${under ? "border-t" : ""} ${beside ? "border-l" : ""}`}
          >
            <Row entry={entry} onMark={onMark} onEdit={onEdit} />
          </div>
        );
      })}
    </div>
  );
}
