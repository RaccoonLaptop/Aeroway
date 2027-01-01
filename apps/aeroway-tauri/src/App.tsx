import { AnimatePresence, motion } from "framer-motion";
import {
  Activity,
  FolderOpen,
  Heart,
  Home,
  Layers,
  Pencil,
  Plus,
  Search,
  Send,
  Settings,
  Shield,
  TestTube2,
} from "lucide-react";
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import {
  api,
  type DiagnosticReport,
  type Snapshot,
  type Strategy,
  type StrategyIssue,
  type StrategyTestResult,
  type TestMode,
  type TestProgress,
} from "./api";
import { CountryFlag } from "./CountryFlag";
import { HomeBackdrop } from "./homeBackdrop";

type Page = "home" | "strategies" | "test" | "lists" | "service" | "diagnostics" | "settings";
type Filter = "all" | "top" | "personal";

const NAV: { id: Page; label: string; icon: typeof Home }[] = [
  { id: "home", label: "Главная", icon: Home },
  { id: "strategies", label: "Стратегии", icon: Layers },
  { id: "lists", label: "Списки", icon: FolderOpen },
  { id: "test", label: "Тест стратегий", icon: TestTube2 },
  { id: "service", label: "Сервис", icon: Shield },
  { id: "diagnostics", label: "Диагностика", icon: Activity },
  { id: "settings", label: "Настройки", icon: Settings },
];

const CHECK_SERVICES = ["Discord", "YouTube", "Google", "Cloudflare", "DNS"];

