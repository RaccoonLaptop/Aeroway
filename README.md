<p align="center">
  <img src="Assets/icon-readme.png" alt="Aeroway" width="128">
</p>

<h1 align="center">Aeroway</h1>

<p align="center"><strong>Программа, которая одной кнопкой открывает Discord, YouTube и другие сервисы на Windows.</strong></p>

Это черновик переписывания Aeroway на Rust. Общее ядро лежит в `crates/aeroway-core`, интерфейс — Tauri v2 в `apps/aeroway-tauri`. Ветка предназначена для личной проверки установщика на Windows. В `main` ничего не сливается, релизы не публикуются.

## Что изменилось

- Стратегии Flowseal 2.0.0 перенесены в `packaging/strategies.json`.
- Авторская `Niko_ALT11` переписана на синтаксис `winws2`.
- Старый `winws.exe`, `.bat`-стратегии, `service.bat` и PowerShell-тесты больше не используются.
- Тест стратегий написан на Rust (`tokio` + `reqwest`): стандартный режим HTTP/TLS/ping и DPI-проверка TCP 16–20 КБ, кнопка «Стоп», сортировка лучших результатов. Стратегии с результатом 0% не попадают в Топ-3.
- YouTube WS по умолчанию `ws-disorder`. Скрытие WinDivert / служба `Monkey` по умолчанию выключены.
- Настройки и `test_results.json` хранятся в `%LOCALAPPDATA%\Aeroway`.
- Тестовая сборка ставится рядом: `%LOCALAPPDATA%\Aeroway-Preview`, данные — в `%LOCALAPPDATA%\Aeroway-Preview\data`.

## Сборка

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd apps/aeroway-tauri && npm ci && npm run build
cargo build -p aeroway-tauri --release
```

Пайплайн `.github/workflows/release-test.yml` сначала гоняет тесты, clippy, сборку UI и headless smoke со скриншотами, и только потом собирает Inno Setup: продакшн `Aeroway-Setup.exe` и тестовый `Aeroway-Preview-Setup.exe`. Продакшн ставится в `%LOCALAPPDATA%\Aeroway\Aeroway.exe`. Preview ставится в `%LOCALAPPDATA%\Aeroway-Preview` и не трогает глобальную установку Aeroway.

Debug-прогон через tauri-pilot:

```bash
cargo build -p aeroway-tauri --features pilot
# capability pilot-debug подключается конфигом apps/aeroway-tauri/src-tauri/tauri.pilot.conf.json
tauri-pilot run scripts/pilot-smoke.toml
node scripts/ui-smoke.mjs
```

Правила интерфейса: [DESIGN.md](DESIGN.md).

## Лицензия

MIT, см. [LICENSE](LICENSE). Движок zapret распространяется по своей лицензии.
