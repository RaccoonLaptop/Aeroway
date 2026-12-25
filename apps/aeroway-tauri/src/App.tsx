import { AnimatePresence, motion } from "framer-motion";
import {
  Activity,
  FolderOpen,
  Home,
  Layers,
  Play,
  Search,
  Settings,
  Shield,
  Square,
  TestTube2,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, type Snapshot, type Strategy, type TestProgress } from "./api";

type Page = "home" | "strategies" | "test" | "lists" | "service" | "settings";
type Filter = "all" | "recommended" | "personal";

const NAV: { id: Page; label: string; icon: typeof Home }[] = [
  { id: "home", label: "Главная", icon: Home },
  { id: "strategies", label: "Стратегии", icon: Layers },
  { id: "test", label: "Тест стратегий", icon: TestTube2 },
  { id: "lists", label: "Списки", icon: FolderOpen },
  { id: "service", label: "Сервис", icon: Shield },
  { id: "settings", label: "Настройки", icon: Settings },
];

const CHECK_SERVICES = ["Discord", "YouTube", "Google", "Cloudflare", "DNS"];

function matchesQuery(strategy: Strategy, query: string) {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return `${strategy.name} ${strategy.description} ${strategy.tags.join(" ")}`.toLowerCase().includes(q);
}

function applyFilter(strategies: Strategy[], filter: Filter, query: string) {
  return strategies.filter((strategy) => {
    if (filter === "recommended" && !strategy.recommended) return false;
    if (filter === "personal" && !strategy.personal) return false;
    return matchesQuery(strategy, query);
  });
}

export default function App() {
  const [page, setPage] = useState<Page>(() => {
    const value = new URLSearchParams(window.location.search).get("page");
    return (["home", "strategies", "test", "lists", "service", "settings"] as Page[]).includes(value as Page)
      ? (value as Page)
      : "home";
  });
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [selected, setSelected] = useState("niko-alt11");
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
        {NAV.map((item) => {
          const Icon = item.icon;
          return (
            <button
              key={item.id}
              className={`nav-btn ${page === item.id ? "active" : ""}`}
              onClick={() => setPage(item.id)}
            >
              <Icon size={18} />
              <span>{item.label}</span>
            </button>
          );
        })}
        <div className="status-card">
          <div className="status-line">
            <span className={`status-dot ${snap?.bypass.running ? "on" : ""}`} />
            {snap?.bypass.running ? "Работает" : "Остановлен"}
          </div>
          <div className="status-meta">
            {snap?.bypass.strategy_name ?? selectedStrategy?.name ?? "Стратегия не выбрана"}
          </div>
          <div className="status-meta">v{snap?.version ?? "3.0.0"} · winws2</div>
        </div>
      </aside>
      <main className="content">
        <AnimatePresence mode="wait">
          <motion.div
            key={page}
            className="page"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -6 }}
            transition={{ duration: 0.16 }}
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
                activeId={snap.bypass.strategy_id}
                onSelect={setSelected}
                onApply={async (id) => {
                  await api.start(id);
                  toast("Стратегия применена");
                  await refresh();
                }}
              />
            )}
            {page === "test" && snap && (
              <TestPage strategies={snap.strategies} progress={snap.test} onRefresh={refresh} toast={toast} />
            )}
            {page === "lists" && snap && <ListsPage names={snap.lists.map((l) => l.name)} toast={toast} />}
            {page === "service" && snap && <ServicePage snap={snap} toast={toast} onRefresh={refresh} />}
            {page === "settings" && snap && <SettingsPage snap={snap} toast={toast} onRefresh={refresh} />}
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
  const [query, setQuery] = useState("");
  const running = props.snap.bypass.running;
  const visible = applyFilter(props.snap.strategies, "all", query);
  return (
    <section className="home-layout">
      <div className="home-hero">
        <h2 className="page-title">Подключение</h2>
        <p className="page-sub">Выберите любую стратегию из полного каталога и запустите обход одной кнопкой.</p>
        <motion.button
          className={`connect ${running ? "stop" : ""}`}
          onClick={props.onToggle}
          disabled={props.busy}
          animate={{ scale: running ? [1, 1.03, 1] : [1, 1.015, 1] }}
          transition={{ repeat: Infinity, duration: running ? 1.8 : 2.4 }}
        >
          {running ? "ОСТАНОВИТЬ" : "ПОДКЛЮЧИТЬ"}
        </motion.button>
        <label className="autostart-row">
          <span>Автозапуск</span>
          <button
            className={`switch ${props.snap.settings.autostart ? "on" : ""}`}
            onClick={() => props.onAutostart(!props.snap.settings.autostart)}
          >
            <i />
          </button>
        </label>
      </div>
      <div className="mini-grid">
        <article className="mini-card">
          <span>Активная стратегия</span>
          <strong>{props.snap.bypass.strategy_name ?? props.selected?.name ?? "—"}</strong>
        </article>
        <article className="mini-card">
          <span>Режим</span>
          <strong>{props.snap.settings.run_as_service ? "Служба" : "Процесс"}</strong>
        </article>
        <article className="mini-card">
          <span>YouTube WS</span>
          <strong>{props.snap.youtube_ws}</strong>
        </article>
        <article className="mini-card">
          <span>Monkey</span>
          <strong>{props.snap.hide_windivert ? "Вкл" : "Выкл"}</strong>
        </article>
      </div>
      <div className="card picker-card">
        <div className="toolbar">
          <div className="search">
            <Search size={16} />
            <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Поиск стратегии" />
          </div>
          <span className="muted">Всего: {props.snap.strategies.length}</span>
        </div>
        <div className="strategy-scroll">
          {visible.map((strategy) => (
            <button
              key={strategy.id}
              className={`strategy-pick ${props.selected?.id === strategy.id ? "selected" : ""}`}
              onClick={() => props.onSelect(strategy.id)}
            >
              <span>{strategy.name}</span>
              {strategy.personal && <em className="pill personal">Личная</em>}
              {strategy.recommended && !strategy.personal && <em className="pill">рекомендуем</em>}
            </button>
          ))}
        </div>
      </div>
    </section>
  );
}

