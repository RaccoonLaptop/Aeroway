import { useEffect, useState } from "react";
import { api, type Snapshot } from "./api";

export function TrayMenu() {
  const [snap, setSnap] = useState<Snapshot | null>(null);

  useEffect(() => {
    const refresh = () => {
      api.snapshot().then(setSnap).catch(() => undefined);
    };
    refresh();
    const timer = window.setInterval(refresh, 500);
    const onBlur = () => {
      void api.hideTrayMenu();
    };
    window.addEventListener("blur", onBlur);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  const running = Boolean(snap?.bypass.running);
  const strategy = snap?.bypass.strategy_name ?? snap?.strategies.find((item) => item.id === snap.settings.last_strategy)?.name ?? "Стратегия не выбрана";

  return (
    <div className="tray-menu">
      <div className="tray-status">
        <span className={`status-dot ${running ? "on" : ""}`} />
        <strong>{running ? "Подключено" : "Отключено"}</strong>
      </div>
      <p className="tray-strategy">{strategy}</p>
      <button
        className="tray-btn"
        onClick={async () => {
          if (!snap) return;
          if (running) await api.stop();
          else await api.start(snap.settings.last_strategy);
          setSnap(await api.snapshot());
        }}
      >
        {running ? "Выключить" : "Включить"}
      </button>
      <button
        className="tray-btn"
        onClick={async () => {
          await api.showMain();
          await api.hideTrayMenu();
        }}
      >
        Открыть Aeroway
      </button>
      <button className="tray-btn danger" onClick={() => void api.quitApp()}>
        Выход
      </button>
    </div>
  );
}
