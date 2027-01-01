export type StrategyIssue = {
  message: string;
  token: string;
  line: number;
  index: number;
};

export type StrategyValidation = {
  ok: boolean;
  errors: string[];
  issues?: StrategyIssue[];
};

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
  dpi_blocked?: boolean;
  kind?: "standard" | "dpi";
  checks: TargetCheck[];
};

export type TestModeProgress = {
  finished: boolean;
  cancelled: boolean;
  current_strategy: string | null;
  current_index: number;
  total: number;
  results: StrategyTestResult[];
  message: string;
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
  kind?: "standard" | "dpi";
  standard?: TestModeProgress;
  dpi?: TestModeProgress;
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
  preview?: boolean;
  data_dir?: string;
  game_filter: {
    mode: string;
    tcp_range: string;
    udp_range: string;
  };
  ipset?: {
    mode: string;
    lines: number;
    backup_present: boolean;
  };
  active_fakes?: {
    files: string[];
    discord: string;
    game: string;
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

export type TestMode = "full" | "custom";
export type TestKind = "standard" | "dpi";
export type DiagnosticStatus = "ok" | "warn" | "error" | "info";

export type DiagnosticCheck = {
  id: string;
  name: string;
  status: DiagnosticStatus;
  summary: string;
  detail?: string | null;
};

export type DiagnosticReport = {
  elevated: boolean;
  winws2_present: boolean;
  lists_present: boolean;
  lua_present: boolean;
  hide_active: boolean;
  strategies_present: boolean;
  notes: string[];
  checks?: DiagnosticCheck[];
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

let mockWinDivertStuck =
  typeof window !== "undefined" && new URLSearchParams(window.location.search).get("windivert") === "stuck";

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
  preview: true,
  data_dir: "%LOCALAPPDATA%\\Aeroway-Preview\\data",
  game_filter: { mode: "disabled", tcp_range: "1024-65535", udp_range: "1024-65535" },
  ipset: { mode: "none", lines: 1, backup_present: false },
  active_fakes: {
    files: ["stun", "stun2", "quic_initial_www_google_com", "tls_clienthello_www_google_com"],
    discord: "quic_initial_www_google_com",
    game: "stun",
  },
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
  test: emptyTestProgress(),
};

function emptyModeProgress() {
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

function emptyTestProgress(): TestProgress {
  return {
    running: false,
    cancelled: false,
    finished: false,
    current_strategy: null,
    current_index: 0,
    total: 0,
    results: [],
    message: "",
    kind: "standard",
    standard: emptyModeProgress(),
    dpi: emptyModeProgress(),
  };
}

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const tauri = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  if (tauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  await loadMockStrategies();
  return await mockInvoke<T>(cmd, args);
}

let mockTestTimer: number | undefined;

function mockInvoke<T>(cmd: string, args?: Record<string, unknown>): T | Promise<T> {
  switch (cmd) {
    case "snapshot":
      if (new URLSearchParams(window.location.search).get("details") && (mockSnap.test.standard?.results.length ?? 0) === 0) {
        finishMockTest(false);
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
    case "set_ipset_mode": {
      const mode = String(args?.mode ?? "none");
      mockSnap.ipset = {
        mode,
        lines: mode === "any" ? 0 : mode === "none" ? 1 : 128,
        backup_present: mode !== "loaded",
      };
      return structuredClone(mockSnap.ipset) as T;
    }
    case "update_ipset":
      mockSnap.ipset = { mode: "loaded", lines: 128, backup_present: true };
      return { mode: "loaded", lines: 128, message: "IPSet обновлён: 128 строк, режим loaded" } as T;
    case "check_hosts":
      return { current: false, message: "Требует обновления" } as T;
    case "update_hosts":
      return { updated: true, opened_manual: false, message: "hosts обновлён, резервная копия: hosts.aeroway.bak" } as T;
    case "open_hosts_folder":
    case "open_data_folder":
      return undefined as T;
    case "reset_settings":
      mockSnap.settings = {
        last_strategy: "niko-alt11",
        youtube_ws: "ws-disorder",
        hide_windivert: false,
        autostart: false,
        run_as_service: false,
      };
      mockSnap.youtube_ws = "ws-disorder";
      mockSnap.hide_windivert = false;
      return undefined as T;
    case "set_active_fake": {
      const kind = String(args?.kind ?? "");
      const fake = String(args?.fakeName ?? args?.fake_name ?? "");
      if (!mockSnap.active_fakes) {
        mockSnap.active_fakes = { files: [], discord: "не найден", game: "не найден" };
      }
      if (kind === "discord") mockSnap.active_fakes.discord = fake;
      if (kind === "game") mockSnap.active_fakes.game = fake;
      return structuredClone(mockSnap.active_fakes) as T;
    }
    case "clear_discord_cache":
      return {
        found: true,
        lines: ["✓ Discord: удалён Cache", "✓ Discord: удалён Code Cache", "✓ Discord: удалён GPUCache"],
        text: "✓ Discord: удалён Cache\n✓ Discord: удалён Code Cache\n✓ Discord: удалён GPUCache",
      } as T;
    case "set_game_filter": {
      const filter = (args?.filter ?? {}) as Partial<Snapshot["game_filter"]>;
      if (!filter.tcp_range || !filter.udp_range) {
        throw new Error("invalid args `filter` for command `set_game_filter`: missing field `tcp_range`");
      }
      mockSnap.game_filter = {
        mode: String(filter.mode ?? mockSnap.game_filter.mode),
        tcp_range: String(filter.tcp_range),
        udp_range: String(filter.udp_range),
      };
      return undefined as T;
    }
    case "stop_windivert_services": {
      mockWinDivertStuck = false;
      return "Службы WinDivert остановлены" as T;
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
      const broken = nextArgs.find((item) => item === "--templat" || item.startsWith("--templat="));
      if (broken) throw new Error("Ошибка winws2: template 'h' not found");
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
    case "diagnostics": {
      const checks = [
        { id: "bfe", name: "Base Filtering Engine", status: "ok", summary: "служба запущена" },
        { id: "proxy", name: "Системный прокси", status: "ok", summary: "выключен" },
        { id: "tcp-timestamps", name: "TCP timestamps", status: "warn", summary: "выключены", detail: "Без timestamps часть стратегий работает хуже." },
        { id: "adguard", name: "Adguard", status: "ok", summary: "не найден" },
        { id: "killer", name: "Killer", status: "ok", summary: "не найден" },
        { id: "intel-connectivity", name: "Intel Connectivity", status: "ok", summary: "не найдена" },
        { id: "checkpoint", name: "Check Point", status: "ok", summary: "не найден" },
        { id: "smartbyte", name: "SmartByte", status: "ok", summary: "не найден" },
        { id: "windivert-files", name: "WinDivert64.sys", status: "ok", summary: "WinDivert64.sys на месте" },
        { id: "foreign-bypass", name: "Чужие службы обхода", status: "ok", summary: "не найдены" },
        mockWinDivertStuck
          ? {
              id: "windivert-conflict",
              name: "Служба WinDivert",
              status: "warn",
              summary: "служба активна при остановленном обходе",
              detail: "Возможен зависший или чужой экземпляр: WinDivert",
            }
          : { id: "windivert-conflict", name: "Служба WinDivert", status: "ok", summary: "нет зависшего экземпляра" },
        { id: "vpn", name: "VPN-службы", status: "ok", summary: "не найдены" },
        { id: "secure-dns", name: "Secure DNS", status: "warn", summary: "системный DoH не найден", detail: "Настройте защищённый DNS в браузере или в параметрах Windows." },
        { id: "hosts", name: "Файл hosts", status: "ok", summary: "нет записей youtube.com и youtu.be" },
        { id: "processes", name: "Процессы обхода", status: "ok", summary: "конфликтующих процессов нет" },
        { id: "admin", name: "Права администратора", status: "ok", summary: "есть" },
        { id: "winws2", name: "Движок winws2.exe", status: "ok", summary: "найден" },
        { id: "lists", name: "Списки доменов", status: "ok", summary: "найдены" },
        { id: "lua", name: "Lua-скрипты", status: "ok", summary: "найдены" },
        { id: "strategies", name: "Каталог стратегий", status: "ok", summary: "загружен" },
        { id: "bypass", name: "Обход", status: "info", summary: "остановлен" },
      ];
      const icon = { ok: "✓", warn: "⚠", error: "✗", info: "○" } as const;
      const lines = checks.map((item) => {
        const mark = icon[item.status as keyof typeof icon];
        return item.detail ? `${mark} ${item.name}: ${item.summary} — ${item.detail}` : `${mark} ${item.name}: ${item.summary}`;
      });
      return {
        elevated: true,
        winws2_present: true,
        lists_present: true,
        lua_present: true,
        hide_active: false,
        strategies_present: true,
        notes: [],
        checks,
        lines,
        text: lines.join("\n"),
        bypass: mockSnap.bypass,
      } as T;
    }
    case "validate_strategy": {
      const name = String(args?.name ?? "").trim();
      const rawArgs = ((args?.args as string[]) ?? []).map((item) => item.trim());
      const nextArgs = rawArgs.filter(Boolean);
      const errors: string[] = [];
      if (!name) errors.push("укажите название стратегии");
      if (nextArgs.length === 0) errors.push("добавьте хотя бы один аргумент winws2");
      const issues: { message: string; token: string; line: number; index: number }[] = [];
      rawArgs.forEach((item, index) => {
        if (item === "--templat" || item.startsWith("--templat=")) {
          const message = `Строка ${index + 1}: неизвестный параметр «--templat». Возможно, вы имели в виду «--template»?`;
          errors.push(message);
          issues.push({ message, token: item, line: index + 1, index });
        }
        if (item === "--import=") {
          const message = `Строка ${index + 1}: параметр --import требует имя шаблона`;
          errors.push(message);
          issues.push({ message, token: item, line: index + 1, index });
        }
      });
      return { ok: errors.length === 0, errors, issues } as T;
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
      if (mockTestTimer) window.clearTimeout(mockTestTimer);
      mockTestTimer = undefined;
      mockSnap.test.running = false;
      mockSnap.test.cancelled = true;
      mockSnap.test.message = "Тест остановлен";
      return undefined as T;
    case "run_test": {
      const dpi = String(args?.request && typeof args.request === "object" ? (args.request as { kind?: string }).kind ?? "" : args?.kind ?? "") === "dpi";
      startMockTest(dpi);
      return new Promise<T>((resolve) => {
        mockTestTimer = window.setTimeout(() => {
          mockTestTimer = undefined;
          resolve(finishMockTest(dpi) as T);
        }, 1400);
      });
    }
    case "check_update":
      return null as T;
    case "open_url": {
      const url = String(args?.url ?? "");
      if (url) window.open(url, "_blank", "noopener,noreferrer");
      return undefined as T;
    }
    case "enable_tcp_timestamps":
    case "clear_winws_logs":
      return undefined as T;
    case "winws_logs":
      return [] as T;
    case "export_backup":
      return { path: "браузер", json: JSON.stringify({ version: 1, settings: mockSnap.settings, user_strategies: [], user_lists: {} }) } as T;
    case "import_backup":
      return "Импорт в браузере недоступен" as T;
    case "resize_tray_menu":
    case "hide_tray_menu":
    case "show_main":
    case "quit_app":
      return undefined as T;
    default:
      throw new Error(`unknown command ${cmd}`);
  }
}

function mockResults(dpi: boolean): StrategyTestResult[] {
  return [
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
      dpi_blocked: false,
      kind: dpi ? "dpi" : "standard",
      checks: dpi
        ? [
            { key: "US.CF-01 (Cloudflare)", group: "Cloudflare", ok: true, latency_ms: 320, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.3 с", tls12: "OK · 64 КБ · 0.3 с", tls13: "OK · 64 КБ · 0.4 с" },
            { key: "US.CF-02 (Cloudflare)", group: "Cloudflare", ok: true, latency_ms: 300, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.3 с", tls12: "OK · 64 КБ · 0.3 с", tls13: "OK · 64 КБ · 0.3 с" },
            { key: "CA.CF-02 (Cloudflare)", group: "Cloudflare", ok: true, latency_ms: 340, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.3 с", tls12: "OK · 64 КБ · 0.3 с", tls13: "OK · 64 КБ · 0.4 с" },
            { key: "CA.CF-01 (Cloudflare)", group: "Cloudflare", ok: true, latency_ms: 330, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.3 с", tls12: "OK · 64 КБ · 0.3 с", tls13: "OK · 64 КБ · 0.4 с" },
            { key: "DE.HE-01 (Hetzner)", group: "Hetzner", ok: true, latency_ms: 280, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.2 с", tls12: "OK · 64 КБ · 0.3 с", tls13: "UNSUP" },
          ]
        : [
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
      dpi_blocked: dpi,
      kind: dpi ? "dpi" : "standard",
      checks: dpi
        ? [
            { key: "US.CF-01 (Cloudflare)", group: "Cloudflare", ok: true, latency_ms: 320, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.3 с", tls12: "OK · 64 КБ · 0.3 с", tls13: "OK · 64 КБ · 0.4 с" },
            { key: "US.CF-02 (Cloudflare)", group: "Cloudflare", ok: true, latency_ms: 310, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.3 с", tls12: "OK · 64 КБ · 0.3 с", tls13: "OK · 64 КБ · 0.3 с" },
            { key: "CA.CF-02 (Cloudflare)", group: "Cloudflare", ok: true, latency_ms: 350, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.3 с", tls12: "OK · 64 КБ · 0.3 с", tls13: "OK · 64 КБ · 0.4 с" },
            { key: "CA.CF-01 (Cloudflare)", group: "Cloudflare", ok: false, latency_ms: 5000, ping_ms: null, detail: "DPI 16–20", http: "DPI 16–20 · ↑17200 ↓0 · 5.0 с", tls12: "DPI 16–20 · ↑16800 ↓0 · 5.0 с", tls13: "Сбой" },
            { key: "DE.HE-01 (Hetzner)", group: "Hetzner", ok: true, latency_ms: 410, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.4 с", tls12: "OK · 64 КБ · 0.4 с", tls13: "OK · 64 КБ · 0.5 с" },
            { key: "FR.CNTB-01 (Contabo)", group: "Contabo", ok: true, latency_ms: 390, ping_ms: null, detail: "OK", http: "OK · 64 КБ · 0.4 с", tls12: "OK · 64 КБ · 0.4 с", tls13: "OK · 64 КБ · 0.4 с" },
            { key: "FR.CNTB-02 (Contabo)", group: "Contabo", ok: false, latency_ms: 5000, ping_ms: null, detail: "Сбой", http: "Сбой", tls12: "Сбой", tls13: "Сбой" },
          ]
        : [
            { key: "DiscordMain", group: "Discord", ok: true, latency_ms: 120, ping_ms: 55, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
            { key: "YouTubeWeb", group: "YouTube", ok: true, latency_ms: 110, ping_ms: 48, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
            { key: "YouTubeImage", group: "YouTube", ok: false, latency_ms: 6000, ping_ms: null, detail: "Таймаут", http: "Сбой", tls12: "Сбой", tls13: "Сбой" },
            { key: "GoogleMain", group: "Google", ok: true, latency_ms: 90, ping_ms: 40, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "Сбой" },
            { key: "CloudflareWeb", group: "Cloudflare", ok: true, latency_ms: 80, ping_ms: 28, detail: "HTTP 200", http: "OK", tls12: "OK", tls13: "OK" },
            { key: "CloudflareDNS", group: "DNS", ok: false, latency_ms: null, ping_ms: null, detail: "нет ответа", http: "UNSUP", tls12: "UNSUP", tls13: "UNSUP" },
          ],
    },
  ];
}

function startMockTest(dpi: boolean) {
  const previous = structuredClone(mockSnap.test);
  const slot = {
    finished: false,
    cancelled: false,
    current_strategy: "Niko_ALT11",
    current_index: 1,
    total: 2,
    results: [] as StrategyTestResult[],
    message: "Проверка Niko_ALT11",
  };
  mockSnap.test = {
    running: true,
    cancelled: false,
    finished: false,
    current_strategy: "Niko_ALT11",
    current_index: 1,
    total: 2,
    message: "Проверка Niko_ALT11",
    results: [],
    kind: dpi ? "dpi" : "standard",
    standard: dpi ? previous.standard ?? emptyModeProgress() : slot,
    dpi: dpi ? slot : previous.dpi ?? emptyModeProgress(),
  };
}

function finishMockTest(dpi: boolean) {
  const previous = structuredClone(mockSnap.test);
  const results = mockResults(dpi);
  const slot = {
    finished: true,
    cancelled: false,
    current_strategy: null,
    current_index: 2,
    total: 2,
    results,
    message: "Тест завершён",
  };
  mockSnap.test = {
    running: false,
    cancelled: false,
    finished: true,
    current_strategy: null,
    current_index: 2,
    total: 2,
    message: "Тест завершён",
    results,
    kind: dpi ? "dpi" : "standard",
    standard: dpi ? previous.standard ?? emptyModeProgress() : slot,
    dpi: dpi ? slot : previous.dpi ?? emptyModeProgress(),
  };
  return structuredClone(mockSnap.test);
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
      filter: { mode: filter.mode, tcp_range: filter.tcp_range, udp_range: filter.udp_range },
    }),
  stopWinDivertServices: () => invoke<string>("stop_windivert_services"),
  readList: (name: string) => invoke<string>("read_list", { name }),
  writeList: (name: string, contents: string) => invoke<void>("write_list", { name, contents }),
  diagnostics: () => invoke<DiagnosticReport>("diagnostics"),
  enableTcpTimestamps: () => invoke<void>("enable_tcp_timestamps"),
  setIpsetMode: (mode: string) => invoke<{ mode: string; lines: number; backup_present: boolean }>("set_ipset_mode", { mode }),
  updateIpset: () => invoke<{ mode: string; lines: number; message: string }>("update_ipset"),
  checkHosts: () => invoke<{ current: boolean; message: string }>("check_hosts"),
  updateHosts: () => invoke<{ updated: boolean; opened_manual: boolean; message: string }>("update_hosts"),
  openHostsFolder: () => invoke<void>("open_hosts_folder"),
  openDataFolder: () => invoke<void>("open_data_folder"),
  resetSettings: () => invoke<void>("reset_settings"),
  setActiveFake: (kind: string, fakeName: string) => invoke<NonNullable<Snapshot["active_fakes"]>>("set_active_fake", { kind, fakeName }),
  clearDiscordCache: () => invoke<{ found: boolean; lines: string[]; text: string }>("clear_discord_cache"),
  saveUserStrategy: (payload: { id?: string | null; name: string; description: string; args: string[] }) =>
    invoke<Strategy>("save_user_strategy", payload),
  duplicateStrategy: (sourceId: string, newName: string) =>
    invoke<Strategy>("duplicate_strategy", { sourceId, newName }),
  deleteUserStrategy: (id: string) => invoke<void>("delete_user_strategy", { id }),
  resetStrategy: (id: string) => invoke<Strategy>("reset_strategy", { id }),
  validateStrategy: (name: string, args: string[]) =>
    invoke<StrategyValidation>("validate_strategy", { name, args }),
  showMain: () => invoke<void>("show_main"),
  quitApp: () => invoke<void>("quit_app"),
  hideTrayMenu: () => invoke<void>("hide_tray_menu"),
  resizeTrayMenu: (width: number, height: number) => invoke<void>("resize_tray_menu", { width, height }),
  testProgress: () => invoke<TestProgress>("test_progress"),
  cancelTest: () => invoke<void>("cancel_test"),
  runTest: (mode: TestMode, strategyIds: string[], kind: TestKind = "standard") =>
    invoke<TestProgress>("run_test", { request: { mode, strategy_ids: strategyIds, kind } }),
  checkUpdate: () => invoke<{ version: string; installerUrl: string } | null>("check_update"),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  winwsLogs: () => invoke<{ ts_ms: number; stream: string; text: string }[]>("winws_logs"),
  clearWinwsLogs: () => invoke<void>("clear_winws_logs"),
  exportBackup: () => invoke<{ path: string; json: string }>("export_backup"),
  importBackup: (json: string) => invoke<string>("import_backup", { json }),
};
