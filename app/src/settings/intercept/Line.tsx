import { useId } from "react";
import { useWords } from "../../i18n";
import { setInterception, showInterception } from "../../intercept";
import { Button, Card, Line, Section, Switch } from "../parts";
import { useInterception, useSummary } from "./state";

/// Its row in Defaults: the switch, and the way to the window where the apps are chosen.
export default function InterceptLine() {
  const t = useWords();
  const refusal = useId();
  const { now, problem, change } = useInterception();
  const summary = useSummary(now);
  if (!now) return null;
  return (
    <Section title={t("interceptSection")}>
      <Card>
        <Line
          title={t("interceptLine")}
          note={summary}
          refusal={problem ? { id: refusal, said: problem } : undefined}
        >
          <Button small onClick={() => void showInterception().catch(() => {})}>
            {t("interceptChoose")}
          </Button>
          <Switch
            on={now.on}
            label={t("interceptLine")}
            describedBy={problem ? refusal : undefined}
            onChange={(on) => void change(setInterception(on))}
          />
        </Line>
      </Card>
    </Section>
  );
}
