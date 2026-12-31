export type Strategy = {
  id: string;
  name: string;
  description: string;
  tags: string[];
  recommended: boolean;
  personal: boolean;
  editable?: boolean;
  builtin?: boolean;
  overridden?: boolean;
  args?: string[];
};

export type BypassStatus = {
  running: boolean;
  strategy_id: string | null;
  strategy_name: string | null;
  uptime_secs: number | null;
};

export type TargetCheck = {
  key: string;
  group: string;
  ok: boolean;
  latency_ms: number | null;
  ping_ms: number | null;
  detail: string;
  http?: string | null;
  tls12?: string | null;
  tls13?: string | null;
  dpi?: string | null;
};

export type StrategyTestResult = {
  strategy_id: string;
  strategy_name: string;
  score: number;
  ok_count: number;
  fail_count: number;
  avg_latency_ms: number | null;
  pass_percent: number;
  avg_ping_ms: number | null;
  rank: number | null;
  checks: TargetCheck[];
};

export type TestProgress = {
  running: boolean;
  cancelled: boolean;
  finished: boolean;
  current_strategy: string | null;
  current_index: number;
  total: number;
  results: StrategyTestResult[];
  message: string;
};

export type Snapshot = {
  version: string;
  flowseal: string;
  elevated: boolean;
  settings: {
    last_strategy: string;
    youtube_ws: string;
    hide_windivert: boolean;
    autostart: boolean;
    run_as_service: boolean;
  };
  strategies: Strategy[];
  lists: { name: string; user_editable: boolean; protected: boolean }[];
  bypass: BypassStatus;
  youtube_ws: string;
  hide_windivert: boolean;
  game_filter: {
    mode: string;
    tcp_range: string;
    udp_range: string;
  };
  net: {
    bytes_per_second: number;
    flow: number;
    live_label: string;
    ceiling_label: string;
    now_ms: number;
    samples: { tick_ms: number; bytes_per_second: number }[];
  };
  test: TestProgress;
};

export type TestMode = "quick" | "full" | "custom";
export type TestKind = "standard" | "dpi";
export type DiagnosticReport = {
  elevated: boolean;
  winws2_present: boolean;
  lists_present: boolean;
  lua_present: boolean;
  hide_active: boolean;
  strategies_present: boolean;
  notes: string[];
  lines?: string[];
  text?: string;
  bypass: BypassStatus;
};

let mockStrategies: Strategy[] = [];
let strategiesLoaded = false;

async function loadMockStrategies(): Promise<Strategy[]> {
  if (strategiesLoaded && mockStrategies.length > 0) {
    return mockStrategies;
  }
  const response = await fetch("/strategies.json");
  const catalog = (await response.json()) as { strategies: Strategy[] };
  mockStrategies = [...catalog.strategies]
    .map((strategy) => ({ ...strategy, editable: false, builtin: true, overridden: false }))
    .sort((a, b) => {
      if (a.personal !== b.personal) return a.personal ? -1 : 1;
      return a.name.localeCompare(b.name, "ru", { numeric: true });
    });
  strategiesLoaded = true;
  mockSnap.strategies = mockStrategies;
  return mockStrategies;
}

let mockSnap: Snapshot = {
  version: "3.0.0",
  flowseal: "2.0.0",
  elevated: true,
  settings: {
    last_strategy: "niko-alt11",
    youtube_ws: "ws-disorder",
    hide_windivert: false,
    autostart: false,
    run_as_service: false,
  },
  strategies: mockStrategies,
  lists: [
    { name: "ipset-all.txt", user_editable: true, protected: true },
    { name: "ipset-exclude-user.txt", user_editable: true, protected: false },
    { name: "ipset-exclude.txt", user_editable: true, protected: true },
    { name: "list-exclude-user.txt", user_editable: true, protected: false },
    { name: "list-exclude.txt", user_editable: true, protected: true },
    { name: "list-general-user.txt", user_editable: true, protected: false },
    { name: "list-general.txt", user_editable: true, protected: true },
    { name: "list-google.txt", user_editable: true, protected: true },
  ],
  bypass: { running: false, strategy_id: null, strategy_name: null, uptime_secs: null },
  youtube_ws: "ws-disorder",
  hide_windivert: false,
  game_filter: { mode: "disabled", tcp_range: "1024-65535", udp_range: "1024-65535" },
  net: {
    bytes_per_second: 180000,
    flow: 0.89,
    live_label: "1.4 Мбит",
    ceiling_label: "10 Мбит",
    now_ms: 60_000,
    samples: Array.from({ length: 48 }, (_, index) => ({
      tick_ms: index * 1250,
      bytes_per_second: 180000 + Math.round(420000 * (0.5 + 0.5 * Math.sin(index / 3))),
    })),
  },
  test: {
    running: false,
    cancelled: false,
    finished: false,
    current_strategy: null,
    current_index: 0,
    total: 0,
    results: [],
    message: "",
  },
};

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const tauri = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  if (tauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  await loadMockStrategies();
  return mockInvoke<T>(cmd, args);
}

