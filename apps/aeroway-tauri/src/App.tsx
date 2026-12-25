import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useMemo, useState } from "react";
import { api, type Snapshot, type Strategy, type TestProgress } from "./api";

type Page = "home" | "strategies" | "test" | "lists" | "service" | "settings";

const NAV: { id: Page; label: string }[] = [
  { id: "home", label: "Главная" },
  { id: "strategies", label: "Стратегии" },
  { id: "test", label: "Тест стратегий" },
  { id: "lists", label: "Списки" },
  { id: "service", label: "Сервис" },
  { id: "settings", label: "Настройки" },
];

export default function App() {
  const [page, setPage] = useState<Page>(() => {
    const value = new URLSearchParams(window.location.search).get("page");
    return (["home", "strategies", "test", "lists", "service", "settings"] as Page[]).includes(value as Page)
      ? (value as Page)
      : "home";
  });
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [selected, setSelected] = useState("general");
  const [toasts, setToasts] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);

  const toast = (text: string) => {
    setToasts((prev) => [...prev, text]);
    window.setTimeout(() => setToasts((prev) => prev.slice(1)), 2800);
  };

  const refresh = async () => {
    const next = await api.snapshot();
    setSnap(next);
    setSelected((cur) => cur || next.settings.last_strategy);
  };

  useEffect(() => {
    refresh().catch((err) => toast(String(err)));
    const timer = window.setInterval(() => {
      api.snapshot().then(setSnap).catch(() => undefined);
    }, 1200);
    return () => window.clearInterval(timer);
  }, []);

  const selectedStrategy = useMemo(
    () => snap?.strategies.find((s) => s.id === selected) ?? snap?.strategies[0],
    [snap, selected],
  );

  const toggleConnect = async () => {
    if (!snap) return;
    setBusy(true);
    try {
      if (snap.bypass.running) {
        await api.stop();
        toast("Обход остановлен");
      } else {
        await api.start(selectedStrategy?.id ?? selected);
        toast(`Запущена стратегия ${selectedStrategy?.name ?? selected}`);
      }
      await refresh();
    } catch (err) {
      toast(String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <img src="/icon.png" alt="Aeroway" />
          <div>
            <h1>Aeroway</h1>
            <p>Автор: Niko</p>
          </div>
        </div>
        {NAV.map((item) => (
          <button
            key={item.id}
            className={`nav-btn ${page === item.id ? "active" : ""}`}
            onClick={() => setPage(item.id)}
          >
            {item.label}
          </button>
        ))}
        <div className="status-card">
          <span className={`status-dot ${snap?.bypass.running ? "on" : ""}`} />
          {snap?.bypass.running ? `Работает — ${snap.bypass.strategy_name}` : "Остановлен"}
          <div>v{snap?.version ?? "3.0.0"} · winws2</div>
        </div>
      </aside>
      <main className="content">
        <AnimatePresence mode="wait">
          <motion.div
            key={page}
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -6 }}
            transition={{ duration: 0.16 }}
            style={{ opacity: 1 }}
          >
            {page === "home" && snap && (
              <HomePage
                snap={snap}
                selected={selectedStrategy}
                busy={busy}
                onSelect={setSelected}
                onToggle={toggleConnect}
                onAutostart={async (enabled) => {
                  await api.setAutostart(enabled);
                  toast(enabled ? "Автозапуск включён" : "Автозапуск выключен");
                  await refresh();
                }}
              />
            )}
            {page === "strategies" && snap && (
              <StrategiesPage
                strategies={snap.strategies}
                selected={selected}
                onSelect={setSelected}
                onApply={async (id) => {
                  await api.start(id);
                  toast("Стратегия применена");
                  await refresh();
                }}
              />
            )}
            {page === "test" && snap && (
              <TestPage
                strategies={snap.strategies}
                progress={snap.test}
                onRefresh={refresh}
                toast={toast}
              />
            )}
            {page === "lists" && snap && <ListsPage names={snap.lists.map((l) => l.name)} toast={toast} />}
            {page === "service" && snap && (
              <ServicePage snap={snap} toast={toast} onRefresh={refresh} />
            )}
            {page === "settings" && snap && (
              <SettingsPage snap={snap} toast={toast} onRefresh={refresh} />
            )}
          </motion.div>
        </AnimatePresence>
      </main>
      <div className="toast-wrap">
        {toasts.map((text) => (
          <motion.div key={text} className="toast" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }}>
            {text}
          </motion.div>
        ))}
      </div>
    </div>
  );
}

