import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { TrayMenu } from "./TrayMenu";
import "./styles.css";

const tray = new URLSearchParams(window.location.search).get("window") === "tray";
if (tray) {
  document.documentElement.classList.add("tray-root", "tray-mode");
  document.body.classList.add("tray-root", "tray-mode");
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {tray ? <TrayMenu /> : <App />}
  </React.StrictMode>,
);
