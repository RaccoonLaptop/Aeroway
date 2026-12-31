import { AnimatePresence, motion } from "framer-motion";
import {
  Activity,
  FolderOpen,
  Heart,
  Home,
  Layers,
  Power,
  Pencil,
  Plus,
  Search,
  Send,
  Settings,
  Shield,
  TestTube2,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import {
  api,
  type Snapshot,
  type Strategy,
  type StrategyTestResult,
  type TestMode,
  type TestProgress,
} from "./api";
import { HomeBackdrop } from "./homeBackdrop";

type Page = "home" | "strategies" | "test" | "lists" | "service" | "settings";
type Filter = "all" | "top" | "personal";

const NAV: { id: Page; label: string; icon: typeof Home }[] = [
  { id: "home", label: "Главная", icon: Home },
  { id: "strategies", label: "Стратегии", icon: Layers },
  { id: "test", label: "Тест стратегий", icon: TestTube2 },
  { id: "lists", label: "Списки", icon: FolderOpen },
  { id: "service", label: "Сервис", icon: Shield },
  { id: "settings", label: "Настройки", icon: Settings },
];

const CHECK_SERVICES = ["Discord", "YouTube", "Google", "Cloudflare", "DNS"];

function GithubMark({ size = 16 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M12 .3C5.37.3 0 5.67 0 12.3c0 5.3 3.44 9.8 8.21 11.39.6.11.82-.26.82-.58 0-.28-.01-1.04-.02-2.04-3.34.73-4.04-1.61-4.04-1.61-.55-1.39-1.34-1.76-1.34-1.76-1.09-.74.08-.73.08-.73 1.2.09 1.84 1.24 1.84 1.24 1.07 1.83 2.81 1.3 3.49 1 .1-.78.42-1.31.76-1.61-2.66-.3-5.47-1.33-5.47-5.93 0-1.31.47-2.38 1.24-3.22-.13-.3-.54-1.52.12-3.18 0 0 1-.32 3.3 1.23a11.5 11.5 0 0 1 6 0c2.28-1.55 3.29-1.23 3.29-1.23.66 1.66.25 2.88.12 3.18.77.84 1.23 1.91 1.23 3.22 0 4.61-2.8 5.63-5.47 5.92.43.37.81 1.1.81 2.22 0 1.61-.01 2.9-.01 3.29 0 .32.21.69.82.58A12.01 12.01 0 0 0 24 12.3C24 5.67 18.63.3 12 .3z" />
    </svg>
  );
}

const EXTERNAL_LINKS = [
  {
    id: "telegram",
    label: "Telegram",
    tip: "Aeroway в Telegram",
    url: "https://t.me/AerowayUI",
    icon: Send,
  },
  {
    id: "github",
    label: "GitHub",
    tip: "Репозиторий Aeroway на GitHub",
    url: "https://github.com/RaccoonLaptop/Aeroway",
    icon: GithubMark,
  },
  {
    id: "donate",
    label: "Донат",
    tip: "Добровольная поддержка Aeroway",
    url: "https://raccoonlaptop.github.io/Aeroway/donate.html",
    icon: Heart,
  },
] as const;

const GAME_FILTER_MODES = [
  { id: "disabled", label: "Выключить" },
  { id: "all", label: "TCP+UDP" },
  { id: "tcp", label: "Только TCP" },
  { id: "udp", label: "Только UDP" },
] as const;

function matchesQuery(strategy: Strategy, query: string) {
  const q = query.trim().toLowerCase();
  if (!q) return true;
  return `${strategy.name} ${strategy.description} ${strategy.tags.join(" ")}`.toLowerCase().includes(q);
}

function resultFor(results: StrategyTestResult[], id: string) {
  return results.find((row) => row.strategy_id === id);
}

function formatUptime(secs: number | null | undefined) {
  const total = Math.max(0, secs ?? 0);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return [h, m, s].map((part) => String(part).padStart(2, "0")).join(":");
}

function badgeText(strategy: Strategy, result?: StrategyTestResult) {
  if (result) {
    const ping = result.avg_ping_ms != null ? ` · ${result.avg_ping_ms} мс` : "";
    if (result.rank && result.rank <= 3) {
      return `Топ ${result.rank} · ${result.pass_percent}%`;
    }
    return `${result.pass_percent}%${ping}`;
  }
  if (strategy.personal) return "Авторская";
  return null;
}

function Badge({ strategy, result }: { strategy: Strategy; result?: StrategyTestResult }) {
  const text = badgeText(strategy, result);
  if (!text) return null;
  const top = Boolean(result?.rank && result.rank <= 3);
  return <span className={`pill ${strategy.personal && !result ? "personal" : ""} ${top ? "top" : ""}`}>{text}</span>;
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
    }, 250);
    const syncMotion = () => {
      document.body.classList.toggle("bg-paused", document.hidden);
    };
    syncMotion();
    document.addEventListener("visibilitychange", syncMotion);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", syncMotion);
    };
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
            {snap?.bypass.running ? "Подключено" : "Отключено"}
          </div>
          <div className="status-meta">
            {snap?.bypass.strategy_name ?? selectedStrategy?.name ?? "Стратегия не выбрана"}
          </div>
          <div className="status-meta">v{snap?.version ?? "3.0.0"} · winws2</div>
        </div>
      </aside>
      <main className={`content ${page === "home" ? "content-home" : ""}`}>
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
                onToggle={toggleConnect}
                onChange={() => setPage("strategies")}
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
                results={snap.test.results}
                selected={selected}
                activeId={snap.bypass.strategy_id}
                onSelect={setSelected}
                onApply={async (id) => {
                  await api.start(id);
                  toast("Стратегия применена");
                  await refresh();
                }}
                onRefresh={refresh}
                toast={toast}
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
  onToggle: () => void;
  onChange: () => void;
  onAutostart: (enabled: boolean) => void;
}) {
  const running = props.snap.bypass.running;
  const result = props.selected ? resultFor(props.snap.test.results, props.selected.id) : undefined;
  const summary = result
    ? `${badgeText(props.selected!, result)}${result.avg_ping_ms != null ? ` · ${result.avg_ping_ms} мс` : ""}`
    : "Не тестировалась";
  return (
    <section className="home-layout airy">
      <HomeBackdrop snap={props.snap} active />
      <div className="home-hero">
        <motion.button
          className={`power-btn ${running ? "on" : ""}`}
          onClick={props.onToggle}
          disabled={props.busy}
          animate={{ scale: running ? [1, 1.035, 1] : [1, 1.012, 1] }}
          transition={{ repeat: Infinity, duration: running ? 1.8 : 2.6 }}
        >
          <Power size={54} strokeWidth={2.2} />
        </motion.button>
        <p className="power-status">
          {running ? `Подключено · ${formatUptime(props.snap.bypass.uptime_secs)}` : "Отключено"}
        </p>
      </div>
      <article className="card selected-strategy">
        <div>
          <span className="muted">Выбранная стратегия</span>
          <div className="row start">
            <strong>{props.selected?.name ?? "Не выбрана"}</strong>
            {props.selected && <Badge strategy={props.selected} result={result} />}
          </div>
          <p className="muted">{summary}</p>
        </div>
        <button className="btn secondary" onClick={props.onChange}>
          Сменить ›
        </button>
      </article>
      <div className="quick-strip">
        <label>
          Автозапуск
          <button
            className={`switch ${props.snap.settings.autostart ? "on" : ""}`}
            onClick={() => props.onAutostart(!props.snap.settings.autostart)}
          >
            <i />
          </button>
        </label>
        <span>YouTube WS: {props.snap.youtube_ws}</span>
        <span>Monkey: {props.snap.hide_windivert ? "Вкл" : "Выкл"}</span>
        <span>Режим: {props.snap.settings.run_as_service ? "Служба" : "Процесс"}</span>
      </div>
    </section>
  );
}