function HomePage(props: {
  snap: Snapshot;
  selected?: Strategy;
  busy: boolean;
  onSelect: (id: string) => void;
  onToggle: () => void;
  onAutostart: (enabled: boolean) => void;
}) {
  const running = props.snap.bypass.running;
  return (
    <section className="home">
      <h2 className="page-title">Aeroway</h2>
      <p className="page-sub">Выберите стратегию и нажмите кнопку подключения</p>
      <div className="strategy-row">
        {props.snap.strategies.slice(0, 6).map((strategy) => (
          <button
            key={strategy.id}
            className={`chip ${props.selected?.id === strategy.id ? "selected" : ""}`}
            onClick={() => props.onSelect(strategy.id)}
          >
            {strategy.name}
          </button>
        ))}
      </div>
      <motion.button
        className={`connect ${running ? "stop" : ""}`}
        onClick={props.onToggle}
        disabled={props.busy}
        animate={{ scale: running ? [1, 1.03, 1] : 1 }}
        transition={{ repeat: running ? Infinity : 0, duration: 1.8 }}
      >
        {running ? "ОСТАНОВИТЬ" : "ПОДКЛЮЧИТЬ"}
      </motion.button>
      <label className="row" style={{ gap: 10 }}>
        <span>Автозапуск</span>
        <button
          className={`switch ${props.snap.settings.autostart ? "on" : ""}`}
          onClick={() => props.onAutostart(!props.snap.settings.autostart)}
        >
          <i />
        </button>
      </label>
    </section>
  );
}

