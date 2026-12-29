import React from "react";
import ReactDOM from "react-dom/client";
import { turnStrayDropsAway } from "./drops";
import { wear, wearDesktop } from "./platform";
import Settings from "./Settings";
import InterceptWindow from "./settings/intercept/Window";
import { follow } from "./theme";
import Welcome from "./Welcome";
import "./index.css";

follow();
turnStrayDropsAway();
wear(document.documentElement);
void wearDesktop(document.documentElement);

/// Which of the windows this one is.
function Page() {
  if (window.location.hash === "#welcome") return <Welcome />;
  if (window.location.hash === "#intercept") return <InterceptWindow />;
  return <Settings />;
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Page />
  </React.StrictMode>,
);