function mockInvoke<T>(cmd: string, args?: Record<string, unknown>): T {
  switch (cmd) {
    case "snapshot":
      if (new URLSearchParams(window.location.search).get("details") && mockSnap.test.results.length === 0) {
        mockInvoke("run_test");
      }
      return structuredClone(mockSnap) as T;
    case "select_strategy": {
      const id = String(args?.strategyId ?? args?.strategy_id ?? "");
      mockSnap.settings.last_strategy = id;
      if (mockSnap.bypass.running) {
        return mockInvoke<T>("start_bypass", { strategyId: id });
      }
      return undefined as T;
    }
    case "start_bypass": {
      const id = String(args?.strategyId ?? args?.strategy_id ?? "general");
      const strategy = mockSnap.strategies.find((s) => s.id === id);
      mockSnap.bypass = {
        running: true,
        strategy_id: id,
        strategy_name: strategy?.name ?? id,
        uptime_secs: 0,
      };
      mockSnap.settings.last_strategy = id;
      return structuredClone(mockSnap.bypass) as T;
    }
    case "stop_bypass":
      mockSnap.bypass = { running: false, strategy_id: null, strategy_name: null, uptime_secs: null };
      return structuredClone(mockSnap.bypass) as T;
    case "set_youtube_ws":
      mockSnap.youtube_ws = String(args?.mode ?? "ws-disorder");
      mockSnap.settings.youtube_ws = mockSnap.youtube_ws;
      return undefined as T;
    case "set_hide_windivert":
      mockSnap.hide_windivert = Boolean(args?.hide);
      mockSnap.settings.hide_windivert = mockSnap.hide_windivert;
      return undefined as T;
    case "set_autostart":
      mockSnap.settings.autostart = Boolean(args?.enabled);
      return undefined as T;
    case "set_run_as_service":
      mockSnap.settings.run_as_service = Boolean(args?.enabled);
      return undefined as T;
    case "set_game_filter": {
      const filter = (args?.filter ?? {}) as Partial<Snapshot["game_filter"]> & {
        tcpRange?: string;
        udpRange?: string;
      };
      mockSnap.game_filter = {
        mode: String(filter.mode ?? "disabled"),
        tcp_range: String(filter.tcp_range ?? filter.tcpRange ?? "1024-65535"),
        udp_range: String(filter.udp_range ?? filter.udpRange ?? "1024-65535"),
      };
      return undefined as T;
    }
    case "read_list":
      return "domain.example.abc\n" as T;
    case "write_list":
      return undefined as T;
    case "save_user_strategy": {
      const name = String(args?.name ?? "").trim();
      const description = String(args?.description ?? "").trim();
      const nextArgs = ((args?.args as string[]) ?? []).map((item) => item.trim()).filter(Boolean);
      if (!name) throw new Error("укажите название стратегии");
      if (nextArgs.length === 0) throw new Error("добавьте хотя бы один аргумент winws2");
      const id = String(args?.id ?? "").trim() || `user-${name.toLowerCase().replace(/[^a-z0-9]+/g, "-") || "strategy"}`;
      const strategy: Strategy = {
        id,
        name,
        description,
        tags: ["личная"],
        recommended: false,
        personal: true,
        editable: true,
        builtin: Boolean(mockSnap.strategies.find((item) => item.id === id)?.builtin),
        overridden: Boolean(mockSnap.strategies.find((item) => item.id === id)?.builtin),
        args: nextArgs,
      };
      mockSnap.strategies = [strategy, ...mockSnap.strategies.filter((item) => item.id !== id)];
      mockStrategies = mockSnap.strategies;
      return structuredClone(strategy) as T;
    }
    case "duplicate_strategy": {
      const source = mockSnap.strategies.find((item) => item.id === String(args?.sourceId ?? args?.source_id ?? ""));
      if (!source) throw new Error("стратегия не найдена");
      const name = String(args?.newName ?? args?.new_name ?? `${source.name} (копия)`);
      return mockInvoke<T>("save_user_strategy", {
        name,
        description: source.description,
        args: source.args ?? [],
      });
    }
    case "delete_user_strategy": {
      const id = String(args?.id ?? "");
      const current = mockSnap.strategies.find((item) => item.id === id);
      if (!current?.editable) throw new Error("удалить можно только пользовательскую стратегию");
      mockSnap.strategies = mockSnap.strategies.filter((item) => item.id !== id);
      mockStrategies = mockSnap.strategies;
      if (mockSnap.settings.last_strategy === id) mockSnap.settings.last_strategy = "niko-alt11";
      return undefined as T;
    }
    case "diagnostics":
      return {
        elevated: true,
        winws2_present: true,
        lists_present: true,
        lua_present: true,
        hide_active: false,
        strategies_present: true,
        notes: ["Проверка в браузере: ядро Tauri недоступно, показан макет."],
        bypass: mockSnap.bypass,
        lines: [
          "✓ Права администратора: есть",
          "✓ Движок winws2.exe: найден",
          "✓ Списки доменов: найдены",
          "✓ Lua-скрипты: найдены",
          "✓ Драйвер WinDivert: штатный (скрытие Monkey выключено)",
          "✓ Каталог стратегий: загружен",
          "○ Обход: остановлен",
          "! Проверка в браузере: ядро Tauri недоступно, показан макет.",
        ],
        text: [
          "✓ Права администратора: есть",
          "✓ Движок winws2.exe: найден",
          "✓ Списки доменов: найдены",
          "✓ Lua-скрипты: найдены",
          "✓ Драйвер WinDivert: штатный (скрытие Monkey выключено)",
          "✓ Каталог стратегий: загружен",
          "○ Обход: остановлен",
          "! Проверка в браузере: ядро Tauri недоступно, показан макет.",
        ].join("\n"),
      } as T;
    case "validate_strategy": {
      const name = String(args?.name ?? "").trim();
      const nextArgs = ((args?.args as string[]) ?? []).map((item) => item.trim()).filter(Boolean);
      const errors: string[] = [];
      if (!name) errors.push("укажите название стратегии");
      if (nextArgs.length === 0) errors.push("добавьте хотя бы один аргумент winws2");
      return { ok: errors.length === 0, errors } as T;
    }
    case "reset_strategy": {
      const id = String(args?.id ?? "");
      const source = mockSnap.strategies.find((item) => item.id === id);
      if (!source) throw new Error("стратегия не найдена");
      return structuredClone(source) as T;
    }
    case "test_progress":
      return structuredClone(mockSnap.test) as T;
    case "cancel_test":
      mockSnap.test.running = false;
      mockSnap.test.cancelled = true;
      mockSnap.test.message = "Тест остановлен";
      return undefined as T;
    case "run_test":
      mockSnap.test = {
        running: false,
        cancelled: false,
        finished: true,
        current_strategy: null,
        current_index: 2,
        total: 2,
        message: "Тест завершён",
        results: [
          {
            strategy_id: "niko-alt11",
            strategy_name: "Niko_ALT11",
            score: 360,
            ok_count: 4,
            fail_count: 0,
            avg_latency_ms: 84,
            pass_percent: 100,
            avg_ping_ms: 42,
            rank: 1,
            checks: [
              { key: "DiscordMain", group: "Discord", ok: true, latency_ms: 72, ping_ms: 40, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
              { key: "YouTubeWeb", group: "YouTube", ok: true, latency_ms: 91, ping_ms: 38, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
              { key: "GoogleMain", group: "Google", ok: true, latency_ms: 70, ping_ms: 30, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
              { key: "CloudflareWeb", group: "Cloudflare", ok: true, latency_ms: 66, ping_ms: 22, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
              { key: "CloudflareDNS", group: "DNS", ok: true, latency_ms: 18, ping_ms: 18, detail: "18 мс", http: "UNSUP", tls12: "UNSUP", tls13: "UNSUP" },
            ],
          },
          {
            strategy_id: "general",
            strategy_name: "general",
            score: 180,
            ok_count: 3,
            fail_count: 2,
            avg_latency_ms: 140,
            pass_percent: 60,
            avg_ping_ms: 55,
            rank: 2,
            checks: [
              { key: "DiscordMain", group: "Discord", ok: true, latency_ms: 120, ping_ms: 55, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
              { key: "YouTubeWeb", group: "YouTube", ok: false, latency_ms: 6000, ping_ms: null, detail: "timeout", http: "ERR", tls12: "ERR", tls13: "ERR" },
              { key: "GoogleMain", group: "Google", ok: true, latency_ms: 90, ping_ms: 40, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "ERR" },
              { key: "CloudflareWeb", group: "Cloudflare", ok: true, latency_ms: 80, ping_ms: 28, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
              { key: "CloudflareDNS", group: "DNS", ok: false, latency_ms: null, ping_ms: null, detail: "нет ответа", http: "UNSUP", tls12: "UNSUP", tls13: "UNSUP" },
            ],
          },
        ],
      };
      return structuredClone(mockSnap.test) as T;
    case "check_update":
      return null as T;
    case "open_url": {
      const url = String(args?.url ?? "");
      if (url) window.open(url, "_blank", "noopener,noreferrer");
      return undefined as T;
    }
    default:
      throw new Error(`unknown command ${cmd}`);
  }
}

export const api = {
  snapshot: () => invoke<Snapshot>("snapshot"),
  start: (strategyId: string) => invoke<BypassStatus>("start_bypass", { strategyId }),
  selectStrategy: (strategyId: string) => invoke<void>("select_strategy", { strategyId }),
  stop: () => invoke<BypassStatus>("stop_bypass"),
  setYoutubeWs: (mode: string) => invoke<void>("set_youtube_ws", { mode }),
  setHideWinDivert: (hide: boolean) => invoke<void>("set_hide_windivert", { hide }),
  setAutostart: (enabled: boolean) => invoke<void>("set_autostart", { enabled }),
  setRunAsService: (enabled: boolean) => invoke<void>("set_run_as_service", { enabled }),
  setGameFilter: (filter: Snapshot["game_filter"]) =>
    invoke<void>("set_game_filter", {
      filter: { mode: filter.mode, tcpRange: filter.tcp_range, udpRange: filter.udp_range },
    }),
  readList: (name: string) => invoke<string>("read_list", { name }),
  writeList: (name: string, contents: string) => invoke<void>("write_list", { name, contents }),
  diagnostics: () => invoke<DiagnosticReport>("diagnostics"),
  saveUserStrategy: (payload: { id?: string | null; name: string; description: string; args: string[] }) =>
    invoke<Strategy>("save_user_strategy", payload),
  duplicateStrategy: (sourceId: string, newName: string) =>
    invoke<Strategy>("duplicate_strategy", { sourceId, newName }),
  deleteUserStrategy: (id: string) => invoke<void>("delete_user_strategy", { id }),
  resetStrategy: (id: string) => invoke<Strategy>("reset_strategy", { id }),
  validateStrategy: (name: string, args: string[]) =>
    invoke<{ ok: boolean; errors: string[] }>("validate_strategy", { name, args }),
  showMain: () => invoke<void>("show_main"),
  quitApp: () => invoke<void>("quit_app"),
  hideTrayMenu: () => invoke<void>("hide_tray_menu"),
  testProgress: () => invoke<TestProgress>("test_progress"),
  cancelTest: () => invoke<void>("cancel_test"),
  runTest: (mode: TestMode, strategyIds: string[], kind: TestKind = "standard") =>
    invoke<TestProgress>("run_test", { request: { mode, strategy_ids: strategyIds, kind } }),
  checkUpdate: () => invoke<{ version: string; installerUrl: string } | null>("check_update"),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
};