function StrategiesPage(props: {
  strategies: Strategy[];
  selected: string;
  onSelect: (id: string) => void;
  onApply: (id: string) => void;
}) {
  return (
    <section>
      <h2 className="page-title">Стратегии</h2>
      <p className="page-sub">Готовые конфиги Flowseal 2.0.0 и личная стратегия Niko_ALT11 на winws2.</p>
      <div className="grid two">
        {props.strategies.map((strategy) => (
          <article key={strategy.id} className="card">
            <div className="row">
              <strong>{strategy.name}</strong>
              {strategy.personal && <span className="pill personal">личная</span>}
              {strategy.recommended && !strategy.personal && <span className="pill">рекомендуем</span>}
            </div>
            <p className="muted">{strategy.description}</p>
            <div className="row">
              <button className="btn secondary" onClick={() => props.onSelect(strategy.id)}>
                Выбрать
              </button>
              <button className="btn" onClick={() => props.onApply(strategy.id)}>
                Применить
              </button>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}

function TestPage(props: {
  strategies: Strategy[];
  progress: TestProgress;
  onRefresh: () => Promise<void>;
  toast: (text: string) => void;
}) {
  const [mode, setMode] = useState<"quick" | "full">("quick");
  const [picked, setPicked] = useState<string[]>([]);
  const percent = props.progress.total
    ? Math.round((props.progress.current_index / props.progress.total) * 100)
    : 0;

  const toggle = (id: string) => {
    setPicked((cur) => (cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id]));
  };

  return (
    <section>
      <h2 className="page-title">Тест стратегий</h2>
      <p className="page-sub">Прямые HTTPS/TLS-проверки и ping без PowerShell и bat-файлов.</p>
      <div className="card" style={{ marginBottom: 16 }}>
        <div className="row">
          <div>
            <button className={`btn ${mode === "quick" ? "" : "secondary"}`} onClick={() => setMode("quick")}>
              Быстрый тест
            </button>{" "}
            <button className={`btn ${mode === "full" ? "" : "secondary"}`} onClick={() => setMode("full")}>
              Полный тест
            </button>
          </div>
          <div>
            <button
              className="btn"
              disabled={props.progress.running}
              onClick={async () => {
                props.toast("Тест запущен");
                await api.runTest(mode, picked);
                await props.onRefresh();
              }}
            >
              Запустить
            </button>{" "}
            <button
              className="btn danger"
              onClick={async () => {
                await api.cancelTest();
                props.toast("Остановка теста");
                await props.onRefresh();
              }}
            >
              Стоп
            </button>
          </div>
        </div>
        <div style={{ marginTop: 14 }}>
          <div className="progress">
            <span style={{ width: `${percent}%` }} />
          </div>
          <p className="muted">
            {props.progress.running
              ? `Сейчас: ${props.progress.current_strategy ?? "подготовка"} (${props.progress.current_index}/${props.progress.total})`
              : props.progress.message || "Тест ещё не запускался"}
          </p>
        </div>
        <div className="strategy-row" style={{ justifyContent: "flex-start", marginTop: 8 }}>
          {props.strategies.map((strategy) => (
            <label key={strategy.id} className="chip">
              <input
                type="checkbox"
                checked={picked.includes(strategy.id)}
                onChange={() => toggle(strategy.id)}
              />{" "}
              {strategy.name}
            </label>
          ))}
        </div>
      </div>
      <div className="card">
        <table>
          <thead>
            <tr>
              <th>Стратегия</th>
              <th>Сервисы</th>
              <th>Пинг</th>
              <th>Очки</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {props.progress.results.map((row) => (
              <tr key={row.strategy_id}>
                <td>{row.strategy_name}</td>
                <td>
                  {row.checks.map((check) => (
                    <span key={check.key} className={`badge ${check.ok ? "ok" : "fail"}`} style={{ marginRight: 6 }}>
                      {check.group}: {check.ok ? "OK" : "нет"}
                    </span>
                  ))}
                </td>
                <td>{row.avg_latency_ms != null ? `${row.avg_latency_ms} мс` : "—"}</td>
                <td>{row.score}</td>
                <td>
                  <button
                    className="btn"
                    onClick={async () => {
                      await api.start(row.strategy_id);
                      props.toast(`Применена ${row.strategy_name}`);
                    }}
                  >
                    Применить
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function ListsPage(props: { names: string[]; toast: (text: string) => void }) {
  const [name, setName] = useState(props.names[0] ?? "list-general-user.txt");
  const [text, setText] = useState("");
  useEffect(() => {
    api.readList(name).then(setText).catch((err) => props.toast(String(err)));
  }, [name]);
  return (
    <section>
      <h2 className="page-title">Списки</h2>
      <p className="page-sub">Пользовательские домены и исключения можно править здесь.</p>
      <div className="card">
        <select value={name} onChange={(e) => setName(e.target.value)}>
          {props.names.map((item) => (
            <option key={item}>{item}</option>
          ))}
        </select>
        <textarea rows={16} value={text} onChange={(e) => setText(e.target.value)} style={{ marginTop: 12 }} />
        <button
          className="btn"
          style={{ marginTop: 12 }}
          onClick={async () => {
            await api.writeList(name, text);
            props.toast("Список сохранён");
          }}
        >
          Сохранить
        </button>
      </div>
    </section>
  );
}

function ServicePage(props: { snap: Snapshot; toast: (text: string) => void; onRefresh: () => Promise<void> }) {
  const [diag, setDiag] = useState<string>("");
  return (
    <section>
      <h2 className="page-title">Сервис</h2>
      <p className="page-sub">Системные параметры обхода, служба Windows и диагностика.</p>
      <div className="grid two">
        <article className="card">
          <h3>YouTube WS</h3>
          <p className="muted">Режим применяется при следующем запуске обхода. По умолчанию ws-disorder.</p>
          <select
            value={props.snap.youtube_ws}
            onChange={async (e) => {
              await api.setYoutubeWs(e.target.value);
              props.toast("Режим YouTube WS сохранён");
              await props.onRefresh();
            }}
          >
            <option value="disabled">disabled</option>
            <option value="ws-fake">ws-fake</option>
            <option value="ws-disorder">ws-disorder</option>
            <option value="ws-disorder2">ws-disorder2</option>
          </select>
        </article>
        <article className="card">
          <div className="row">
            <div>
              <h3>Скрыть WinDivert от античита</h3>
              <p className="muted">Служба Monkey из пакета bol-van. По умолчанию выключено.</p>
            </div>
            <button
              className={`switch ${props.snap.hide_windivert ? "on" : ""}`}
              onClick={async () => {
                await api.setHideWinDivert(!props.snap.hide_windivert);
                props.toast("Настройка WinDivert обновлена");
                await props.onRefresh();
              }}
            >
              <i />
            </button>
          </div>
        </article>
        <article className="card">
          <div className="row">
            <div>
              <h3>Служба Windows</h3>
              <p className="muted">Запускать winws2 как службу zapret вместо обычного процесса.</p>
            </div>
            <button
              className={`switch ${props.snap.settings.run_as_service ? "on" : ""}`}
              onClick={async () => {
                await api.setRunAsService(!props.snap.settings.run_as_service);
                await props.onRefresh();
              }}
            >
              <i />
            </button>
          </div>
        </article>
        <article className="card">
          <h3>Диагностика</h3>
          <p className="muted">Проверка winws2, списков, Lua и прав администратора.</p>
          <button
            className="btn secondary"
            onClick={async () => {
              const report = await api.diagnostics();
              setDiag(JSON.stringify(report, null, 2));
            }}
          >
            Запустить диагностику
          </button>
          {diag && <pre className="muted">{diag}</pre>}
        </article>
      </div>
    </section>
  );
}

function SettingsPage(props: { snap: Snapshot; toast: (text: string) => void; onRefresh: () => Promise<void> }) {
  return (
    <section>
      <h2 className="page-title">Настройки</h2>
      <p className="page-sub">Обновления, автозапуск и сведения о программе.</p>
      <div className="grid two">
        <article className="card">
          <h3>Автозапуск с Windows</h3>
          <button
            className={`switch ${props.snap.settings.autostart ? "on" : ""}`}
            onClick={async () => {
              await api.setAutostart(!props.snap.settings.autostart);
              await props.onRefresh();
            }}
          >
            <i />
          </button>
        </article>
        <article className="card">
          <h3>Обновления</h3>
          <p className="muted">Проверка через update.json. Установка только после вашего решения.</p>
          <button
            className="btn"
            onClick={async () => {
              const update = await api.checkUpdate();
              props.toast(update ? `Доступна версия ${update.version}` : "Установлена актуальная версия");
            }}
          >
            Проверить обновления
          </button>
        </article>
        <article className="card">
          <h3>О программе</h3>
          <p>Aeroway {props.snap.version}</p>
          <p className="muted">Движок winws2, стратегии Flowseal {props.snap.flowseal}</p>
        </article>
      </div>
    </section>
  );
}
