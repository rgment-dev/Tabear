import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { type Language, REFERENCE, Speaking, spoken, useWords } from "../../i18n";
import {
  addApp,
  type CustomApp,
  type Found,
  type Interception,
  removeApp,
  setApp,
  setInterception,
} from "../../intercept";
import { refresh } from "../../theme";
import Hint from "../Hint";
import KeepFocus from "../KeepFocus";
import Live from "../Live";
import { BareInput, Button, Card, Framed, Problem, Section, Switch, Text } from "../parts";
import { onReturn } from "../returning";
import Glyph from "../rules/Glyph";
import Toasts, { useToast } from "../Toasts";
import Form from "./Form";
import { Columns, type Does, type Entry, Tally } from "./List";
import Permission from "./Permission";
import { useAllowed, useFound, useInterception, useSummary } from "./state";

/// How many of this computer show before the rest are asked for.
const AT_FIRST = 8;
/// Past these a search says there are more; fewer apps than `AT_FIRST` need no search at all.
const HITS = 22;

/// A window of its own, opened from Defaults, which may outlive the one of settings.
export default function InterceptWindow() {
  const [language, setLanguage] = useState<Language>(REFERENCE);

  // Settings tells this one nothing of the language or the look picked there, so both are read again
  // whenever the person comes back here.
  useEffect(() => {
    const read = () =>
      void invoke<{ language: string }>("prefs_get")
        .then((said) => setLanguage(spoken(said.language)))
        .catch(noop);
    read();
    return onReturn(() => {
      read();
      refresh();
    });
  }, []);

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  return (
    <Speaking value={language}>
      <Live>
        <Toasts>
          <Apps />
        </Toasts>
      </Live>
    </Speaking>
  );
}

function entriesOf({ listed, customs }: Interception, found: Map<string, Found>): Entry[] {
  const seen = (id: string) => ({
    icon: found.get(id)?.icon ?? null,
    installed: found.get(id)?.installed ?? false,
    links: found.get(id)?.links ?? 0,
  });
  return [
    ...listed.map(({ id, name, standing }) => ({
      id,
      name,
      on: standing === "on",
      asks: standing === "paused",
      ...seen(id),
      custom: null,
    })),
    ...customs.map((custom) => ({
      id: custom.id,
      name: custom.name,
      on: custom.on,
      asks: false,
      ...seen(custom.id),
      custom,
    })),
  ];
}

const byUse = (a: Entry, b: Entry) => b.links - a.links || a.name.localeCompare(b.name);

function Apps() {
  const t = useWords();
  const toast = useToast();
  const { now, problem, change } = useInterception();
  const found = useFound(now?.customs.map((one) => `${one.id} ${one.app}`).join());
  const allowed = useAllowed(now?.on);
  const summary = useSummary(now, allowed);
  const [query, setQuery] = useState("");
  const [form, setForm] = useState<{ custom: CustomApp | null } | null>(null);
  const ready = now !== null && found !== null && allowed !== null;

  useEffect(() => {
    if (ready) void invoke("settings_painted").catch(noop);
  }, [ready]);

  if (!ready) return null;

  const all = entriesOf(now, found);
  const asked = query.trim().toLocaleLowerCase();
  // One at a time: each answer holds all that was saved before it.
  const mark = (some: Entry[], on: boolean) =>
    void change(
      some
        .filter((one) => one.on !== on)
        .reduce<Promise<Interception>>(
          (before, one) => before.then(() => setApp(one.id, on)),
          Promise.resolve(now),
        ),
    );
  const remove = (custom: CustomApp) => {
    const back = async () => {
      const { id: _, on, ...draft } = custom;
      const next = await addApp(draft);
      const made = next.customs.at(-1);
      return on || !made ? next : setApp(made.id, false);
    };
    void change(removeApp(custom.id)).then((gone) => {
      if (!gone) return;
      toast({
        title: t("interceptDeleted", { app: custom.name }),
        undo: () => void change(back()),
      });
    });
  };
  const edit = (custom: CustomApp) => setForm({ custom });

  return (
    <div className="flex h-full flex-col bg-panel text-ink">
      <main className="scroller relative flex min-h-0 flex-1 flex-col gap-3 px-5 pt-5 pb-3 [&>*]:shrink-0">
        <div className="flex flex-col gap-0.5">
          <div className="flex min-h-[34px] items-center gap-1">
            <Text as="h1" kind="headline" tabIndex={-1}>
              {t("interceptTitle")}
            </Text>
            <Hint label={t("interceptHelp")} said={t("interceptTip")} />
            <span className="flex-1" />
            <Switch
              on={now.on}
              label={t("interceptLine")}
              onChange={(on) => void change(setInterception(on))}
            />
          </div>
          <Text kind="note">{now.on && allowed ? t("interceptNote") : summary}</Text>
        </div>
        {problem && <Problem role="alert">{problem}</Problem>}
        <Permission missing={now.on && !allowed} />
        <KeepFocus>
          <div className={`flex shrink-0 flex-col gap-3 transition ${now.on ? "" : "opacity-50"}`}>
            {all.length > AT_FIRST && (
              <Framed>
                <Glyph name="search" tone="mut" />
                <BareInput
                  type="search"
                  aria-label={t("interceptSearch")}
                  placeholder={t("interceptSearch")}
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                />
              </Framed>
            )}
            {asked && all.length > AT_FIRST ? (
              <Hits
                all={all.filter((one) => one.name.toLocaleLowerCase().includes(asked))}
                onEdit={edit}
                onMark={mark}
              />
            ) : (
              <Everything
                all={all}
                onEdit={edit}
                onMark={mark}
                onAdd={() => setForm({ custom: null })}
              />
            )}
          </div>
        </KeepFocus>
      </main>
      <footer
        className={`flex h-10 shrink-0 items-center border-t border-hair px-5 transition ${now.on ? "" : "opacity-50"}`}
      >
        <Tally whole all={all} label={t("interceptMarkAll")} onMark={mark} />
      </footer>
      {form && (
        <Form custom={form.custom} onSave={change} onDelete={remove} onDone={() => setForm(null)} />
      )}
    </div>
  );
}

