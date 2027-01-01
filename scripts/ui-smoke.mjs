#!/usr/bin/env node
/**
 * Headless UI smoke для Aeroway.
 * Открывает 6 вкладок на 1920×1080 и 1280×800, ловит ошибки консоли,
 * проверяет обрезание/переполнение и сохраняет скриншоты.
 *
 * Запуск:
 *   node scripts/ui-smoke.mjs
 *   UI_SMOKE_URL=http://127.0.0.1:4173 node scripts/ui-smoke.mjs
 */

import { createRequire } from "node:module";
import { mkdir, writeFile } from "node:fs/promises";
import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const uiDir = path.join(root, "apps/aeroway-tauri");
const outDir = process.env.UI_SMOKE_OUT || path.join(root, "artifacts/ui-smoke");
const pages = [
  ["Главная", "home"],
  ["Стратегии", "strategies"],
  ["Списки", "lists"],
  ["Тест стратегий", "test"],
  ["Сервис", "service"],
  ["Диагностика", "diagnostics"],
  ["Настройки", "settings"],
];
const viewports = [
  { width: 1920, height: 1080, tag: "1920x1080", scale: 1 },
  { width: 1280, height: 800, tag: "1280x800", scale: 1 },
  { width: 1180, height: 760, tag: "1180x760", scale: 1 },
  { width: 1280, height: 720, tag: "1280x720", scale: 1 },
  { width: 1366, height: 768, tag: "1366x768", scale: 1 },
  { width: 1536, height: 864, tag: "1536x864", scale: 1.25 },
  { width: 1600, height: 900, tag: "1600x900", scale: 1.5 },
  { width: 960, height: 620, tag: "960x620", scale: 1 },
  { width: 960, height: 620, tag: "960x620-dpr125", scale: 1.25 },
];

function loadPlaywright() {
  try {
    return require("playwright");
  } catch {
    try {
      return require(path.join(uiDir, "node_modules/playwright"));
    } catch {
      throw new Error("Не найден playwright. Установите: npm i -D playwright");
    }
  }
}

async function waitForUrl(url, timeoutMs = 30000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      const response = await fetch(url);
      if (response.ok) return;
    } catch {
      // сервер ещё поднимается
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error(`UI не ответил: ${url}`);
}

async function ensurePreview() {
  if (process.env.UI_SMOKE_URL) {
    await waitForUrl(process.env.UI_SMOKE_URL);
    return { url: process.env.UI_SMOKE_URL, stop: async () => undefined };
  }
  const url = "http://127.0.0.1:4173";
  try {
    await waitForUrl(url, 1500);
    return { url, stop: async () => undefined };
  } catch {
    // preview ещё не запущен
  }
  const child = spawn("npm", ["run", "preview", "--", "--host", "127.0.0.1", "--port", "4173"], {
    cwd: uiDir,
    stdio: "ignore",
    detached: false,
  });
  await waitForUrl(url);
  return {
    url,
    stop: async () => {
      child.kill("SIGTERM");
    },
  };
}

async function clickNav(page, label) {
  const buttons = page.locator("button.nav-btn");
  const count = await buttons.count();
  for (let index = 0; index < count; index += 1) {
    const text = (await buttons.nth(index).innerText()).trim();
    if (text.includes(label)) {
      await buttons.nth(index).click();
      return;
    }
  }
  throw new Error(`Не найдена вкладка ${label}`);
}

async function assertApplyButtonsInsideTable(page, label) {
  const problems = await page.evaluate(() => {
    const issues = [];
    const table = document.querySelector(".test-main table.results-table");
    if (!table) return ["нет таблицы результатов"];
    const tableBox = table.getBoundingClientRect();
    const rows = [...table.querySelectorAll("tr.result-row")];
    if (rows.length === 0) return ["нет строк результатов"];
    for (const row of rows) {
      const button = row.querySelector(".apply-btn");
      if (!button) {
        issues.push("в строке нет кнопки Применить");
        continue;
      }
      const box = button.getBoundingClientRect();
      if (box.right > tableBox.right - 1) {
        issues.push(`кнопка Применить выходит за таблицу: ${Math.round(box.right)} > ${Math.round(tableBox.right)}`);
      }
      if (box.left < tableBox.left - 1) {
        issues.push("кнопка Применить выходит за левую границу таблицы");
      }
    }
    return issues;
  });
  if (problems.length > 0) {
    throw new Error(`${label}: ${problems.join("; ")}`);
  }
}

