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
  ["Тест стратегий", "test"],
  ["Списки", "lists"],
  ["Сервис", "service"],
  ["Диагностика", "diagnostics"],
  ["Настройки", "settings"],
];
const viewports = [
  { width: 1920, height: 1080, tag: "1920x1080" },
  { width: 1280, height: 800, tag: "1280x800" },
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
    return issues;
  });
  if (problems.length > 0) {
    throw new Error(`${label}: ${problems.join("; ")}`);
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
      const page = await browser.newPage({ viewport });
      const errors = [];
      page.on("pageerror", (error) => errors.push(String(error)));
      page.on("console", (message) => {
        if (message.type() === "error") errors.push(message.text());
      });
      await page.goto(preview.url, { waitUntil: "networkidle" });
      for (const [label, slug] of pages) {
        await clickNav(page, label);
        if (slug === "home") {
          await page.waitForSelector(".power-status", { timeout: 8000 });
          if (!(await page.getByRole("button", { name: "⚡ Автоподбор" }).count())) {
            throw new Error("на Главной нет кнопки Автоподбор");
          }
          if (!(await page.getByRole("button", { name: "Логи" }).count())) {
            throw new Error("нет кнопки Логи");
          }
          if (!(await page.locator(".home-center").count())) {
            throw new Error("на Главной нет центрирующего блока");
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
        }
        if (slug === "settings" && !(await page.getByRole("button", { name: "Экспорт настроек" }).count())) {
          throw new Error("в Настройках нет экспорта");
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
        }
        if (slug === "test") {
          await page.getByRole("button", { name: "Запустить тест" }).click();
          await page.waitForSelector(".result-row", { timeout: 8000 });
          await page.locator(".result-row").first().click();
          await page.waitForSelector(".detail-grid", { timeout: 8000 });
          await assertDetailColumns(page, `Тест стратегий ${viewport.tag}`);
          await page.getByRole("button", { name: "DPI 16–20 КБ" }).click();
          await page.getByRole("button", { name: "Запустить тест" }).click();
          await page.waitForSelector(".result-row", { timeout: 8000 });
          if (!(await page.locator(".detail-grid.dpi").count())) {
            await page.locator(".result-row").first().click();
          }
          await page.waitForSelector(".detail-grid.dpi", { timeout: 8000 });
          await assertDetailColumns(page, `Тест DPI ${viewport.tag}`);
          await page.getByRole("button", { name: "Стандартный" }).click();
          await page.getByRole("button", { name: "Запустить тест" }).click();
          await page.waitForSelector(".result-row", { timeout: 8000 });
          if (!(await page.locator(".detail-grid.standard").count())) {
            await page.locator(".result-row").first().click();
          }
          await page.waitForSelector(".detail-grid.standard", { timeout: 8000 });
          await assertDetailColumns(page, `Тест стратегий повтор ${viewport.tag}`);
        }
        await assertLayout(page, `${label} ${viewport.tag}`);
        const file = path.join(outDir, `${slug}-${viewport.tag}.png`);
        await page.screenshot({ path: file, fullPage: false });
        report.push(file);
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
