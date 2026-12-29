import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { type Key, useSpoken, useWords } from "../../i18n";
import {
  type Addable,
  addApp,
  addableApps,
  type CustomApp,
  type Draft,
  editApp,
  type Interception,
  type Links,
  readPages,
  tryLink,
} from "../../intercept";
import { saidPlainly } from "../../refusal";
import { useFocusBack, useTrap } from "../focus";
import MenuButton from "../MenuButton";
import { Button, Choice, Dialog, Input, Text } from "../parts";
import { onReturn } from "../returning";
import { AppIcon } from "../rules/Glyph";

type Kind = Links["kind"];

const KINDS: { id: Kind; label: Key }[] = [
  { id: "all", label: "interceptAll" },
  { id: "wildcard", label: "interceptWildcard" },
  { id: "regex", label: "interceptRegex" },
];

/// Its id is not a program's, so no app can be mistaken for it.
const OTHER = "?";
const TYPING = 150;

const linksOf = (kind: Kind, pattern: string): Links =>
  kind === "all" ? { kind } : { kind, pattern: pattern.trim() };

/// Whether the link pasted is taken, as Rust reads the pattern; why not, when it is not a pattern.
function useTried(kind: Kind, pattern: string, link: string) {
  const language = useSpoken();
  const [tried, setTried] = useState<{ taken: boolean } | { wrong: string } | null>(null);
  useEffect(() => {
    if (kind === "all" || !pattern.trim()) {
      setTried(null);
      return;
    }
    let current = true;
    const asking = setTimeout(() => {
      tryLink(linksOf(kind, pattern), link.trim())
        .then((taken) => current && setTried(link.trim() ? { taken } : null))
        .catch((why: unknown) => current && setTried({ wrong: saidPlainly(language, why) }));
    }, TYPING);
    return () => {
      current = false;
      clearTimeout(asking);
    };
  }, [kind, pattern, link, language]);
  return tried;
}