async function assertDpiPartialAndFlags(page, label) {
  const orange = page.locator(".result-row .svc.partial", { hasText: "Cloudflare" });
  if (!(await orange.count())) {
    throw new Error(`${label}: нет оранжевого бейджа частичного прохода Cloudflare`);
  }
  const title = await orange.first().getAttribute("title");
  if (!title || !title.includes("3 из 4")) {
    throw new Error(`${label}: подсказка Cloudflare не показывает 3 из 4`);
  }
  if (!(await page.locator(".detail-grid.dpi .country-flag svg").count())) {
    throw new Error(`${label}: в раскрытой DPI-строке нет SVG-флагов`);
  }
  const rawCodes = await page.evaluate(() => {
    const text = [...document.querySelectorAll(".detail-grid.dpi .detail-target")]
      .map((node) => node.textContent ?? "")
      .join(" ");
    return ["[US]", "[CA]", "[DE]"].filter((code) => text.includes(code));
  });
  if (rawCodes.length > 0) {
    throw new Error(`${label}: в целях остались сырые коды ${rawCodes.join(", ")}`);
  }
}

async function assertDetailColumns(page, label) {
  const problems = await page.evaluate(() => {
    const issues = [];
    const grid = document.querySelector(".detail-grid");
    if (!grid) return ["нет раскрытой таблицы целей"];
    const cells = [...grid.children];
    const columns = grid.classList.contains("dpi") ? 4 : 5;
    for (let index = 0; index < cells.length; index += columns) {
      const row = cells.slice(index, index + columns).map((node) => node.getBoundingClientRect());
      for (let col = 1; col < row.length; col += 1) {
        if (row[col - 1].right > row[col].left + 0.5) {
          issues.push(`колонки наезжают: ${cells[index + col - 1].textContent} / ${cells[index + col].textContent}`);
        }
      }
    }
    return issues;
  });
  if (problems.length > 0) {
    throw new Error(`${label}: ${problems.join("; ")}`);
  }
}

async function assertLayout(page, label) {
  const problems = await page.evaluate(() => {
    const issues = [];
    const content = document.querySelector(".content");
    if (content) {
      const box = content.getBoundingClientRect();
      if (box.width < window.innerWidth * 0.7) {
        issues.push(`узкая рабочая область: ${Math.round(box.width)}px`);
      }
    }
    const nodes = [...document.querySelectorAll("h2, h3, button, .page-title, .card")];
    for (const node of nodes) {
      const style = getComputedStyle(node);
      if (style.display === "none" || style.visibility === "hidden") continue;
      if (node.scrollWidth > node.clientWidth + 2 && style.overflowX === "hidden") {
        issues.push(`обрезан текст: ${(node.textContent || "").trim().slice(0, 40)}`);
      }
    }
    if (document.documentElement.scrollWidth > window.innerWidth + 2) {
      issues.push("горизонтальное переполнение страницы");
    }
    const root = document.getElementById("root");
    if (document.documentElement.scrollWidth > document.documentElement.clientWidth + 1) {
      issues.push("горизонтальный скролл у html");
    }
    if (document.body.scrollWidth > document.body.clientWidth + 1) {
      issues.push("горизонтальный скролл у body");
    }
    if (root && root.scrollWidth > root.clientWidth + 1) {
      issues.push("горизонтальный скролл у #root");
    }
    return issues;
  });
  if (problems.length > 0) {
    throw new Error(`${label}: ${problems.join("; ")}`);
  }
}

