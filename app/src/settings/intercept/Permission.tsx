import { useEffect, useLayoutEffect, useRef } from "react";
import { useWords } from "../../i18n";
import { openPermission } from "../../intercept";
import KeepFocus from "../KeepFocus";
import { useTell } from "../Live";
import { Button, Notice, Text } from "../parts";

/// While the system does not let TaBear look at other apps: what is missing, and the way to it.
export default function Permission({
  missing,
  seek,
}: Readonly<{
  missing: boolean;
  /// Brings it into view, for whoever just turned this on further up the page.
  seek?: boolean;
}>) {
  const t = useWords();
  const tell = useTell();
  const title = t("interceptPermissionTitle");
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (missing && seek) box.current?.scrollIntoView?.({ block: "nearest" });
  }, [missing, seek]);
  useEffect(() => {
    if (!missing) return;
    tell(title);
    return () => tell("");
  }, [missing, tell, title]);
  return (
    <KeepFocus>
      {missing && (
        <div ref={box}>
          <Notice title={title}>
            <Text kind="text" className="mt-1">
              {t("interceptPermissionBody")}
            </Text>
            <Button
              kind="primary"
              small
              className="mt-2.5"
              onClick={() => void openPermission().catch(() => {})}
            >
              {t("interceptPermissionGo")}
            </Button>
          </Notice>
        </div>
      )}
    </KeepFocus>
  );
}