/// Adds an app the catalogue does not know, or changes one: which it is, and which links it hands over.
export default function Form({
  custom,
  onSave,
  onDelete,
  onDone,
}: Readonly<{
  custom: CustomApp | null;
  onSave: (asking: Promise<Interception>) => Promise<boolean>;
  onDelete: (custom: CustomApp) => void;
  onDone: () => void;
}>) {
  const t = useWords();
  const language = useSpoken();
  const box = useRef<HTMLDivElement>(null);
  const first = useRef<HTMLInputElement>(null);
  const program = useRef<HTMLInputElement>(null);
  const [apps, setApps] = useState<Addable[]>([]);
  const [name, setName] = useState(custom?.name ?? "");
  const [app, setApp] = useState(custom?.app ?? "");
  const [typing, setTyping] = useState(false);
  const [kind, setKind] = useState<Kind>(custom?.links.kind ?? "all");
  const [pattern, setPattern] = useState(
    custom && custom.links.kind !== "all" ? custom.links.pattern : "",
  );
  const [link, setLink] = useState("");
  const [saving, setSaving] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const tried = useTried(kind, pattern, link);

  // What is on its way is saved all the same, so there is nothing left to cancel.
  const leave = () => {
    if (!saving) onDone();
  };
  useFocusBack();
  useTrap(box, leave);
  useEffect(() => first.current?.focus(), []);
  useEffect(() => {
    if (typing) program.current?.focus();
  }, [typing]);
  // Asked again on each return: the person may have left to open the app they are adding.
  useEffect(() => {
    let current = true;
    const look = () =>
      void addableApps()
        .then((all) => current && setApps(all))
        .catch(() => {});
    look();
    const leave = onReturn(look);
    return () => {
      current = false;
      leave();
    };
  }, []);

  const picked = apps.find((one) => one.program === app);
  const pick = (id: string) => {
    setRefusal(null);
    setTyping(id === OTHER);
    setApp(id === OTHER ? "" : id);
    const chosen = apps.find((one) => one.program === id);
    if (chosen && !name.trim()) setName(chosen.name);
  };

  const save = async () => {
    if (saving) return;
    setSaving(true);
    setRefusal(null);
    const draft: Draft = {
      name,
      app,
      ui_origins: custom?.app === app ? custom.ui_origins : [],
      links: linksOf(kind, pattern),
    };
    try {
      if (draft.ui_origins.length === 0) {
        draft.ui_origins = await readPages(custom?.id ?? null, draft);
      }
      const asking = custom ? editApp(custom.id, draft) : addApp(draft);
      await asking;
      await onSave(asking);
      onDone();
    } catch (why) {
      setRefusal(saidPlainly(language, why));
      setSaving(false);
    }
  };

  const title = custom ? t("interceptEditTitle", { app: custom.name }) : t("interceptAddTitle");
  const shownApp = picked?.name ?? app;
  const which = shownApp && !typing ? shownApp : t(typing ? "interceptOther" : "interceptPick");
  return createPortal(
    <Dialog ref={box} label={title}>
      <Text as="h2" kind="headline" className="wrap-anywhere">
        {title}
      </Text>
      <form
        className="mt-4 flex flex-col gap-3"
        // What was refused is being put right, and the answer to a link tried takes its place.
        onChange={() => setRefusal(null)}
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <Input
          ref={first}
          aria-label={t("interceptName")}
          placeholder={t("interceptName")}
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        <div className="flex flex-col gap-1">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <Text as="span" kind="title">
              {t("interceptApp")}
            </Text>
            <MenuButton
              look="value"
              label={`${t("interceptApp")}: ${which}`}
              items={[
                ...apps.map((one) => ({
                  id: one.program,
                  label: one.name,
                  face: <AppIcon src={one.icon} />,
                  checked: one.program === app,
                })),
                { id: OTHER, label: t("interceptOther"), checked: typing },
              ]}
              onPick={pick}
            >
              {picked && <AppIcon src={picked.icon} />}
              <Text as="span" kind="text" className="min-w-0 truncate">
                {which}
              </Text>
            </MenuButton>
          </div>
          {typing && (
            <Input
              ref={program}
              aria-label={t("interceptProgram")}
              placeholder={t("interceptProgram")}
              value={app}
              onChange={(event) => setApp(event.target.value)}
            />
          )}
          <Text kind="note">{t("interceptOpenIt")}</Text>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <Text as="span" kind="title">
            {t("interceptWhich")}
          </Text>
          <Choice label={t("interceptWhich")} value={kind} onPick={setKind} options={KINDS} />
        </div>
        {kind !== "all" && (
          <>
            <Input
              wrong={tried !== null && "wrong" in tried}
              aria-label={t("interceptPattern")}
              placeholder={t(kind === "wildcard" ? "interceptWildcardLike" : "interceptRegexLike")}
              value={pattern}
              onChange={(event) => setPattern(event.target.value)}
              spellCheck={false}
            />
            <Input
              aria-label={t("interceptTry")}
              placeholder={t("interceptTry")}
              value={link}
              onChange={(event) => setLink(event.target.value)}
              spellCheck={false}
            />
          </>
        )}
        <div role="status" className="min-h-[36px]">
          <Said saving={saving} refusal={refusal} tried={tried} />
        </div>
        <div className="flex items-center gap-2">
          {custom && (
            <Button
              kind="danger"
              aria-disabled={saving}
              onClick={() => {
                onDone();
                onDelete(custom);
              }}
            >
              {t("deleteGo")}
            </Button>
          )}
          <span className="flex-1" />
          <Button aria-disabled={saving} onClick={leave}>
            {t("cancel")}
          </Button>
          <Button type="submit" kind="primary" aria-disabled={saving}>
            {t("save")}
          </Button>
        </div>
      </form>
    </Dialog>,
    document.body,
  );
}

function Said({
  saving,
  refusal,
  tried,
}: Readonly<{
  saving: boolean;
  refusal: string | null;
  tried: ReturnType<typeof useTried>;
}>) {
  const t = useWords();
  if (saving) return <Text kind="note">{t("interceptReading")}</Text>;
  if (refusal) return <Text kind="problem">{refusal}</Text>;
  if (!tried) return null;
  if ("wrong" in tried) return <Text kind="problem">{tried.wrong}</Text>;
  return tried.taken ? (
    <Text kind="good">{t("interceptHit")}</Text>
  ) : (
    <Text kind="caution">{t("interceptMiss")}</Text>
  );
}