async function assertStrategyEditor(page, viewport) {
  const card = page.locator(".strategy-grid .card", { hasText: "Niko_ALT11" }).first();
  await card.getByTitle("Редактор").click();
  await page.waitForSelector(".strategy-editor", { timeout: 8000 });
  await page.waitForTimeout(250);
  const report = await page.evaluate(() => {
    const modal = document.querySelector(".strategy-editor");
    const highlight = document.querySelector(".syntax-highlight");
    const area = document.querySelector("textarea.strategy-args");
    const hint = document.querySelector(".placeholder-hint");
    const gutter = document.querySelector(".syntax-gutter");
    if (!modal || !highlight || !area || !hint || !gutter) {
      return { error: "редактор стратегии не собрал нужные узлы" };
    }
    const viewportHeight = window.innerHeight;
    const modalBox = modal.getBoundingClientRect();
    const buttons = [...document.querySelectorAll(".editor-actions button")].map((button) => {
      const box = button.getBoundingClientRect();
      return {
        text: (button.textContent || "").trim(),
        inside: box.top >= 0 && box.bottom <= viewportHeight && box.height > 0,
      };
    });
    const hintBox = hint.getBoundingClientRect();
    const highlightText = highlight.textContent ?? "";
    const areaText = area.value;
    const normalizedHighlight = highlightText.endsWith("\n") ? highlightText.slice(0, -1) : highlightText;
    const normalizedArea = areaText.endsWith("\n") ? areaText.slice(0, -1) : areaText;
    const required = ["--lua-init=", "--template=", "--import=", "--hostlist="];
    const visible = highlightText;
    area.scrollTop = 48;
    area.dispatchEvent(new Event("scroll"));
    return {
      modalBottom: modalBox.bottom,
      viewportHeight,
      buttons,
      hintInside: hintBox.top >= 0 && hintBox.bottom <= viewportHeight,
      sameText: normalizedHighlight === normalizedArea,
      missingDash: required.filter((token) => !visible.includes(token)),
      gutterScroll: gutter.scrollTop,
      highlightScroll: highlight.scrollTop,
      areaScroll: area.scrollTop,
    };
  });
  if (report.error) throw new Error(`${viewport.tag}: ${report.error}`);
  if (report.modalBottom > report.viewportHeight + 1) {
    throw new Error(`${viewport.tag}: редактор стратегии выходит за нижний край окна`);
  }
  const hidden = report.buttons.filter((button) => !button.inside).map((button) => button.text);
  if (hidden.length > 0) {
    throw new Error(`${viewport.tag}: кнопки редактора вне окна: ${hidden.join(", ")}`);
  }
  for (const name of ["Проверить", "Сохранить", "Отмена"]) {
    if (!report.buttons.some((button) => button.text === name && button.inside)) {
      throw new Error(`${viewport.tag}: в редакторе не видна кнопка ${name}`);
    }
  }
  if (!report.hintInside) {
    throw new Error(`${viewport.tag}: строка плейсхолдеров редактора вне окна`);
  }
  if (!report.sameText) {
    throw new Error(`${viewport.tag}: подсветка синтаксиса не совпадает с текстом редактора`);
  }
  if (report.missingDash.length > 0) {
    throw new Error(`${viewport.tag}: в подсветке пропали ${report.missingDash.join(", ")}`);
  }
  if (report.gutterScroll !== report.areaScroll || report.highlightScroll !== report.areaScroll) {
    throw new Error(`${viewport.tag}: скролл номеров строк, подсветки и текста разъехался`);
  }
  await page.screenshot({
    path: path.join(outDir, `strategy-editor-${viewport.tag}.png`),
    fullPage: false,
  });
  await page.locator(".strategy-editor").getByRole("button", { name: "Отмена" }).click();
  await page.waitForSelector(".strategy-editor", { state: "detached", timeout: 8000 });
}

async function assertStuckWinDivert(page, previewUrl) {
  const url = new URL(previewUrl);
  url.searchParams.set("page", "diagnostics");
  url.searchParams.set("windivert", "stuck");
  await page.goto(url.toString(), { waitUntil: "networkidle" });
  await page.waitForSelector(".diag-check", { timeout: 8000 });
  const card = page.locator(".diag-check", { hasText: "Служба WinDivert" });
  const button = card.getByRole("button", { name: "Остановить WinDivert" });
  if (!(await button.count())) {
    throw new Error("в карточке зависшей службы WinDivert нет кнопки Остановить WinDivert");
  }
  await button.click();
  await page.waitForTimeout(300);
  if (await card.getByRole("button", { name: "Остановить WinDivert" }).count()) {
    throw new Error("после остановки WinDivert кнопка осталась в карточке");
  }
  if (!(await card.getByText("нет зависшего экземпляра").count())) {
    throw new Error("после остановки WinDivert карточка не стала зелёной");
  }
}