type Shown = { all: Entry[] } & Does;

function Hits({ all, onMark, onEdit }: Shown) {
  const t = useWords();
  const inOrder = [...all].sort((a, b) => Number(b.installed) - Number(a.installed) || byUse(a, b));
  return (
    <Section
      title={t("interceptHits")}
      aside={all.length > 0 && <Tally all={all} label={t("interceptMarkHits")} onMark={onMark} />}
    >
      <Card>
        {all.length === 0 ? (
          <Quiet said={t("interceptNoHits")} />
        ) : (
          <Columns all={inOrder.slice(0, HITS)} most={2} onMark={onMark} onEdit={onEdit} />
        )}
      </Card>
      {all.length > HITS && <Text kind="note">{t("interceptMoreHits")}</Text>}
      <Asking all={all} />
    </Section>
  );
}

function Everything({ all, onMark, onEdit, onAdd }: Shown & { onAdd: () => void }) {
  const t = useWords();
  const [more, setMore] = useState(false);
  const here = all.filter((one) => !one.custom && one.installed).sort(byUse);
  const away = all.filter((one) => !one.custom && !one.installed);
  const own = all.filter((one) => one.custom);
  const hidden = here.length - AT_FIRST;
  return (
    <>
      <Section
        title={t("interceptHere")}
        aside={
          here.length > 0 && <Tally all={here} label={t("interceptMarkHere")} onMark={onMark} />
        }
      >
        <Card>
          {here.length === 0 ? (
            <Quiet said={t("interceptHereNone")} />
          ) : (
            <Columns
              all={more ? here : here.slice(0, AT_FIRST)}
              most={2}
              onMark={onMark}
              onEdit={onEdit}
            />
          )}
        </Card>
        {hidden > 0 && (
          <Button
            kind="ghost"
            small
            className="self-start"
            aria-expanded={more}
            onClick={() => setMore(!more)}
          >
            {more ? t("interceptLess") : t("interceptMore", { more: hidden })}
          </Button>
        )}
      </Section>

      <Section
        title={t("interceptOwn")}
        hint={<Hint label={t("interceptHelp")} said={t("interceptOwnTip")} />}
        aside={
          <Button kind="ghost" small onClick={onAdd}>
            <Glyph name="plus" />
            {t("interceptAdd")}
          </Button>
        }
      >
        <Card>
          {own.length === 0 ? (
            <Quiet said={t("interceptOwnNone")} />
          ) : (
            <Columns all={own} most={1} onMark={onMark} onEdit={onEdit} />
          )}
        </Card>
      </Section>

      {away.length > 0 && (
        <Section
          title={t("interceptAway")}
          aside={<Tally all={away} label={t("interceptMarkAway")} onMark={onMark} />}
        >
          <Card>
            <Columns all={away} most={2} onMark={onMark} onEdit={onEdit} />
          </Card>
        </Section>
      )}

      <Asking all={all} />
    </>
  );
}

function Asking({ all }: { all: Entry[] }) {
  const t = useWords();
  return all.some((one) => one.asks) && <Text kind="note">{t("interceptAsksNote")}</Text>;
}

function Quiet({ said }: { said: string }) {
  return (
    <div className="px-3.5 py-2.5">
      <Text kind="note">{said}</Text>
    </div>
  );
}

function noop() {}