function StrategiesPage(props: {
  strategies: Strategy[];
  selected: string;
  activeId: string | null;
  onSelect: (id: string) => void;
  onApply: (id: string) => void;
}) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const visible = applyFilter(props.strategies, filter, query);
  return (
    <section className="fill-page">
      <h2 className="page-title">Стратегии</h2>
      <p className="page-sub">Полный каталог Flowseal 2.0.0 и личная стратегия Niko_ALT11 на winws2.</p>
      <div className="toolbar">
        <div className="search">
          <Search size={16} />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Поиск по названию или описанию" />
        </div>
        <div className="filters">
          <button className={`chip-btn ${filter === "all" ? "on" : ""}`} onClick={() => setFilter("all")}>
            Все ({props.strategies.length})
          </button>
          <button className={`chip-btn ${filter === "recommended" ? "on" : ""}`} onClick={() => setFilter("recommended")}>
            Рекомендуемые
          </button>
          <button className={`chip-btn ${filter === "personal" ? "on" : ""}`} onClick={() => setFilter("personal")}>
            Личные
          </button>
        </div>
      </div>
      <div className="cards-scroll">
        <div className="grid two">
          {visible.map((strategy) => (
            <article
              key={strategy.id}
              className={`card ${props.activeId === strategy.id || props.selected === strategy.id ? "active-card" : ""}`}
            >
              <div className="row">
                <strong>{strategy.name}</strong>
                {strategy.personal && <span className="pill personal">Личная</span>}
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
  const [query, setQuery] = useState("");
  const percent = props.progress.total ? Math.round((props.progress.current_index / props.progress.total) * 100) : 0;
  const visible = props.strategies.filter((s) => matchesQuery(s, query));

  const toggle = (id: string) => {
    setPicked((cur) => (cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id]));
  };

  return (
    <section className="fill-page">
      <h2 className="page-title">Тест стратегий</h2>
      <p className="page-sub">Прямые HTTPS/TLS-проверки и ping без PowerShell и bat-файлов.</p>
      <div className="card control-bar">
        <div className="filters">
          <button className={`chip-btn ${mode === "quick" ? "on" : ""}`} onClick={() => setMode("quick")}>
            Быстрый тест
          </button>
          <button className={`chip-btn ${mode === "full" ? "on" : ""}`} onClick={() => setMode("full")}>
            Полный тест
          </button>
        </div>
        <div className="filters">
          <button
            className="btn"
            disabled={props.progress.running}
            onClick={async () => {
              props.toast("Тест запущен");
              await api.runTest(mode, picked);
              await props.onRefresh();
            }}
          >
            <Play size={16} /> Запустить тест
          </button>
          <button
            className="btn danger"
            onClick={async () => {
              await api.cancelTest();
              props.toast("Остановка теста");
              await props.onRefresh();
            }}
          >
            <Square size={14} /> Стоп
          </button>
        </div>
        <div className="progress-wrap">
          <div className="progress">
            <span style={{ width: `${percent}%` }} />
          </div>
          <strong>{percent}%</strong>
          <span className="muted">
            {props.progress.running
              ? `Сейчас: ${props.progress.current_strategy ?? "подготовка"}`
              : props.progress.message || "Тест ещё не запускался"}
          </span>
        </div>
      </div>
      <div className="test-grid">
        <aside className="card test-side">
          <div className="search">
            <Search size={16} />
            <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Поиск стратегии" />
          </div>
          <div className="filters">
            <button className="chip-btn" onClick={() => setPicked(props.strategies.map((s) => s.id))}>
              Все
            </button>
            <button
              className="chip-btn"
              onClick={() => setPicked(props.strategies.filter((s) => s.recommended || s.personal).map((s) => s.id))}
            >
              Популярные
            </button>
            <button className="chip-btn" onClick={() => setPicked([])}>
              Сбросить
            </button>
          </div>
          <p className="muted">Выбрано: {picked.length} из {props.strategies.length}</p>
          <div className="check-scroll">
            {visible.map((strategy) => (
              <label key={strategy.id} className="check-row">
                <input type="checkbox" checked={picked.includes(strategy.id)} onChange={() => toggle(strategy.id)} />
                <span>{strategy.name}</span>
              </label>
            ))}
          </div>
        </aside>
        <div className="card test-main">
          {props.progress.results.length === 0 ? (
            <div className="empty-test">
              <Activity size={28} />
              <h3>Результаты появятся здесь</h3>
              <p className="muted">Проверяются сервисы:</p>
              <div className="service-pills">
                {CHECK_SERVICES.map((name) => (
                  <span key={name} className="pill">
                    {name}
                  </span>
                ))}
              </div>
              <p className="muted">Отметьте стратегии слева или запустите быстрый тест по рекомендуемым.</p>
            </div>
          ) : (
            <table>
              <thead>
                <tr>
                  <th>Стратегия</th>
                  <th>Сервисы</th>
                  <th>Пинг</th>
                  <th>Оценка</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {props.progress.results.map((row) => (
                  <tr key={row.strategy_id}>
                    <td>{row.strategy_name}</td>
                    <td>
                      {row.checks.map((check) => (
                        <span key={check.key} className={`badge ${check.ok ? "ok" : "fail"}`}>
                          {check.group}: {check.ok ? "OK" : "нет"}
                        </span>
                      ))}
                    </td>
                    <td>{row.avg_latency_ms != null ? `${row.avg_latency_ms} мс` : "—"}</td>
                    <td>
                      <div className="score">
                        <div className="score-bar">
                          <span style={{ width: `${Math.max(8, Math.min(100, row.score / 4))}%` }} />
                        </div>
                        {row.score}
                      </div>
                    </td>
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
          )}
        </div>
      </div>
    </section>
  );
}

function ListsPage(props: { names: string[]; toast: (text: string) => void }) {
  const [name, setName] = useState(props.names[0] ?? "list-general-user.txt");
  const [text, setText] = useState("");
  const [saved, setSaved] = useState("");
  const [query, setQuery] = useState("");
  useEffect(() => {
    api
      .readList(name)
      .then((value) => {
        setText(value);
        setSaved(value);
      })
      .catch((err) => props.toast(String(err)));
  }, [name]);
  const visibleNames = props.names.filter((item) => item.toLowerCase().includes(query.toLowerCase()));
  const lines = text.split(/\r?\n/).filter((line) => line.trim().length > 0).length;
  return (
    <section className="fill-page">
      <h2 className="page-title">Списки</h2>
      <p className="page-sub">Пользовательские домены и исключения можно править здесь.</p>
      <div className="search">
        <Search size={16} />
        <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Поиск файла списка" />
      </div>
      <div className="tabs">
        {visibleNames.map((item) => (
          <button key={item} className={`chip-btn ${name === item ? "on" : ""}`} onClick={() => setName(item)}>
            {item}
          </button>
        ))}
      </div>
      <div className="card editor-card">
        <div className="row">
          <strong>{name}</strong>
          <span className="muted">Строк: {lines}</span>
        </div>
        <textarea className="mono" rows={16} value={text} onChange={(e) => setText(e.target.value)} />
        <div className="filters">
          <button
            className="btn"
            onClick={async () => {
              await api.writeList(name, text);
              setSaved(text);
              props.toast("Список сохранён");
            }}
          >
            Сохранить
          </button>
          <button className="btn secondary" onClick={() => setText(saved)}>
            Сбросить
          </button>
        </div>
      </div>
    </section>
  );
}

function ServicePage(props: { snap: Snapshot; toast: (text: string) => void; onRefresh: () => Promise<void> }) {
  const [diag, setDiag] = useState<string>("");
  return (
    <section className="fill-page">
      <h2 className="page-title">Сервис</h2>
      <p className="page-sub">Системные параметры обхода, служба Windows и диагностика.</p>
      <div className="service-grid">
        <article className="card">
          <div className="row">
            <h3>YouTube WS</h3>
            <span className={`pill ${props.snap.youtube_ws === "disabled" ? "" : "personal"}`}>
              {props.snap.youtube_ws === "disabled" ? "Выкл" : "Вкл"}
            </span>
          </div>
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
            <span className={`pill ${props.snap.hide_windivert ? "personal" : ""}`}>
              {props.snap.hide_windivert ? "Вкл" : "Выкл"}
            </span>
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
            <span className={`pill ${props.snap.settings.run_as_service ? "personal" : ""}`}>
              {props.snap.settings.run_as_service ? "Вкл" : "Выкл"}
            </span>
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
        <article className="card diag-card">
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
          <pre className="diag-panel">{diag || "Нажмите кнопку, чтобы увидеть результат проверки."}</pre>
        </article>
      </div>
    </section>
  );
}

function SettingsPage(props: { snap: Snapshot; toast: (text: string) => void; onRefresh: () => Promise<void> }) {
  const [updateText, setUpdateText] = useState("Проверка ещё не запускалась.");
  return (
    <section className="fill-page">
      <h2 className="page-title">Настройки</h2>
      <p className="page-sub">Обновления, автозапуск и сведения о программе.</p>
      <div className="grid two">
        <article className="card">
          <div className="row">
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
          </div>
        </article>
        <article className="card">
          <h3>Сворачивание в трей</h3>
          <p className="muted">
            При закрытии или сворачивании окно выгружается, в фоне остаётся лёгкий процесс. Клик по значку в трее снова
            открывает интерфейс.
          </p>
        </article>
        <article className="card">
          <h3>Обновления</h3>
          <p className="muted">Проверка через update.json. Установка только после вашего решения.</p>
          <button
            className="btn"
            onClick={async () => {
              const update = await api.checkUpdate();
              const text = update ? `Доступна версия ${update.version}` : "Установлена актуальная версия";
              setUpdateText(text);
              props.toast(text);
            }}
          >
            Проверить обновления
          </button>
          <div className="mini-card" style={{ marginTop: 12 }}>
            <span>Текущая версия</span>
            <strong>Aeroway {props.snap.version}</strong>
            <p className="muted">{updateText}</p>
          </div>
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
