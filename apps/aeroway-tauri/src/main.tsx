import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { TrayMenu } from "./TrayMenu";
import "./styles.css";

const tray = new URLSearchParams(window.location.search).get("window") === "tray";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {tray ? <TrayMenu /> : <App />}
  </React.StrictMode>,
);
