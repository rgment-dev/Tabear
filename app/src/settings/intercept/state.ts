import { useCallback, useEffect, useRef, useState } from "react";
import { useSpoken, useWords } from "../../i18n";
import {
  type Found,
  findApps,
  hearInterception,
  type Interception,
  isAllowed,
  readInterception,
  tellInterception,
} from "../../intercept";
import { platform } from "../../platform";
import { saidPlainly } from "../../refusal";
import { onReturn } from "../returning";

type Change = (asking: Promise<Interception>) => Promise<boolean>;

/// What the person chose, kept the same in the two windows that show it.
export function useInterception() {
  const language = useSpoken();
  const [now, setNow] = useState<Interception | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  // Only the latest answer counts: an earlier one was read before the last change.
  const asked = useRef(0);

  useEffect(() => {
    const read = () => {
      const mine = ++asked.current;
      void readInterception()
        .then((next) => mine === asked.current && setNow(next))
        .catch(noop);
    };
    read();
    const heard = hearInterception((next) => {
      asked.current += 1;
      setNow(next);
    });
    heard.catch(noop);
    const leave = onReturn(read);
    return () => {
      leave();
      heard.then((stop) => stop()).catch(noop);
    };
  }, []);

  /// Whether it was saved; when it was not, `problem` says why.
  const change = useCallback<Change>(
    async (asking) => {
      const mine = ++asked.current;
      setProblem(null);
      try {
        const next = await asking;
        if (mine === asked.current) setNow(next);
        void tellInterception(next).catch(noop);
        return true;
      } catch (why) {
        setProblem(saidPlainly(language, why));
        // A refusal may come after others of the same tick were saved.
        const saved = await readInterception().catch(() => null);
        if (saved) {
          if (mine === asked.current) setNow(saved);
          void tellInterception(saved).catch(noop);
        }
        return false;
      }
    },
    [language],
  );

  return { now, problem, change };
}

/// macOS tells nobody when the permission comes or goes, so it is asked this often while it is on.
const ASKED_EVERY = 1500;

/// Whether the system lets TaBear look at other apps; nothing until it answers.
export function useAllowed(on: boolean | undefined): boolean | null {
  const asks = platform().interceptingNeedsPermission;
  const [allowed, setAllowed] = useState<boolean | null>(asks ? null : true);
  useEffect(() => {
    if (!asks || on === undefined) return;
    if (!on) {
      setAllowed(true);
      return;
    }
    let current = true;
    const ask = () =>
      void isAllowed()
        .catch(() => true)
        .then((said) => current && setAllowed(said));
    ask();
    const asking = setInterval(ask, ASKED_EVERY);
    return () => {
      current = false;
      clearInterval(asking);
    };
  }, [asks, on]);
  return allowed;
}

/// What this computer knows of each app, by its id; nothing until it answers. Asked again when `added` changes.
export function useFound(added: string | undefined) {
  const [found, setFound] = useState<Map<string, Found> | null>(null);
  useEffect(() => {
    if (added === undefined) return;
    let current = true;
    const look = () =>
      void findApps()
        .catch((): Found[] => [])
        .then((all) => current && setFound(new Map(all.map((one) => [one.id, one]))));
    look();
    const leave = onReturn(look);
    return () => {
      current = false;
      leave();
    };
  }, [added]);
  return found;
}

/// How many are on, one that waits for another yes aside.
export const countOn = ({ listed, customs }: Interception) =>
  listed.filter((app) => app.standing === "on").length + customs.filter((app) => app.on).length;

export function useSummary(now: Interception | null, allowed: boolean | null): string {
  const t = useWords();
  if (!now?.on) return t("interceptOff");
  if (allowed === false) return t("interceptWaiting");
  const count = countOn(now);
  return count === 0 ? t("interceptOnNone") : t("interceptOn", { count });
}

function noop() {}