const NEW_STRATEGY_ARGS = [
  "--wf-tcp-out=80,443,{game_filter_tcp}",
  "--wf-udp-out=443,{game_filter_udp}",
  "{youtube_ws_options}",
  "--lua-init=@{lua}/zapret-lib.lua",
  "--lua-init=@{lua}/zapret-antidpi.lua",
  "{youtube_ws_profile}",
].join("\n");

const PLACEHOLDER_HINT =
  "Плейсхолдеры: {bin}, {lists}, {lua}, {game_filter_tcp}, {game_filter_udp}, {youtube_ws_options}, {youtube_ws_profile}";

type EditorState = {
  mode: "create" | "edit" | "view";
  id: string | null;
  name: string;
  description: string;
  argsText: string;
};

function StrategiesPage(props: {
  strategies: Strategy[];
  results: StrategyTestResult[];
  selected: string;
  activeId: string | null;
  onSelect: (id: string) => void;
  onApply: (id: string) => void;
  onRefresh: () => Promise<void>;
  toast: (text: string) => void;
}) {
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [editor, setEditor] = useState<EditorState | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const visible = props.strategies.filter((strategy) => {
    if (filter === "personal" && !strategy.personal) return false;
    if (filter === "top") {
      const result = resultFor(props.results, strategy.id);
      if (!result?.rank || result.rank > 3) return false;
    }
    return matchesQuery(strategy, query);
  });

  const openCreate = () => {
    setConfirmDelete(false);
    setEditor({
      mode: "create",
      id: null,
      name: "",
      description: "",
      argsText: NEW_STRATEGY_ARGS,
    });
  };

  const openStrategy = (strategy: Strategy) => {
    setConfirmDelete(false);
    setEditor({
      mode: strategy.editable ? "edit" : "view",
      id: strategy.id,
      name: strategy.name,
      description: strategy.description,
      argsText: (strategy.args ?? []).join("\n"),
    });
  };

  useEffect(() => {
    const requested = new URLSearchParams(window.location.search).get("editor");
    if (!requested) return;
    if (requested === "new") {
      openCreate();
      return;
    }
    const strategy = props.strategies.find((item) => item.id === requested);
    if (strategy) openStrategy(strategy);
  }, [props.strategies]);

  const saveEditor = async () => {
    if (!editor || editor.mode === "view") return;
    try {
      await api.saveUserStrategy({
        id: editor.mode === "edit" ? editor.id : null,
        name: editor.name,
        description: editor.description,
        args: editor.argsText.split("\n"),
      });
      props.toast("Стратегия сохранена");
      setEditor(null);
      await props.onRefresh();
    } catch (err) {
      props.toast(String(err));
    }
  };

  const copyAsPersonal = async () => {
    if (!editor?.id) return;
    try {
      const copy = await api.duplicateStrategy(editor.id, `${editor.name} (копия)`);
      props.toast("Создана личная копия");
      await props.onRefresh();
      setEditor({
        mode: "edit",
        id: copy.id,
        name: copy.name,
        description: copy.description,
        argsText: (copy.args ?? []).join("\n"),
      });
    } catch (err) {
      props.toast(String(err));
    }
  };

  const deleteEditor = async () => {
    if (!editor?.id) return;
    if (!confirmDelete) {
      setConfirmDelete(true);
      return;
    }
    try {
      await api.deleteUserStrategy(editor.id);
      props.toast("Стратегия удалена");
      setEditor(null);
      setConfirmDelete(false);
      await props.onRefresh();
    } catch (err) {
      props.toast(String(err));
    }
  };

  return (
    <section className="fill-page">
      <h2 className="page-title">Стратегии</h2>
      <p className="page-sub">Полный каталог Flowseal 2.0.0 и авторская стратегия Niko_ALT11 на winws2.</p>
      <div className="toolbar airy-toolbar">
        <div className="search">
          <Search size={16} />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Поиск по названию или описанию" />
        </div>
        <div className="toolbar-actions">
          <div className="segment">
            <button className={filter === "all" ? "on" : ""} onClick={() => setFilter("all")}>
              Все ({props.strategies.length})
            </button>
            <button className={filter === "top" ? "on" : ""} onClick={() => setFilter("top")}>
              Топ-3
            </button>
            <button className={filter === "personal" ? "on" : ""} onClick={() => setFilter("personal")}>
              Личные
            </button>
          </div>
          <button className="btn" onClick={openCreate}>
            <Plus size={16} />
            Новая стратегия
          </button>
        </div>
      </div>
      <div className="cards-scroll">
        <div className="grid strategy-grid">
          {visible.map((strategy) => {
            const result = resultFor(props.results, strategy.id);
            return (
              <article
                key={strategy.id}
                className={`card ${props.activeId === strategy.id || props.selected === strategy.id ? "active-card" : ""}`}
              >
                <div className="row">
                  <strong>{strategy.name}</strong>
                  <Badge strategy={strategy} result={result} />
                </div>
                <p className="muted">{strategy.description}</p>
                <div className="row">
                  <span className="muted">
                    {result
                      ? `${result.pass_percent}% · ${result.avg_ping_ms != null ? `${result.avg_ping_ms} мс` : "пинг —"}`
                      : "Не тестировалась"}
                  </span>
                  <div className="card-actions">
                    <button
                      className="icon-btn"
                      title={strategy.editable ? "Редактор" : "Просмотр"}
                      onClick={() => openStrategy(strategy)}
                    >
                      <Pencil size={16} />
                    </button>
                    <button className="btn" onClick={() => props.onApply(strategy.id)}>
                      Применить
                    </button>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      </div>
      <AnimatePresence>
        {editor && (
          <motion.div
            className="modal-backdrop"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={() => setEditor(null)}
          >
            <motion.div
              className="strategy-editor"
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: 8 }}
              transition={{ duration: 0.18 }}
              onClick={(event) => event.stopPropagation()}
            >
              <h3>{editor.mode === "create" ? "Новая стратегия" : editor.mode === "edit" ? "Редактор стратегии" : "Просмотр стратегии"}</h3>
              <label>
                Название
                <input
                  value={editor.name}
                  disabled={editor.mode === "view"}
                  onChange={(e) => setEditor({ ...editor, name: e.target.value })}
                />
              </label>
              <label>
                Описание
                <input
                  value={editor.description}
                  disabled={editor.mode === "view"}
                  onChange={(e) => setEditor({ ...editor, description: e.target.value })}
                />
              </label>
              <label>
                Аргументы winws2
                <textarea
                  className="mono strategy-args"
                  value={editor.argsText}
                  disabled={editor.mode === "view"}
                  onChange={(e) => setEditor({ ...editor, argsText: e.target.value })}
                />
              </label>
              <p className="muted placeholder-hint">{PLACEHOLDER_HINT}</p>
              <div className="editor-actions">
                {editor.mode === "view" ? (
                  <button className="btn" onClick={() => void copyAsPersonal()}>
                    Скопировать как личную
                  </button>
                ) : (
                  <button className="btn" onClick={() => void saveEditor()}>
                    Сохранить
                  </button>
                )}
                {editor.mode === "edit" && (
                  <button className="btn danger" onClick={() => void deleteEditor()}>
                    {confirmDelete ? "Точно удалить?" : "Удалить"}
                  </button>
                )}
                <button className="btn secondary" onClick={() => setEditor(null)}>
                  Отмена
                </button>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </section>
  );
}

function serviceState(checks: StrategyTestResult["checks"], group: string) {
  const items = checks.filter((check) => check.group === group);
  if (items.length === 0) return null;
  return items.every((check) => check.ok);
}

function TestPage(props: {
  strategies: Strategy[];
  progress: TestProgress;
  onRefresh: () => Promise<void>;
  toast: (text: string) => void;
}) {
  const [mode, setMode] = useState<TestMode>("quick");
  const [picked, setPicked] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const percent = props.progress.total ? Math.round((props.progress.current_index / props.progress.total) * 100) : 0;
  const visible = props.strategies.filter((strategy) => matchesQuery(strategy, query));

  const toggle = (id: string) => {
    setPicked((cur) => (cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id]));
  };

  const start = async () => {
    if (mode === "custom" && picked.length === 0) {
      props.toast("Выберите хотя бы одну стратегию");
      return;
    }
    props.toast("Тест запущен");
    await api.runTest(mode, mode === "custom" ? picked : []);
    await props.onRefresh();
  };

  return (
    <section className="fill-page">
      <h2 className="page-title">Тест стратегий</h2>
      <p className="page-sub">Прямые HTTPS/TLS-проверки и ping без PowerShell и bat-файлов.</p>
      <div className="test-toolbar">
        <div className="segment">
          <button className={mode === "quick" ? "on" : ""} onClick={() => setMode("quick")}>
            Быстрый
          </button>
          <button className={mode === "full" ? "on" : ""} onClick={() => setMode("full")}>
            Полный
          </button>
          <button className={mode === "custom" ? "on" : ""} onClick={() => setMode("custom")}>
            Выборочно
          </button>
        </div>
        {props.progress.running ? (
          <button
            className="btn danger"
            onClick={async () => {
              await api.cancelTest();
              props.toast("Остановка теста");
              await props.onRefresh();
            }}
          >
            Остановить
          </button>
        ) : (
          <button className="btn" onClick={start}>
            Запустить тест
          </button>
        )}
      </div>
      <div className="progress-wrap slim">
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
      {mode === "custom" && (
        <div className="card pick-panel">
          <div className="toolbar airy-toolbar">
            <div className="search">
              <Search size={16} />
              <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Поиск стратегии" />
            </div>
            <div className="link-actions">
              <button className="text-btn" onClick={() => setPicked(props.strategies.map((s) => s.id))}>
                Выбрать все
              </button>
              <button className="text-btn" onClick={() => setPicked([])}>
                Сбросить
              </button>
              <span className="muted">
                Выбрано: {picked.length} из {props.strategies.length}
              </span>
            </div>
          </div>
          <div className="check-grid">
            {visible.map((strategy) => (
              <label key={strategy.id} className="check-row">
                <input type="checkbox" checked={picked.includes(strategy.id)} onChange={() => toggle(strategy.id)} />
                <span>{strategy.name}</span>
              </label>
            ))}
          </div>
        </div>
      )}
      <div className="card test-main full">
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
            <p className="muted">Запустите быстрый или полный тест. Режим «Выборочно» проверяет только отмеченные стратегии.</p>
          </div>
        ) : (
          <table>
            <thead>
              <tr>
                <th>Место</th>
                <th>Стратегия</th>
                <th>Проход по доменам</th>
                <th>Сервисы</th>
                <th>Пинг</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {props.progress.results.map((row) => (
                <tr key={row.strategy_id}>
                  <td>{row.rank && row.rank <= 3 ? <span className="pill top">Топ {row.rank}</span> : "—"}</td>
                  <td>{row.strategy_name}</td>
                  <td>
                    <div className="pass-cell">
                      <div className="score-bar wide">
                        <span style={{ width: `${Math.max(6, row.pass_percent)}%` }} />
                      </div>
                      <strong>{row.pass_percent}%</strong>
                    </div>
                  </td>
                  <td>
                    <div className="svc-dots">
                      {CHECK_SERVICES.map((group) => {
                        const ok = serviceState(row.checks, group);
                        return (
                          <span key={group} className={`svc ${ok == null ? "" : ok ? "ok" : "fail"}`} title={group}>
                            {group}
                          </span>
                        );
                      })}
                    </div>
                  </td>
                  <td>{row.avg_ping_ms != null ? `${row.avg_ping_ms} мс` : "—"}</td>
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
    <section className="fill-page lists-page">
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
    <section className="fill-page service-page">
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
        <article className="card game-filter-card">
          <div className="row">
            <div>
              <h3>Game Filter</h3>
              <p className="muted">
                Игровые порты Flowseal. Сейчас TCP {props.snap.game_filter.tcp_range} · UDP {props.snap.game_filter.udp_range}.
                Применяется при следующем запуске обхода.
              </p>
            </div>
            <span className={`pill ${props.snap.game_filter.mode === "disabled" ? "" : "personal"}`}>
              {props.snap.game_filter.mode === "disabled" ? "Выкл" : "Вкл"}
            </span>
          </div>
          <div className="mode-row">
            {GAME_FILTER_MODES.map((mode) => (
              <button
                key={mode.id}
                className={`chip-btn ${props.snap.game_filter.mode === mode.id ? "on" : ""}`}
                onClick={async () => {
                  await api.setGameFilter({ ...props.snap.game_filter, mode: mode.id });
                  props.toast("Режим Game Filter сохранён");
                  await props.onRefresh();
                }}
              >
                {mode.label}
              </button>
            ))}
          </div>
        </article>
        <article className="card windows-service-card">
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
                try {
                  await api.setRunAsService(!props.snap.settings.run_as_service);
                  await props.onRefresh();
                } catch (err) {
                  props.toast(String(err));
                }
              }}
            >
              <i />
            </button>
          </div>
        </article>
        <article className="card diag-card">
          <h3>Диагностика</h3>
          <p className="muted">Проверка winws2, списков, Lua и прав администратора.</p>
          <div className="mode-row">
            <button
              className="btn secondary"
              onClick={async () => {
                const report = await api.diagnostics();
                setDiag(JSON.stringify(report, null, 2));
                props.toast("Диагностика завершена");
              }}
            >
              Запустить диагностику
            </button>
            <button
              className="btn secondary"
              onClick={async () => {
                const text = diag || "Нажмите кнопку, чтобы увидеть результат проверки.";
                try {
                  await navigator.clipboard.writeText(text);
                  props.toast("Диагностика скопирована");
                } catch (err) {
                  props.toast(String(err));
                }
              }}
            >
              Копировать
            </button>
          </div>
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
      <div className="settings-grid">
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
          <p className="muted">Запускать Aeroway вместе с Windows.</p>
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
          <div className="link-row">
            {EXTERNAL_LINKS.map((link) => {
              const Icon = link.icon;
              return (
                <button
                  key={link.id}
                  className={`link-btn ${link.id === "donate" ? "donate" : ""}`}
                  title={link.tip}
                  onClick={async () => {
                    try {
                      await api.openUrl(link.url);
                    } catch (err) {
                      props.toast(String(err));
                    }
                  }}
                >
                  <Icon size={16} />
                  {link.label}
                </button>
              );
            })}
          </div>
        </article>
      </div>
    </section>
  );
}