async function main() {
  const { chromium } = loadPlaywright();
  await mkdir(outDir, { recursive: true });
  const preview = await ensurePreview();
  const browser = await chromium.launch({
    headless: true,
    args: ["--no-sandbox"],
  });
  const report = [];
  try {
    for (const viewport of viewports) {
      const page = await browser.newPage({
        viewport: { width: viewport.width, height: viewport.height },
        deviceScaleFactor: viewport.scale ?? 1,
      });
      const errors = [];
      page.on("pageerror", (error) => errors.push(String(error)));
      page.on("console", (message) => {
        if (message.type() === "error") errors.push(message.text());
      });
      await page.goto(preview.url, { waitUntil: "networkidle" });
      for (const [label, slug] of pages) {
        await clickNav(page, label);
        if (slug === "home") {
          await page.waitForSelector(".launch-pill", { timeout: 8000 });
          if (!(await page.getByRole("button", { name: "▶ ЗАПУСТИТЬ" }).count())) {
            throw new Error("на Главной нет кнопки ЗАПУСТИТЬ");
          }
          if (!(await page.locator(".sidebar-status", { hasText: "Остановлен" }).count())) {
            throw new Error("в сайдбаре нет плашки Остановлен");
          }
          if (!(await page.locator(".home-autostart", { hasText: "Автозапуск" }).count())) {
            throw new Error("под кнопкой запуска нет тумблера Автозапуск");
          }
          if (!(await page.locator(".titlebar-brand", { hasText: "Автор: Niko" }).count())) {
            throw new Error("в верхней панели нет подписи автора");
          }
          if (await page.locator(".sidebar .brand").count()) {
            throw new Error("крупный логотип остался в сайдбаре");
          }
          const navOrder = await page.locator(".nav-btn span").allTextContents();
          const expectedNav = ["Главная", "Стратегии", "Списки", "Тест стратегий", "Сервис", "Диагностика", "Настройки"];
          if (navOrder.join("|") !== expectedNav.join("|")) {
            throw new Error(`порядок вкладок неверный: ${navOrder.join(", ")}`);
          }
          if (!(await page.locator(".status-card", { hasText: "Flowseal" }).count())) {
            throw new Error("в нижней карточке сайдбара нет версии Flowseal");
          }
          if (await page.getByRole("button", { name: "⚡ Автоподбор" }).count()) {
            throw new Error("на Главной осталась кнопка Автоподбор");
          }
          if ((await page.locator("body").innerText()).includes("Автоподбор")) {
            throw new Error("на Главной остался текст Автоподбор");
          }
          if (!(await page.getByRole("button", { name: "Сменить ›" }).count())) {
            throw new Error("на Главной нет кнопки Сменить");
          }
          const strategyCard = await page.locator(".selected-strategy").boundingBox();
          if (!strategyCard || strategyCard.width > 408) {
            throw new Error("карточка выбранной стратегии шире 400px");
          }
          if (strategyCard.height > 110) {
            throw new Error("карточка выбранной стратегии слишком высокая");
          }
          if (!(await page.locator(".titlebar .titlebar-logs").count())) {
            throw new Error("кнопка Логи не стоит в верхней панели");
          }
          if (await page.locator(".status-card .logs-btn, .status-card button", { hasText: "Логи" }).count()) {
            throw new Error("кнопка Логи осталась в нижней карточке сайдбара");
          }
          if (!(await page.locator(".titlebar-logs .logs-icon").count())) {
            throw new Error("у кнопки Логи нет иконки консоли");
          }
          if ((await page.locator(".status-links .status-link").count()) !== 3) {
            throw new Error("в нижней карточке сайдбара нет трёх кнопок ссылок");
          }
          await page.locator(".titlebar-logs").click();
          await page.waitForSelector(".logs-drawer", { timeout: 8000 });
          await page.locator(".logs-drawer").getByRole("button", { name: "Закрыть" }).click();
          if (!(await page.locator(".home-center").count())) {
            throw new Error("на Главной нет центрирующего блока");
          }
          if (!(await page.locator("canvas.home-backdrop").count())) {
            throw new Error("на Главной нет графика скорости");
          }
          const homeBoxes = await page.evaluate(() => {
            const pick = (selector) => document.querySelector(selector)?.getBoundingClientRect();
            return {
              title: pick(".home-title"),
              card: pick(".selected-strategy"),
              chips: pick(".quick-strip"),
              pill: pick(".launch-pill"),
              autostart: pick(".home-autostart"),
              height: window.innerHeight,
              scroll: document.documentElement.scrollHeight,
            };
          });
          const stacked = [homeBoxes.title, homeBoxes.card, homeBoxes.chips, homeBoxes.pill, homeBoxes.autostart];
          if (stacked.some((box) => !box)) {
            throw new Error("на Главной не хватает кнопки, тумблера, карточки или чипов");
          }
          for (let index = 0; index < stacked.length - 1; index += 1) {
            if (stacked[index].bottom > stacked[index + 1].top + 1) {
              throw new Error("элементы Главной налезают друг на друга");
            }
          }
          if (homeBoxes.autostart.bottom > homeBoxes.height - 64) {
            throw new Error("автозапуск Главной заходит на график скорости");
          }
          if (homeBoxes.scroll > homeBoxes.height + 2) {
            throw new Error("Главная прокручивается по вертикали");
          }
        } else {
          await page.waitForSelector(".page-title", { timeout: 8000 });
        }
        await page.waitForTimeout(350);
        if (slug === "diagnostics") {
          const run = page.getByRole("button", { name: "Запустить диагностику" });
          if (await run.count()) await run.click();
          await page.waitForTimeout(250);
          if (await page.locator(".diag-check", { hasText: "Макет браузера" }).count()) {
            throw new Error("карточка макета браузера попала в список проверок");
          }
          const winDivertCard = page.locator(".diag-check", { hasText: "Служба WinDivert" });
          if (await winDivertCard.getByRole("button", { name: "Остановить WinDivert" }).count()) {
            throw new Error("кнопка Остановить WinDivert видна при статусе OK");
          }
          if (viewport.tag === "1280x800") {
            await assertStuckWinDivert(page, preview.url);
          }
        }
        if (slug === "service") {
          for (const mode of ["TCP+UDP", "Только TCP", "Только UDP", "Выключить"]) {
            await page.getByRole("button", { name: mode }).click();
            await page.waitForTimeout(150);
            const toast = await page.locator(".toast").allInnerTexts();
            if (toast.some((text) => text.includes("missing field") || text.includes("tcp_range"))) {
              throw new Error(`режим Game Filter ${mode} завершился ошибкой: ${toast.join(" | ")}`);
            }
          }
        }
        if (slug === "strategies") {
          await page.locator(".titlebar-logs").click();
          await page.waitForSelector(".logs-drawer", { timeout: 8000 });
          const clipped = await page.evaluate(() => {
            const cards = [...document.querySelectorAll(".strategy-grid .card")];
            return cards
              .filter((card) => card.getBoundingClientRect().right > window.innerWidth + 1)
              .map((card) => (card.textContent || "").trim().slice(0, 40));
          });
          if (clipped.length > 0) {
            throw new Error(`карточки стратегий обрезаны при открытых логах: ${clipped.join(", ")}`);
          }
          await page.locator(".logs-drawer").getByRole("button", { name: "Закрыть" }).click();
        }
        if (slug === "settings") {
          await page.waitForTimeout(2800);
          if (!(await page.getByRole("button", { name: "Экспорт настроек" }).count())) {
            throw new Error("в Настройках нет экспорта");
          }
          if (!(await page.getByRole("heading", { name: "Файлы и пути" }).count())) {
            throw new Error("в Настройках нет карточки Файлы и пути");
          }
          if (!(await page.getByRole("button", { name: "Открыть папку данных" }).count())) {
            throw new Error("в Настройках нет кнопки открытия папки данных");
          }
          if (!(await page.getByRole("button", { name: "Сбросить настройки" }).count())) {
            throw new Error("в Настройках нет сброса настроек");
          }
          const backup = await page.locator(".settings-col .card", { hasText: "Резервное копирование" }).boundingBox();
          const about = await page.locator(".settings-col .card", { hasText: "О программе" }).boundingBox();
          if (!backup || !about || about.y - (backup.y + backup.height) > 24) {
            throw new Error("между резервным копированием и сведениями о программе остался пустой разрыв");
          }
        }
        if (slug === "lists") {
          if (!(await page.getByRole("button", { name: "Пользовательские" }).count())) {
            throw new Error("в Списках нет фильтра пользовательских файлов");
          }
          if (!(await page.locator(".list-badge").count())) {
            throw new Error("пользовательские списки не выделены");
          }
        }
        if (slug === "strategies") {
          const chosen = page.getByRole("button", { name: "✓ Выбрана" });
          if (!(await chosen.count()) || !(await chosen.first().isDisabled())) {
            throw new Error("выбранная стратегия не помечена спокойной кнопкой");
          }
          if (viewport.tag === "1280x800" || viewport.tag === "960x620") {
            await assertStrategyEditor(page, viewport);
          }
        }
        if (slug === "test") {
          if (await page.getByRole("button", { name: "Быстрый" }).count()) {
            throw new Error("во вкладке Тест стратегий осталась кнопка Быстрый");
          }
          const fullMode = page.locator(".segment-modes").getByRole("button", { name: "Полный" });
          const customMode = page.locator(".segment-modes").getByRole("button", { name: "Выборочно" });
          if (!(await fullMode.count()) || !(await customMode.count())) {
            throw new Error("во вкладке Тест стратегий нет режимов Полный и Выборочно");
          }
          if (!(await fullMode.evaluate((node) => node.classList.contains("on")))) {
            throw new Error("по умолчанию не выбран режим Полный");
          }
          await customMode.click();
          if (!(await customMode.evaluate((node) => node.classList.contains("on")))) {
            throw new Error("режим Выборочно не включился");
          }
          if (!(await page.locator(".pick-panel").count())) {
            throw new Error("режим Выборочно не показал выбор стратегий");
          }
          await fullMode.click();
          if (!(await fullMode.evaluate((node) => node.classList.contains("on")))) {
            throw new Error("не удалось вернуться в режим Полный");
          }
          await page.getByRole("button", { name: "Запустить тест" }).click();
          await page.waitForSelector(".progress.running", { timeout: 8000 });
          if (!(await page.locator(".mini-spinner").count())) {
            throw new Error("во время стандартного теста нет спиннера");
          }
          if (!(await page.getByText("Тестируется: Niko_ALT11").count())) {
            throw new Error("шапка стандартного теста не показала текущую стратегию");
          }
          if (!(await page.locator(".result-row.is-testing").count()) || !(await page.getByText("Проверка...").count())) {
            throw new Error("текущая строка стандартного теста не подсвечена");
          }
          if (!(await page.locator(".nav-test-pulse").count())) {
            throw new Error("в сайдбаре нет индикатора активного теста");
          }
          await page.getByRole("button", { name: "DPI 16–20 КБ" }).click();
          if (await page.locator(".result-row.is-testing").count()) {
            throw new Error("DPI-режим подсветил строку чужого активного теста");
          }
          if (!(await page.locator(".nav-test-pulse").count())) {
            throw new Error("индикатор теста пропал при переключении режима");
          }
          await page.getByRole("button", { name: "Стандартный" }).click();
          await page.waitForSelector(".result-row:not(.is-testing)", { timeout: 8000 });
          await page.locator(".result-row").first().click();
          await page.waitForSelector(".detail-grid", { timeout: 8000 });
          await assertDetailColumns(page, `Тест стратегий ${viewport.tag}`);
          if (viewport.tag === "1280x800" || viewport.tag === "960x620") {
            await assertApplyButtonsInsideTable(page, `Тест стратегий ${viewport.tag}`);
          }
          await page.getByRole("button", { name: "DPI 16–20 КБ" }).click();
          if (await page.locator(".result-row").count()) {
            throw new Error("после стандартного теста DPI показал чужие результаты");
          }
          if (!(await page.getByText("Проверка 16–20 КБ по провайдерам suite.v2.json:").count())) {
            throw new Error("пустой DPI-режим не показал своё описание");
          }
          if ((await page.locator(".progress-wrap strong").innerText()) !== "0%" || !(await page.getByText("Тест ещё не запускался").count())) {
            throw new Error("незапущенный DPI-режим не показал пустой статус");
          }
          await page.getByRole("button", { name: "Запустить тест" }).click();
          await page.waitForSelector(".progress.running", { timeout: 8000 });
          if (!(await page.getByText("Тестируется: Niko_ALT11").count()) || !(await page.locator(".result-row.is-testing").count())) {
            throw new Error("DPI-тест не показал живой прогресс текущей стратегии");
          }
          await page.waitForSelector(".result-row:not(.is-testing)", { timeout: 8000 });
          if (!(await page.getByRole("columnheader", { name: "Пройдено проверок" }).count())) {
            throw new Error("DPI-таблица потеряла свои колонки");
          }
          if (!(await page.getByRole("columnheader", { name: "Провайдеры и вердикт" }).count())) {
            throw new Error("DPI-таблица не показала провайдеров и вердикт");
          }
          if (!(await page.locator(".detail-grid.dpi").count())) {
            await page.locator(".result-row").first().click();
          }
          await page.waitForSelector(".detail-grid.dpi", { timeout: 8000 });
          await assertDetailColumns(page, `Тест DPI ${viewport.tag}`);
          if (viewport.tag === "1280x800" || viewport.tag === "960x620") {
            await assertApplyButtonsInsideTable(page, `Тест DPI ${viewport.tag}`);
            const generalRow = page.locator(".result-row", { hasText: "general" });
            if (await generalRow.count()) {
              await generalRow.first().click();
              await page.waitForSelector(".detail-grid.dpi", { timeout: 8000 });
            }
            await assertDpiPartialAndFlags(page, `Тест DPI ${viewport.tag}`);
            if (viewport.tag === "1280x800") {
              const file = path.join(outDir, "test-dpi-1280x800.png");
              await page.screenshot({ path: file, fullPage: false });
              report.push(file);
            }
          }
          await page.getByRole("button", { name: "Стандартный" }).click();
          if (!(await page.locator(".result-row").count())) {
            throw new Error("после DPI-теста стандартный режим потерял свои результаты");
          }
          if (!(await page.getByRole("columnheader", { name: "Проход по доменам" }).count())) {
            throw new Error("стандартная таблица потеряла свои колонки");
          }
          if (!(await page.getByRole("columnheader", { name: "Сервисы" }).count())) {
            throw new Error("стандартная таблица не показала сервисы");
          }
          if (await page.getByRole("columnheader", { name: "Пройдено проверок" }).count()) {
            throw new Error("стандартная таблица показала колонки DPI");
          }
          if (!(await page.locator(".detail-grid.standard").count())) {
            await page.locator(".result-row").first().click();
          }
          await page.waitForSelector(".detail-grid.standard", { timeout: 8000 });
          await assertDetailColumns(page, `Тест стратегий повтор ${viewport.tag}`);
          await clickNav(page, "Стратегии");
          await page.waitForSelector(".strategy-grid", { timeout: 8000 });
          if (!(await page.getByText("Топ 1 · 100%").count()) || !(await page.getByText("DPI: ОК").count())) {
            throw new Error("карточки стратегий не показали стандартный результат и отдельный маркер DPI");
          }
          await clickNav(page, "Главная");
          await page.waitForSelector(".launch-pill", { timeout: 8000 });
          if (!(await page.getByRole("button", { name: "▶ ЗАПУСТИТЬ" }).count())) {
            throw new Error("на Главной нет кнопки ЗАПУСТИТЬ");
          }
          if (!(await page.locator(".sidebar-status", { hasText: "Остановлен" }).count())) {
            throw new Error("в сайдбаре нет плашки Остановлен");
          }
          if (!(await page.locator(".home-autostart", { hasText: "Автозапуск" }).count())) {
            throw new Error("под кнопкой запуска нет тумблера Автозапуск");
          }
          if (!(await page.locator(".titlebar-brand", { hasText: "Автор: Niko" }).count())) {
            throw new Error("в верхней панели нет подписи автора");
          }
          if (await page.locator(".sidebar .brand").count()) {
            throw new Error("крупный логотип остался в сайдбаре");
          }
          const navOrder = await page.locator(".nav-btn span").allTextContents();
          const expectedNav = ["Главная", "Стратегии", "Списки", "Тест стратегий", "Сервис", "Диагностика", "Настройки"];
          if (navOrder.join("|") !== expectedNav.join("|")) {
            throw new Error(`порядок вкладок неверный: ${navOrder.join(", ")}`);
          }
          if (!(await page.locator(".status-card", { hasText: "Flowseal" }).count())) {
            throw new Error("в нижней карточке сайдбара нет версии Flowseal");
          }
          if (!(await page.getByText("Топ 1 · 100%").count()) || !(await page.getByText("DPI: ОК").count())) {
            throw new Error("Главная не показала стандартный результат и отдельный маркер DPI");
          }
          await clickNav(page, "Тест стратегий");
          if (!(await page.locator(".detail-grid.standard").count())) {
            await page.locator(".result-row").first().click();
          }
          await page.waitForSelector(".detail-grid.standard", { timeout: 8000 });
        }
        await assertLayout(page, `${label} ${viewport.tag}`);
        if (viewport.tag === "1920x1080" || viewport.tag === "1280x800") {
          const file = path.join(outDir, `${slug}-${viewport.tag}.png`);
          await page.screenshot({ path: file, fullPage: false });
          report.push(file);
        } else {
          report.push(`${slug}-${viewport.tag}`);
        }
      }
      const fatal = errors.filter((item) => !item.includes("Download the React DevTools"));
      if (fatal.length > 0) {
        throw new Error(`Ошибки консоли на ${viewport.tag}: ${fatal.join(" | ")}`);
      }
      await page.close();
    }
    const tray = await browser.newPage({ viewport: { width: 280, height: 320 } });
    const trayErrors = [];
    tray.on("pageerror", (error) => trayErrors.push(String(error)));
    tray.on("console", (message) => {
      if (message.type() === "error") trayErrors.push(message.text());
    });
    const trayUrl = new URL(preview.url);
    trayUrl.searchParams.set("window", "tray");
    await tray.goto(trayUrl.toString(), { waitUntil: "networkidle" });
    await tray.waitForSelector(".tray-menu", { timeout: 8000 });
    await tray.waitForSelector(".tray-select-btn", { timeout: 8000 });
    if (await tray.locator("select").count()) throw new Error("в меню трея остался нативный select");
    if (!(await tray.locator(".tray-select-arrow").count())) throw new Error("в меню трея нет стрелки списка");
    const box = await tray.locator(".tray-menu").boundingBox();
    if (!box) throw new Error("меню трея не отрисовалось");
    await tray.setViewportSize({
      width: Math.max(240, Math.ceil(box.width)),
      height: Math.max(160, Math.ceil(box.height)),
    });
    if (trayErrors.length > 0) {
      throw new Error(`Ошибки консоли меню трея: ${trayErrors.join(" | ")}`);
    }
    const trayFile = path.join(outDir, "tray-menu.png");
    await tray.screenshot({ path: trayFile, fullPage: false });
    report.push(trayFile);
    await tray.close();
  } finally {
    await browser.close();
    await preview.stop();
  }
  await writeFile(path.join(outDir, "report.json"), JSON.stringify({ ok: true, screenshots: report }, null, 2));
  console.log(`UI smoke OK, скриншоты: ${outDir}`);
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
