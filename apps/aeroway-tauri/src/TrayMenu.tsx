import { useEffect, useRef, useState } from "react";
import { api, type Snapshot } from "./api";

export function TrayMenu() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [error, setError] = useState("");
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const openRef = useRef(false);
  openRef.current = open;

  const refresh = () => {
    api.snapshot().then(setSnap).catch((err) => setError(String(err)));
  };

  useEffect(() => {
    refresh();
    const timer = window.setInterval(refresh, 500);
    const onBlur = () => {
      void api.hideTrayMenu();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      if (openRef.current) {
        setOpen(false);
        return;
      }
      void api.hideTrayMenu();
    };
    window.addEventListener("blur", onBlur);
    window.addEventListener("keydown", onKey);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("blur", onBlur);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  useEffect(() => {
    const node = rootRef.current;
    if (!node) return;
    const height = Math.ceil(node.scrollHeight) + 8;
    void api.resizeTrayMenu(280, height);
  }, [snap, error, open]);

  const running = Boolean(snap?.bypass.running);
  const selected = snap?.settings.last_strategy ?? "";
  const selectedName = snap?.strategies.find((item) => item.id === selected)?.name ?? "Не выбрана";

  const run = async (action: () => Promise<void>) => {
    try {
      setError("");
      await action();
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="tray-menu" ref={rootRef}>
      <div className="tray-status">
        <span className={`status-dot ${running ? "on" : ""}`} />
        <strong>{running ? "Подключено" : "Отключено"}</strong>
      </div>
      <div className="tray-label">
        Стратегия
        <div className={`tray-select ${open ? "open" : ""}`}>
          <button className="tray-select-btn" onClick={() => setOpen((value) => !value)}>
            <span>{selectedName}</span>
            <span className="tray-select-arrow">{open ? "▴" : "▾"}</span>
          </button>
          {open && (
            <div className="tray-select-list">
              {(snap?.strategies ?? []).map((strategy) => (
                <button
                  key={strategy.id}
                  className={`tray-select-option ${strategy.id === selected ? "on" : ""}`}
                  onClick={() => {
                    void run(async () => {
                      await api.selectStrategy(strategy.id);
                      await api.hideTrayMenu();
                    });
                  }}
                >
                  {strategy.name}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      <div className="tray-sep" />
      <button
        className="tray-btn"
        onClick={() =>
          void run(async () => {
            if (!snap) return;
            if (running) await api.stop();
            else await api.start(snap.settings.last_strategy);
            await api.hideTrayMenu();
          })
        }
      >
        {running ? "⏹ Остановить обход" : "▶ Запустить обход"}
      </button>
      <button
        className="tray-btn"
        onClick={() =>
          void run(async () => {
            await api.showMain();
            await api.hideTrayMenu();
          })
        }
      >
        Открыть Aeroway
      </button>
      <div className="tray-sep" />
      <button className="tray-btn danger" onClick={() => void run(async () => api.quitApp())}>
        Выход
      </button>
      {error && <p className="tray-error">{error}</p>}
    </div>
  );
}