async function windowCommand(action: "minimize" | "toggleMaximize" | "close") {
  if (!(window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const current = getCurrentWindow();
  if (action === "minimize") await current.minimize();
  if (action === "toggleMaximize") await current.toggleMaximize();
  if (action === "close") await current.close();
}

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

function ruCount(n: number, one: string, few: string, many: string) {
  const mod10 = n % 10;
  const mod100 = n % 100;
  if (mod10 === 1 && mod100 !== 11) return `${n} ${one}`;
  if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return `${n} ${few}`;
  return `${n} ${many}`;
}

function formatUptime(secs: number | null | undefined) {
  const total = Math.max(0, secs ?? 0);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (part: number) => String(part).padStart(2, "0");
  if (h > 0) return `${pad(h)}:${pad(m)}:${pad(s)}`;
  return `${pad(m)}:${pad(s)}`;
}

function modeSlot(progress: TestProgress, kind: "standard" | "dpi") {
  const slot = kind === "dpi" ? progress.dpi : progress.standard;
  if (slot) return slot;
  if ((progress.kind ?? "standard") === kind) {
    return {
      finished: progress.finished,
      cancelled: progress.cancelled,
      current_strategy: progress.current_strategy,
      current_index: progress.current_index,
      total: progress.total,
      results: progress.results,
      message: progress.message,
    };
  }
  return {
    finished: false,
    cancelled: false,
    current_strategy: null,
    current_index: 0,
    total: 0,
    results: [] as StrategyTestResult[],
    message: "",
  };
}

function standardResults(progress: TestProgress) {
  return modeSlot(progress, "standard").results;
}

function dpiResults(progress: TestProgress) {
  return modeSlot(progress, "dpi").results;
}

function badgeText(strategy: Strategy, result?: StrategyTestResult) {
  if (result) {
    const ping = result.avg_ping_ms != null ? ` · ${result.avg_ping_ms} мс` : "";
    if (result.rank && result.rank <= 3 && result.pass_percent > 0) {
      return `Топ ${result.rank} · ${result.pass_percent}%`;
    }
    return `${result.pass_percent}%${ping}`;
  }
  if (strategy.personal) return "Авторская";
  return null;
}

function dpiBadgeText(result?: StrategyTestResult) {
  if (!result) return null;
  if (result.dpi_blocked) return "DPI: 16–20";
  if (result.pass_percent > 0) return "DPI: ОК";
  return "DPI: 0%";
}

function strategySummary(standard?: StrategyTestResult, dpi?: StrategyTestResult) {
  if (standard) {
    const ping = standard.avg_ping_ms != null ? ` · ${standard.avg_ping_ms} мс` : "";
    return `${standard.pass_percent}%${ping}`;
  }
  return dpiBadgeText(dpi) ?? "Не тестировалась";
}

function Badge({
  strategy,
  standard,
  dpi,
}: {
  strategy: Strategy;
  standard?: StrategyTestResult;
  dpi?: StrategyTestResult;
}) {
  const text = standard ? badgeText(strategy, standard) : dpi ? dpiBadgeText(dpi) : badgeText(strategy);
  const top = Boolean(standard?.rank && standard.rank <= 3);
  return (
    <>
      {text && <span className={`pill ${strategy.personal && !standard && !dpi ? "personal" : ""} ${top ? "top" : ""}`}>{text}</span>}
      {standard && dpi && <span className="pill dpi">{dpiBadgeText(dpi)}</span>}
    </>
  );
}

export default function App() {
  const [page, setPage] = useState<Page>(() => {
    const value = new URLSearchParams(window.location.search).get("page");
    return (["home", "strategies", "test", "lists", "service", "diagnostics", "settings"] as Page[]).includes(value as Page)
      ? (value as Page)
      : "home";
  });
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [selected, setSelected] = useState("niko-alt11");
  const [toasts, setToasts] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [logsOpen, setLogsOpen] = useState(false);

  const toastTimers = useRef<Record<string, number>>({});
  const toast = (text: string) => {
    setToasts((prev) => (prev.includes(text) ? prev : [...prev, text]));
    const previous = toastTimers.current[text];
    if (previous) window.clearTimeout(previous);
    toastTimers.current[text] = window.setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item !== text));
      delete toastTimers.current[text];
    }, 2800);
  };

  const refresh = async () => {
    const next = await api.snapshot();
    setSnap(next);
    setSelected(next.settings.last_strategy || "niko-alt11");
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
      {snap && <HomeBackdrop snap={snap} active={page === "home"} />}
      <header className="titlebar" data-tauri-drag-region>
        <span className="titlebar-brand" data-tauri-drag-region>
          <img src="/icon.png" alt="" width="18" height="18" data-tauri-drag-region />
          <span className="titlebar-name" data-tauri-drag-region>Aeroway · Автор: Niko</span>
        </span>
        <div className="titlebar-actions">
          <button
            className="titlebar-logs"
            data-tauri-drag-region="false"
            onClick={() => setLogsOpen(true)}
          >
            <svg className="logs-icon" width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
              <rect x="1.2" y="2.2" width="11.6" height="9.6" rx="1.6" fill="none" stroke="currentColor" strokeWidth="1.2" />
              <path d="M3.4 5.3 5.5 7 3.4 8.7" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
              <path d="M6.6 8.8h3.4" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" />
            </svg>
            Логи
          </button>
          <button className="win-btn" data-tauri-drag-region="false" title="Свернуть" aria-label="Свернуть" onClick={() => void windowCommand("minimize")}>
            <span />
          </button>
          <button className="win-btn" data-tauri-drag-region="false" title="Развернуть" aria-label="Развернуть" onClick={() => void windowCommand("toggleMaximize")}>
            <span className="win-max" />
          </button>
          <button className="win-btn close" data-tauri-drag-region="false" title="Закрыть" aria-label="Закрыть" onClick={() => void windowCommand("close")}>
            <span />
          </button>
        </div>
      </header>
      <aside className="sidebar">
        <div className={`sidebar-status ${snap?.bypass.running ? "on" : ""}`}>
          <div className="status-line">
            <span className={`status-dot ${snap?.bypass.running ? "on" : ""}`} />
            {snap?.bypass.running ? "Работает" : "Остановлен"}
          </div>
          {snap?.bypass.running && (
            <div className="status-meta">
              {snap.bypass.strategy_name ?? selectedStrategy?.name ?? "Стратегия"} · {formatUptime(snap.bypass.uptime_secs)}
            </div>
          )}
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
              {item.id === "test" && snap?.test.running && <span className="nav-test-pulse" aria-label="Тест выполняется" />}
            </button>
          );
        })}
        <div className="status-card">
          <div className="status-meta">v{snap?.version ?? "3.0.0"} · Flowseal {snap?.flowseal ?? ""}</div>
          <div className="status-links">
            {EXTERNAL_LINKS.map((link) => {
              const Icon = link.icon;
              const title = link.id === "donate" ? "Поддержать" : link.tip;
              return (
                <button
                  key={link.id}
                  className={`status-link ${link.id === "donate" ? "donate" : ""}`}
                  title={title}
                  aria-label={title}
                  onClick={async () => {
                    try {
                      await api.openUrl(link.url);
                    } catch (err) {
                      toast(String(err));
                    }
                  }}
                >
                  <Icon size={15} fill={link.id === "donate" ? "currentColor" : "none"} />
                </button>
              );
            })}
          </div>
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
                onService={() => setPage("service")}
                onAutostart={async (enabled) => {
                  try {
                    await api.setAutostart(enabled);
                    toast(enabled ? "Автозапуск включён" : "Автозапуск выключен");
                    await refresh();
                  } catch (err) {
                    toast(String(err));
                  }
                }}
              />
            )}
            {page === "strategies" && snap && (
              <StrategiesPage
                strategies={snap.strategies}
                results={standardResults(snap.test)}
                dpiResults={dpiResults(snap.test)}
                selected={selected}
                activeId={snap.bypass.strategy_id}
                onSelect={setSelected}
                onApply={async (id) => {
                  await api.selectStrategy(id);
                  setSelected(id);
                  toast(snap.bypass.running ? "Стратегия переключена" : "Стратегия выбрана");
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
            {page === "diagnostics" && <DiagnosticsPage toast={toast} />}
            {page === "settings" && snap && <SettingsPage snap={snap} toast={toast} onRefresh={refresh} />}
          </motion.div>
        </AnimatePresence>
      </main>
      {logsOpen && <LogsDrawer onClose={() => setLogsOpen(false)} toast={toast} />}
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
  onService: () => void;
}) {
  const running = props.snap.bypass.running;
  const standard = props.selected ? resultFor(standardResults(props.snap.test), props.selected.id) : undefined;
  const dpi = props.selected ? resultFor(dpiResults(props.snap.test), props.selected.id) : undefined;
  const summary = props.selected ? strategySummary(standard, dpi) : "Не тестировалась";
  return (
    <section className="home-layout airy">
      <div className="home-center">
      <h2 className="home-title">Aeroway</h2>
      <article className="card selected-strategy">
        <div>
          <span className="muted">Выбранная стратегия</span>
          <div className="row start">
            <strong>{props.selected?.name ?? "Не выбрана"}</strong>
            {props.selected && <Badge strategy={props.selected} standard={standard} dpi={dpi} />}
          </div>
          <p className="muted">{summary}</p>
        </div>
        <div className="strategy-actions">
          <button className="btn secondary" onClick={props.onChange}>
            Сменить ›
          </button>
        </div>
      </article>
      <div className="quick-strip">
        <button className="status-chip" onClick={props.onService}>YouTube WS: {props.snap.youtube_ws}</button>
        <button className="status-chip" onClick={props.onService}>Monkey: {props.snap.hide_windivert ? "Вкл" : "Выкл"}</button>
        <button className="status-chip" onClick={props.onService}>Режим: {props.snap.settings.run_as_service ? "Служба" : "Процесс"}</button>
      </div>
      <div className="home-hero">
        <button
          className={`launch-pill ${running ? "on" : ""}`}
          onClick={props.onToggle}
          disabled={props.busy}
        >
          {running ? "■ ОСТАНОВИТЬ" : "▶ ЗАПУСТИТЬ"}
        </button>
        <label className="home-autostart">
          Автозапуск
          <button
            className={`switch ${props.snap.settings.autostart ? "on" : ""}`}
            onClick={() => props.onAutostart(!props.snap.settings.autostart)}
          >
            <i />
          </button>
        </label>
      </div>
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

function errorLinesFor(text: string, issues: StrategyIssue[]): Set<number> {
  const lines = new Set<number>();
  const rows = text.split("\n");
  for (const issue of issues) {
    if (issue.line > 0) lines.add(issue.line);
    if (issue.token) {
      rows.forEach((row, index) => {
        if (row.trim() === issue.token || row.includes(issue.token)) lines.add(index + 1);
      });
    }
  }
  return lines;
}

const PLACEHOLDER_HINT =
  "Плейсхолдеры: {bin}, {lists}, {lua}, {game_filter_tcp}, {game_filter_udp}, {youtube_ws_options}, {youtube_ws_profile}";

function highlightWinws(text: string, errorLines: Set<number>) {
  const token = /(--new\b)|(--[a-z0-9-]+)|(\{[a-z0-9_]+\})|("[^"]*")|(\b\d+(?:-\d+)?\b)/g;
  return text.split("\n").map((line, lineIndex) => {
    const bad = errorLines.has(lineIndex + 1);
    if (/^\s*(#|::)/.test(line)) {
      return (
        <span key={lineIndex} className={bad ? "tok-comment syntax-line-error" : "tok-comment"}>
          {line}
          {"\n"}
        </span>
      );
    }
    const parts: { text: string; cls?: string }[] = [];
    let last = 0;
    for (const match of line.matchAll(token)) {
      const index = match.index ?? 0;
      if (index > last) parts.push({ text: line.slice(last, index) });
      const value = match[0];
      const cls = value === "--new" ? "tok-new" : value.startsWith("--") ? "tok-flag" : value.startsWith("{") ? "tok-place" : "tok-value";
      parts.push({ text: value, cls });
      last = index + value.length;
    }
    if (last < line.length) parts.push({ text: line.slice(last) });
    return (
      <span key={lineIndex} className={bad ? "syntax-line-error" : undefined}>
        {parts.map((part, partIndex) => (
          <span key={partIndex} className={part.cls}>
            {part.text}
          </span>
        ))}
        {"\n"}
      </span>
    );
  });
}

function SyntaxEditor(props: { value: string; errorLines: Set<number>; onChange: (value: string) => void }) {
  const gutterRef = useRef<HTMLPreElement>(null);
  const highlightRef = useRef<HTMLPreElement>(null);
  const lines = props.value.split("\n");
  return (
    <div className="syntax-wrap">
      <pre ref={gutterRef} className="syntax-gutter" aria-hidden="true">
        {lines.map((_, index) => (
          <span key={index} className={props.errorLines.has(index + 1) ? "syntax-gutter-line bad" : "syntax-gutter-line"}>
            {index + 1}
          </span>
        ))}
      </pre>
      <div className="syntax-body">
        <pre ref={highlightRef} className="syntax-highlight" aria-hidden="true">
          {highlightWinws(props.value, props.errorLines)}
        </pre>
        <textarea
          className="mono strategy-args syntax-input"
          value={props.value}
          spellCheck={false}
          onChange={(e) => props.onChange(e.target.value)}
          onScroll={(e) => {
            const top = e.currentTarget.scrollTop;
            const left = e.currentTarget.scrollLeft;
            if (gutterRef.current) gutterRef.current.scrollTop = top;
            if (highlightRef.current) {
              highlightRef.current.scrollTop = top;
              highlightRef.current.scrollLeft = left;
            }
          }}
        />
      </div>
    </div>
  );
}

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
  dpiResults: StrategyTestResult[];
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
      mode: "edit",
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

  const [validation, setValidation] = useState<{ ok: boolean; errors: string[]; issues?: StrategyIssue[] } | null>(null);
  const [checking, setChecking] = useState(false);

  useEffect(() => {
    setValidation(null);
  }, [editor?.id, editor?.argsText, editor?.name]);

  const checkEditor = async () => {
    if (!editor) return;
    setChecking(true);
    try {
      const report = await api.validateStrategy(editor.name, editor.argsText.split("\n"));
      setValidation(report);
      return report;
    } finally {
      setChecking(false);
    }
  };

  const saveEditor = async () => {
    if (!editor || editor.mode === "view" || checking) return;
    try {
      const report = await checkEditor();
      if (report && !report.ok) {
        props.toast(report.errors[0] ?? "Стратегия не сохранена: есть ошибки");
        return;
      }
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
            const dpi = resultFor(props.dpiResults, strategy.id);
            const chosen = props.selected === strategy.id;
            return (
              <article
                key={strategy.id}
                className={`card ${props.activeId === strategy.id || chosen ? "active-card" : ""}`}
              >
                <div className="row">
                  <strong>{strategy.name}</strong>
                  <div className="badge-row">
                    {chosen && <span className="pill personal">Выбрана</span>}
                    <Badge strategy={strategy} standard={result} dpi={dpi} />
                  </div>
                </div>
                <p className="muted">{strategy.description}</p>
                <div className="row">
                  <span className="muted">{strategySummary(result, dpi)}</span>
                  <div className="card-actions">
                    <button
                      className="icon-btn"
                      title="Редактор"
                      onClick={() => openStrategy(strategy)}
                    >
                      <Pencil size={16} />
                    </button>
                    <button
                      className={`btn ${chosen ? "chosen" : ""}`}
                      disabled={chosen}
                      onClick={() => props.onApply(strategy.id)}
                    >
                      {chosen ? "✓ Выбрана" : "Выбрать"}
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
              <h3>{editor.mode === "create" ? "Новая стратегия" : "Редактор стратегии"}</h3>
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
                <SyntaxEditor
                  value={editor.argsText}
                  errorLines={errorLinesFor(editor.argsText, validation?.issues ?? [])}
                  onChange={(value) => {
                    setEditor({ ...editor, argsText: value });
                    setValidation(null);
                  }}
                />
              </label>
              <p className="muted placeholder-hint">{PLACEHOLDER_HINT}</p>
              {checking && <div className="validate-box">Проверка…</div>}
              {!checking && validation && (
                <div className={`validate-box ${validation.ok ? "ok" : "fail"}`}>
                  {validation.ok ? "Стратегия валидна" : validation.errors.join("\n")}
                </div>
              )}
              <div className="editor-actions">
                <button className="btn secondary" disabled={checking} onClick={() => void checkEditor()}>
                  Проверить
                </button>
                <button className="btn" disabled={checking} onClick={() => void saveEditor()}>
                  Сохранить
                </button>
                {editor.mode === "edit" && props.strategies.find((item) => item.id === editor.id)?.overridden && (
                  <button
                    className="btn secondary"
                    disabled={checking}
                    onClick={async () => {
                      if (!editor.id) return;
                      try {
                        const restored = await api.resetStrategy(editor.id);
                        props.toast("Стратегия сброшена к стандартной");
                        await props.onRefresh();
                        setEditor({
                          mode: "edit",
                          id: restored.id,
                          name: restored.name,
                          description: restored.description,
                          argsText: (restored.args ?? []).join("\n"),
                        });
                      } catch (err) {
                        props.toast(String(err));
                      }
                    }}
                  >
                    Сбросить к стандартной
                  </button>
                )}
                {editor.mode === "edit" && !props.strategies.find((item) => item.id === editor.id)?.builtin && (
                  <button className="btn danger" disabled={checking} onClick={() => void deleteEditor()}>
                    {confirmDelete ? "Точно удалить?" : "Удалить"}
                  </button>
                )}
                <button className="btn secondary" disabled={checking} onClick={() => setEditor(null)}>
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

function statusClass(value?: string | null) {
  if (!value) return "";
  if (value.startsWith("OK")) return "ok-text";
  if (value.startsWith("DPI 16–20")) return "warn-text";
  if (value === "UNSUP") return "muted";
  return "fail-text";
}

function groupVerdict(checks: StrategyTestResult["checks"], group: string) {
  const items = checks.filter((check) => check.group === group);
  if (items.length === 0) return null;
  const passed = items.filter((check) => check.ok).length;
  const total = items.length;
  const tone = passed === total ? "ok" : passed === 0 ? "fail" : "partial";
  return { tone, title: `${group}: ${passed} из ${total}`, passed, total };
}

function splitTargetKey(key: string) {
  const label = key.replace(/^\[[^\]]*\]\s*/, "").trim();
  const id = label.split(/\s+/)[0] ?? label;
  const raw = id.includes(".") ? id.split(".")[0] : "";
  const country = raw.toUpperCase() === "UK" ? "GB" : /^[A-Za-z]{2}$/.test(raw) ? raw.toUpperCase() : null;
  return { country, label };
}

function TestPage(props: {
  strategies: Strategy[];
  progress: TestProgress;
  onRefresh: () => Promise<void>;
  toast: (text: string) => void;
}) {
  const [mode, setMode] = useState<TestMode>("full");
  const [kind, setKind] = useState<"standard" | "dpi">("standard");
  const [openId, setOpenId] = useState<string | null>(() => new URLSearchParams(window.location.search).get("details"));
  const [picked, setPicked] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const visible = props.strategies.filter((strategy) => matchesQuery(strategy, query));

  const toggle = (id: string) => {
    setPicked((cur) => (cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id]));
  };

  const start = async () => {
    if (mode === "custom" && picked.length === 0) {
      props.toast("Выберите хотя бы одну стратегию");
      return;
    }
    try {
      props.toast("Тест запущен");
      await api.runTest(mode, mode === "custom" ? picked : [], kind);
      await props.onRefresh();
    } catch (err) {
      props.toast(String(err));
    }
  };
  const showingDpi = kind === "dpi";
  const slot = modeSlot(props.progress, kind);
  const liveHere = props.progress.running && (props.progress.kind ?? "standard") === kind;
  const results = liveHere ? props.progress.results : slot.results;
  const percent = liveHere
    ? props.progress.total
      ? Math.round((props.progress.current_index / props.progress.total) * 100)
      : 0
    : slot.finished
      ? 100
      : slot.total
        ? Math.round((slot.current_index / slot.total) * 100)
        : 0;
  const statusText = liveHere
    ? `Тестируется: ${props.progress.current_strategy ?? "подготовка"} (${props.progress.current_index} из ${props.progress.total || "…"})`
    : slot.message || "Тест ещё не запускался";
  const testingName = liveHere ? props.progress.current_strategy : null;
  const showTestingRow = Boolean(liveHere && testingName && !results.some((row) => row.strategy_name === testingName));

  return (
    <section className="fill-page">
      <h2 className="page-title">Тест стратегий</h2>
      <p className="page-sub">Прямые HTTPS/TLS-проверки и ping без PowerShell и bat-файлов.</p>
      <div className="test-toolbar">
        <div className="segment">
          <button className={kind === "standard" ? "on" : ""} onClick={() => setKind("standard")}>
            Стандартный
          </button>
          <button className={kind === "dpi" ? "on" : ""} onClick={() => setKind("dpi")}>
            DPI 16–20 КБ
          </button>
        </div>
        <div className="segment segment-modes">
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
      <div className={`progress-wrap slim ${liveHere ? "running" : ""}`}>
        <div className={`progress ${liveHere ? "running" : ""}`}>
          <span style={{ width: `${percent}%` }} />
        </div>
        <strong>{percent}%</strong>
        <span className="muted test-status">
          {liveHere && <span className="mini-spinner" aria-hidden="true" />}
          {statusText}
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
      <div className={`card test-main full ${results.length > 0 || showTestingRow ? "has-results" : ""}`}>
        {results.length === 0 && !showTestingRow ? (
          <div className="empty-test">
            <Activity size={28} />
            <h3>Результаты появятся здесь</h3>
            <p className="muted">{kind === "dpi" ? "Проверка 16–20 КБ по провайдерам suite.v2.json:" : "Проверяются сервисы:"}</p>
            <div className="service-pills">
              {(kind === "dpi" ? ["Cloudflare", "Akamai", "Hetzner", "Fastly", "Google Cloud"] : CHECK_SERVICES).map((name) => (
                <span key={name} className="pill">
                  {name}
                </span>
              ))}
            </div>
            <p className="muted">
              {kind === "dpi"
                ? "Для каждой цели отправляется 64 КБ по HTTP, TLS 1.2 и TLS 1.3. Зависание на 16–20 КБ помечается как DPI 16–20."
                : "Запустите быстрый или полный тест. Режим «Выборочно» проверяет только отмеченные стратегии."}
            </p>
          </div>
        ) : (
          <table className={`results-table ${showingDpi ? "dpi" : "standard"}`}>
            <thead>
              <tr>
                <th>Место</th>
                <th>Стратегия</th>
                <th>{showingDpi ? "Пройдено проверок" : "Проход по доменам"}</th>
                <th>{showingDpi ? "Провайдеры и вердикт" : "Сервисы"}</th>
                {!showingDpi && <th>Пинг</th>}
                <th>Применить</th>
              </tr>
            </thead>
            <tbody>
              {showTestingRow && testingName && (
                <tr className="result-row is-testing active-testing">
                  <td>—</td>
                  <td>
                    <div>{testingName}</div>
                  </td>
                  <td>
                    <div className="testing-status">
                      <span className="mini-spinner" aria-hidden="true" />
                      Проверка...
                    </div>
                  </td>
                  <td className="muted">—</td>
                  {!showingDpi && <td>—</td>}
                  <td></td>
                </tr>
              )}
              {results.map((row) => (
                <Fragment key={row.strategy_id}>
                <tr
                  className={`result-row ${liveHere && row.strategy_name === testingName ? "is-testing active-testing" : ""}`}
                  onClick={() => setOpenId((cur) => (cur === row.strategy_id ? null : row.strategy_id))}
                >
                  <td>{row.rank && row.rank <= 3 && row.pass_percent > 0 ? <span className="pill top">Топ {row.rank}</span> : "—"}</td>
                  <td>
                    <div>{row.strategy_name}</div>
                    {showingDpi && (
                      <div className={row.dpi_blocked ? "warn-text" : "ok-text"}>
                        {row.dpi_blocked
                          ? "Обнаружена вероятная DPI-блокировка 16–20 КБ"
                          : "Паттерн блокировки 16–20 КБ не обнаружен"}
                      </div>
                    )}
                  </td>
                  <td>
                    <div className="pass-cell">
                      <div className="score-bar wide">
                        <span style={{ width: `${row.pass_percent}%` }} />
                      </div>
                      <strong>{row.pass_percent}%</strong>
                    </div>
                  </td>
                  <td>
                    {showingDpi ? (
                      <div className="svc-dots">
                        {[...new Set(row.checks.map((check) => check.group))].map((group) => {
                          const verdict = groupVerdict(row.checks, group);
                          return (
                            <span key={group} className={`svc ${verdict?.tone ?? ""}`} title={verdict?.title ?? group}>
                              {group}
                            </span>
                          );
                        })}
                        <span className={`svc ${row.dpi_blocked ? "fail" : "ok"}`}>{row.dpi_blocked ? "DPI 16–20" : "OK"}</span>
                      </div>
                    ) : (
                      <div className="svc-dots">
                        {CHECK_SERVICES.map((group) => {
                          const verdict = groupVerdict(row.checks, group);
                          return (
                            <span key={group} className={`svc ${verdict?.tone ?? ""}`} title={verdict?.title ?? group}>
                              {group}
                            </span>
                          );
                        })}
                      </div>
                    )}
                  </td>
                  {!showingDpi && <td>{row.avg_ping_ms != null ? `${row.avg_ping_ms} мс` : "—"}</td>}
                  <td>
                    <button
                      className="btn apply-btn"
                      onClick={async (event) => {
                        event.stopPropagation();
                        await api.selectStrategy(row.strategy_id);
                        props.toast(`Выбрана ${row.strategy_name}`);
                        await props.onRefresh();
                      }}
                    >
                      Применить
                    </button>
                  </td>
                </tr>
                {openId === row.strategy_id && (
                  <tr className="detail-row">
                    <td colSpan={showingDpi ? 5 : 6}>
                      <div className={`detail-grid ${showingDpi ? "dpi" : "standard"}`}>
                        <div className="detail-head detail-target">Цель</div>
                        <div className="detail-head detail-status">HTTP</div>
                        <div className="detail-head detail-status">TLS 1.2</div>
                        <div className="detail-head detail-status">TLS 1.3</div>
                        {!showingDpi && <div className="detail-head detail-status">Ping</div>}
                        {row.checks.map((check) => {
                          const target = splitTargetKey(check.key);
                          return (
                          <Fragment key={check.key}>
                            <div className="detail-target" title={target.label}>
                              {target.country && <CountryFlag code={target.country} />}
                              <span>{target.label}</span>
                            </div>
                            <div className={`detail-status ${statusClass(check.http)}`}>{check.http ?? "—"}</div>
                            <div className={`detail-status ${statusClass(check.tls12)}`}>{check.tls12 ?? "—"}</div>
                            <div className={`detail-status ${statusClass(check.tls13)}`}>{check.tls13 ?? "—"}</div>
                            {!showingDpi && <div className="detail-status">{check.ping_ms != null ? `${check.ping_ms} мс` : "—"}</div>}
                          </Fragment>
                          );
                        })}
                      </div>
                    </td>
                  </tr>
                )}
                </Fragment>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </section>
  );
}

function ListsPage(props: { names: string[]; toast: (text: string) => void }) {
  const [name, setName] = useState(props.names.find((item) => item.endsWith("-user.txt")) ?? props.names[0] ?? "list-general-user.txt");
  const [text, setText] = useState("");
  const [saved, setSaved] = useState("");
  const [query, setQuery] = useState("");
  const [listFilter, setListFilter] = useState<"all" | "user" | "system">("all");
  useEffect(() => {
    api
      .readList(name)
      .then((value) => {
        setText(value);
        setSaved(value);
      })
      .catch((err) => props.toast(String(err)));
  }, [name]);
  const visibleNames = [...props.names]
    .filter((item) => item.toLowerCase().includes(query.toLowerCase()))
    .filter((item) => listFilter === "all" || (listFilter === "user" ? item.endsWith("-user.txt") : !item.endsWith("-user.txt")))
    .sort((a, b) => Number(b.endsWith("-user.txt")) - Number(a.endsWith("-user.txt")) || a.localeCompare(b, "ru"));
  const lines = text.split(/\r?\n/).filter((line) => line.trim().length > 0).length;
  return (
    <section className="fill-page lists-page">
      <h2 className="page-title">Списки</h2>
      <p className="page-sub">Пользовательские домены и исключения можно править здесь.</p>
      <div className="search">
        <Search size={16} />
        <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Поиск файла списка" />
      </div>
      <div className="segment list-filter">
        <button className={listFilter === "all" ? "on" : ""} onClick={() => setListFilter("all")}>Все</button>
        <button className={listFilter === "user" ? "on" : ""} onClick={() => setListFilter("user")}>Пользовательские</button>
        <button className={listFilter === "system" ? "on" : ""} onClick={() => setListFilter("system")}>Системные</button>
      </div>
      <div className="tabs">
        {visibleNames.map((item) => (
          <button key={item} className={`chip-btn ${name === item ? "on" : ""} ${item.endsWith("-user.txt") ? "user-list" : ""}`} onClick={() => setName(item)}>
            {item}
            {item.endsWith("-user.txt") && <span className="list-badge">свой</span>}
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
              try {
                await api.writeList(name, text);
                setSaved(text);
                props.toast("Список сохранён");
              } catch (err) {
                props.toast(String(err));
              }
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

function fakeOptions(current: string | undefined, files: string[] | undefined) {
  const options = [...(files ?? [])];
  if (current && !options.includes(current)) options.unshift(current);
  return options;
}

function validPortRange(value: string) {
  const text = value.trim();
  if (!text) return false;
  return text.split(",").every((item) => {
    const part = item.trim();
    const bounds = part.includes("-") ? part.split("-") : [part, part];
    if (bounds.length !== 2) return false;
    return bounds.every((token) => {
      const port = Number(token);
      return Number.isInteger(port) && port >= 1 && port <= 65535;
    }) && Number(bounds[0]) <= Number(bounds[1]);
  });
}

function ServicePage(props: { snap: Snapshot; toast: (text: string) => void; onRefresh: () => Promise<void> }) {
  const [tcpRange, setTcpRange] = useState(props.snap.game_filter.tcp_range);
  const [udpRange, setUdpRange] = useState(props.snap.game_filter.udp_range);
  const [hostsStatus, setHostsStatus] = useState("Проверка ещё не запускалась.");
  const [ipsetStatus, setIpsetStatus] = useState("");
  useEffect(() => {
    setTcpRange(props.snap.game_filter.tcp_range);
    setUdpRange(props.snap.game_filter.udp_range);
  }, [props.snap.game_filter.tcp_range, props.snap.game_filter.udp_range]);
  return (
    <section className="fill-page service-page">
      <h2 className="page-title">Сервис</h2>
      <p className="page-sub">Системные параметры обхода и служба Windows.</p>
      <div className="service-columns">
        <div className="service-col">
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
                    try {
                      await api.setGameFilter({ ...props.snap.game_filter, mode: mode.id });
                      props.toast("Режим Game Filter сохранён");
                      await props.onRefresh();
                    } catch (err) {
                      props.toast(String(err));
                    }
                  }}
                >
                  {mode.label}
                </button>
              ))}
            </div>
            <div className="port-line">
              <label>
                TCP-порты
                <input value={tcpRange} onChange={(e) => setTcpRange(e.target.value)} placeholder="1024-65535" />
              </label>
              <label>
                UDP-порты
                <input value={udpRange} onChange={(e) => setUdpRange(e.target.value)} placeholder="1024-1934,1936-65535" />
              </label>
              <button
                className="btn secondary"
                onClick={async () => {
                  if (!validPortRange(tcpRange) || !validPortRange(udpRange)) {
                    props.toast("Некорректный диапазон портов: нужны значения 1–65535");
                    return;
                  }
                  try {
                    await api.setGameFilter({ ...props.snap.game_filter, tcp_range: tcpRange.trim(), udp_range: udpRange.trim() });
                    props.toast("Порты Game Filter сохранены");
                    await props.onRefresh();
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                Сохранить порты
              </button>
              <button
                className="btn secondary"
                onClick={async () => {
                  try {
                    setTcpRange("1024-65535");
                    setUdpRange("1024-65535");
                    await api.setGameFilter({ ...props.snap.game_filter, tcp_range: "1024-65535", udp_range: "1024-65535" });
                    props.toast("Порты Game Filter сброшены");
                    await props.onRefresh();
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                Сбросить
              </button>
            </div>
          </article>
          <article className="card">
            <h3>IPSet Filter</h3>
            <p className="muted">
              Режим ipset-all.txt: {props.snap.ipset?.mode ?? "none"} · {props.snap.ipset?.lines ?? 0} строк.
              {ipsetStatus ? ` ${ipsetStatus}` : ""}
            </p>
            <div className="mode-row">
              {[
                ["loaded", "Загружен"],
                ["none", "Выключен"],
                ["any", "Любой"],
              ].map(([mode, label]) => (
                <button
                  key={mode}
                  className={`chip-btn ${props.snap.ipset?.mode === mode ? "on" : ""}`}
                  onClick={async () => {
                    try {
                      const state = await api.setIpsetMode(mode);
                      setIpsetStatus(`Режим ${state.mode}, ${state.lines} строк`);
                      props.toast("Режим IPSet сохранён");
                      await props.onRefresh();
                    } catch (err) {
                      props.toast(String(err));
                    }
                  }}
                >
                  {label}
                </button>
              ))}
              <button
                className="btn secondary"
                onClick={async () => {
                  try {
                    const result = await api.updateIpset();
                    setIpsetStatus(result.message);
                    props.toast(result.message);
                    await props.onRefresh();
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                Обновить IPSet
              </button>
            </div>
          </article>
          {(props.snap.active_fakes?.files.length ?? 0) > 0 && (
            <article className="card fakes-card">
              <h3>Активные фейки</h3>
              <p className="muted">Текущий файл определяется по SHA-256. Смена применяется при следующем запуске обхода.</p>
              <div className="port-grid">
                <label>
                  Discord UDP
                  <select
                    value={props.snap.active_fakes?.discord ?? ""}
                    onChange={async (e) => {
                      if (e.target.value === "свой файл" || e.target.value === "не найден") return;
                      try {
                        await api.setActiveFake("discord", e.target.value);
                        props.toast("Фейк Discord UDP заменён. Применится при следующем запуске обхода.");
                        await props.onRefresh();
                      } catch (err) {
                        props.toast(String(err));
                      }
                    }}
                  >
                    {fakeOptions(props.snap.active_fakes?.discord, props.snap.active_fakes?.files).map((name) => (
                      <option key={name} value={name}>{name}</option>
                    ))}
                  </select>
                </label>
                <label>
                  GameFilter UDP
                  <select
                    value={props.snap.active_fakes?.game ?? ""}
                    onChange={async (e) => {
                      if (e.target.value === "свой файл" || e.target.value === "не найден") return;
                      try {
                        await api.setActiveFake("game", e.target.value);
                        props.toast("Фейк GameFilter UDP заменён. Применится при следующем запуске обхода.");
                        await props.onRefresh();
                      } catch (err) {
                        props.toast(String(err));
                      }
                    }}
                  >
                    {fakeOptions(props.snap.active_fakes?.game, props.snap.active_fakes?.files).map((name) => (
                      <option key={name} value={name}>{name}</option>
                    ))}
                  </select>
                </label>
              </div>
            </article>
          )}
        </div>
        <div className="service-col">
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
              <div className="status-switch">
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
            </div>
          </article>
          <article className="card windows-service-card">
            <div className="row">
              <div>
                <h3>Служба Windows</h3>
                <p className="muted">Запускать winws2 как службу zapret вместо обычного процесса.</p>
              </div>
              <div className="status-switch">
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
            </div>
          </article>
          <article className="card">
            <h3>Файл hosts</h3>
            <p className="muted">{hostsStatus}</p>
            <div className="mode-row">
              <button
                className="btn secondary"
                onClick={async () => {
                  try {
                    const result = await api.checkHosts();
                    setHostsStatus(result.message);
                    props.toast(result.message);
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                Проверить hosts
              </button>
              <button
                className="btn secondary"
                onClick={async () => {
                  try {
                    const result = await api.updateHosts();
                    setHostsStatus(result.message);
                    props.toast(result.message);
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                Обновить hosts
              </button>
              <button
                className="btn secondary"
                onClick={async () => {
                  try {
                    await api.openHostsFolder();
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                Открыть папку hosts
              </button>
            </div>
          </article>
        </div>
      </div>
    </section>
  );
}

function DiagnosticsPage(props: { toast: (text: string) => void }) {
  const [report, setReport] = useState<DiagnosticReport | null>(null);
  const [cacheReport, setCacheReport] = useState("");
  const [confirmCache, setConfirmCache] = useState(false);
  useEffect(() => {
    api.diagnostics().then(setReport).catch(() => undefined);
  }, []);
  const diagText = report?.text || (report?.lines ?? []).join("\n");
  const checks = report?.checks ?? [];
  const okCount = checks.filter((item) => item.status === "ok").length;
  const warnCount = checks.filter((item) => item.status === "warn").length;
  const errorCount = checks.filter((item) => item.status === "error").length;
  const [stoppingWinDivert, setStoppingWinDivert] = useState(false);
  const timestampsOff = checks.some((item) => item.id === "tcp-timestamps" && item.status !== "ok");
  const hostsNeedsUpdate = checks.some((item) => item.id === "hosts" && (item.status === "warn" || item.status === "error"));
  const winDivertStuck = checks.some(
    (item) =>
      item.id === "windivert-conflict" &&
      item.status === "warn" &&
      item.summary.includes("служба активна при остановленном обходе"),
  );
  return (
    <section className="diagnostics-page">
      <div className="diag-head">
        <div>
          <h2 className="page-title">Диагностика</h2>
          <p className="page-sub">Системные проверки Flowseal и файлы Aeroway.</p>
          {!(window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ && (
            <p className="browser-banner">Макет браузера: ядро Tauri недоступно, показана проверка вёрстки.</p>
          )}
        </div>
        {checks.length > 0 && (
          <div className="diag-summary">
            <span>{checks.length} проверок</span>
            <span className="ok">{okCount} ОК</span>
            <span className="warn">{ruCount(warnCount, "предупреждение", "предупреждения", "предупреждений")}</span>
            <span className="error">{ruCount(errorCount, "ошибка", "ошибки", "ошибок")}</span>
          </div>
        )}
      </div>
      <div className="mode-row">
        <button
          className="btn secondary"
          onClick={async () => {
            try {
              setReport(await api.diagnostics());
              props.toast("Диагностика завершена");
            } catch (err) {
              props.toast(String(err));
            }
          }}
        >
          Запустить диагностику
        </button>
        <button
          className="btn secondary"
          onClick={async () => {
            const text = diagText || "Нажмите кнопку, чтобы увидеть результат проверки.";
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
        <button className="btn secondary" onClick={() => setConfirmCache(true)}>
          Очистить кэш Discord
        </button>
        {timestampsOff && (
          <button
            className="btn"
            onClick={async () => {
              try {
                await api.enableTcpTimestamps();
                setReport(await api.diagnostics());
                props.toast("TCP timestamps включены");
              } catch (err) {
                props.toast(String(err));
              }
            }}
          >
            Включить timestamps
          </button>
        )}
        {hostsNeedsUpdate && (
          <button
            className="btn"
            onClick={async () => {
              try {
                const result = await api.updateHosts();
                setReport(await api.diagnostics());
                props.toast(result.message);
              } catch (err) {
                props.toast(String(err));
              }
            }}
          >
            Обновить hosts
          </button>
        )}
      </div>
      {confirmCache && (
        <div className="confirm-box">
          <p>Discord будет закрыт, затем очистятся Cache, Code Cache и GPUCache.</p>
          <div className="mode-row">
            <button
              className="btn"
              onClick={async () => {
                try {
                  const result = await api.clearDiscordCache();
                  setCacheReport(result.text);
                  props.toast(result.found ? "Кэш Discord очищен" : "Discord не найден");
                } catch (err) {
                  props.toast(String(err));
                } finally {
                  setConfirmCache(false);
                }
              }}
            >
              Очистить
            </button>
            <button className="btn secondary" onClick={() => setConfirmCache(false)}>
              Отмена
            </button>
          </div>
        </div>
      )}
      {cacheReport && <pre className="cache-report">{cacheReport}</pre>}
      {checks.length > 0 ? (
        <div className="diag-checks">
          {checks.map((item) => (
            <article key={item.id} className={`diag-check ${item.status}`}>
              <span className="diag-icon">{item.status === "ok" ? "✓" : item.status === "warn" ? "⚠" : item.status === "error" ? "✗" : "○"}</span>
              <div>
                <strong>{item.name}</strong>
                <p>{item.summary}</p>
                {item.detail && <small>{item.detail}</small>}
                {item.id === "windivert-conflict" && winDivertStuck && (
                  <button
                    className="btn"
                    disabled={stoppingWinDivert}
                    onClick={async () => {
                      setStoppingWinDivert(true);
                      try {
                        const message = await api.stopWinDivertServices();
                        setReport(await api.diagnostics());
                        props.toast(message || "Службы WinDivert остановлены");
                      } catch (err) {
                        props.toast(String(err));
                      } finally {
                        setStoppingWinDivert(false);
                      }
                    }}
                  >
                    {stoppingWinDivert ? "Остановка…" : "Остановить WinDivert"}
                  </button>
                )}
              </div>
            </article>
          ))}
        </div>
      ) : (
        <p className="muted diag-empty">Нажмите кнопку, чтобы увидеть результат проверки.</p>
      )}
    </section>
  );
}

function LogsDrawer(props: { onClose: () => void; toast: (text: string) => void }) {
  const [lines, setLines] = useState<{ ts_ms: number; stream: string; text: string }[]>([]);
  const bodyRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const load = () => api.winwsLogs().then(setLines).catch(() => undefined);
    load();
    const timer = window.setInterval(load, 700);
    return () => window.clearInterval(timer);
  }, []);
  useEffect(() => {
    const node = bodyRef.current;
    if (node) node.scrollTop = node.scrollHeight;
  }, [lines]);
  const text = lines.map((line) => `${new Date(line.ts_ms).toLocaleTimeString()} [${line.stream}] ${line.text}`).join("\n");
  return (
    <aside className="logs-drawer">
      <div className="row">
        <h3>Логи winws2</h3>
        <button className="btn secondary" onClick={props.onClose}>Закрыть</button>
      </div>
      <div className="mode-row">
        <button
          className="btn secondary"
          onClick={async () => {
            await navigator.clipboard.writeText(text || "Логов пока нет");
            props.toast("Логи скопированы");
          }}
        >
          Копировать
        </button>
        <button
          className="btn secondary"
          onClick={async () => {
            await api.clearWinwsLogs();
            setLines([]);
          }}
        >
          Очистить
        </button>
      </div>
      <div className="logs-body" ref={bodyRef}>{text || "Логов пока нет"}</div>
    </aside>
  );
}

function dataPathLabel(snap: Snapshot) {
  if (snap.data_dir) return snap.data_dir;
  return snap.preview ? "%LOCALAPPDATA%\\Aeroway-Preview\\data" : "%LOCALAPPDATA%\\Aeroway";
}

function SettingsPage(props: { snap: Snapshot; toast: (text: string) => void; onRefresh: () => Promise<void> }) {
  const [updateText, setUpdateText] = useState("Проверка ещё не запускалась.");
  const [confirmReset, setConfirmReset] = useState(false);
  return (
    <section className="fill-page settings-page">
      <h2 className="page-title">Настройки</h2>
      <p className="page-sub">Обновления, автозапуск и сведения о программе.</p>
      <div className="settings-columns">
        <div className="settings-col">
          <article className="card">
            <div className="row">
              <h3>Автозапуск с Windows</h3>
              <div className="status-switch">
              <span className={`pill ${props.snap.settings.autostart ? "personal" : ""}`}>
                {props.snap.settings.autostart ? "Вкл" : "Выкл"}
              </span>
              <button
                className={`switch ${props.snap.settings.autostart ? "on" : ""}`}
                onClick={async () => {
                  try {
                    await api.setAutostart(!props.snap.settings.autostart);
                    await props.onRefresh();
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                <i />
              </button>
              </div>
            </div>
            <p className="muted">Запускать Aeroway вместе с Windows.</p>
          </article>
          <article className="card">
            <h3>Резервное копирование</h3>
            <p className="muted">Сохраняет настройки, пользовательские стратегии и списки *-user.txt в один JSON.</p>
            <div className="mode-row">
              <button
                className="btn"
                onClick={async () => {
                  try {
                    const backup = await api.exportBackup();
                    const blob = new Blob([backup.json], { type: "application/json" });
                    const url = URL.createObjectURL(blob);
                    const link = document.createElement("a");
                    link.href = url;
                    link.download = "aeroway-backup.json";
                    link.click();
                    URL.revokeObjectURL(url);
                    props.toast(`Бэкап сохранён: ${backup.path}`);
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                Экспорт настроек
              </button>
              <label className="btn secondary">
                Импорт настроек
                <input
                  type="file"
                  accept=".json,application/json"
                  hidden
                  onChange={async (event) => {
                    const file = event.target.files?.[0];
                    event.target.value = "";
                    if (!file) return;
                    try {
                      const json = await file.text();
                      const report = await api.importBackup(json);
                      await props.onRefresh();
                      props.toast(report);
                    } catch (err) {
                      props.toast(String(err));
                    }
                  }}
                />
              </label>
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
        <div className="settings-col">
          <article className="card">
            <h3>Сворачивание в трей</h3>
            <p className="muted">
              Кнопка «Свернуть» убирает окно в панель задач. Кнопка «Закрыть» прячет Aeroway в трей и выгружает интерфейс.
              Клик по значку в трее снова открывает окно.
            </p>
          </article>
          <article className="card">
            <h3>Обновления</h3>
            <p className="muted">Проверка через update.json. Установка только после вашего решения.</p>
            <button
              className="btn"
              onClick={async () => {
                try {
                  const update = await api.checkUpdate();
                  const text = update ? `Доступна версия ${update.version}` : "Установлена актуальная версия";
                  setUpdateText(text);
                  props.toast(text);
                } catch (err) {
                  props.toast(String(err));
                }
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
            <h3>Файлы и пути</h3>
            <p className="muted">{dataPathLabel(props.snap)}</p>
            <div className="mode-row">
              <button
                className="btn"
                onClick={async () => {
                  try {
                    await api.openDataFolder();
                    props.toast("Папка данных открыта");
                  } catch (err) {
                    props.toast(String(err));
                  }
                }}
              >
                Открыть папку данных
              </button>
              <button className="btn secondary" onClick={() => setConfirmReset(true)}>
                Сбросить настройки
              </button>
            </div>
            {confirmReset && (
              <div className="confirm-box">
                <p>Настройки вернутся к значениям по умолчанию. Личные стратегии и списки *-user.txt останутся.</p>
                <div className="mode-row">
                  <button
                    className="btn"
                    onClick={async () => {
                      try {
                        await api.resetSettings();
                        await props.onRefresh();
                        props.toast("Настройки сброшены");
                      } catch (err) {
                        props.toast(String(err));
                      } finally {
                        setConfirmReset(false);
                      }
                    }}
                  >
                    Сбросить
                  </button>
                  <button className="btn secondary" onClick={() => setConfirmReset(false)}>
                    Отмена
                  </button>
                </div>
              </div>
            )}
          </article>
        </div>
      </div>
    </section>
  );
}
