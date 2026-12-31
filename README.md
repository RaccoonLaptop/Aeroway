<p align="center">
  <img src="Assets/icon-readme.png" alt="Aeroway" width="128">
</p>

<h1 align="center">Aeroway</h1>

<p align="center"><strong>Программа, которая одной кнопкой открывает Discord, YouTube и другие сервисы на Windows.</strong></p>

Aeroway 3.0.0 — интерфейс для движка `winws2`. Общее ядро написано на Rust (`crates/aeroway-core`), окно собрано на Tauri v2 (`apps/aeroway-tauri`). Эта ветка — черновик для личной проверки установщика. В `main` ничего не сливается, релизы не публикуются.

## Возможности

- Стратегии Flowseal 2.0.0 в `packaging/strategies.json` и авторская `Niko_ALT11` на синтаксисе `winws2`.
- Вкладки: Главная, Стратегии, Тест стратегий, Списки, Сервис, Диагностика, Настройки.
- Тест стратегий в двух режимах: «Стандартный» (HTTP/TLS/ping) и «DPI 16–20 КБ». Стратегии с результатом 0% не попадают в Топ-3.
- Цветная диагностика: BFE, прокси, TCP timestamps, конфликтующие службы, hosts и процессы.
- Живые логи `winws2` открываются кнопкой «Логи» в верхней панели окна.
- Экспорт и импорт настроек, пользовательских стратегий и списков `*-user.txt`. Сброс настроек не удаляет личные стратегии и списки.
- Установка поверх Aeroway 2.1.20 сохраняет `settings.json`, выбранную стратегию и списки `*-user.txt`.

## Скриншоты

Свежие кадры интерфейса собирает CI в артефакт `Aeroway-UI-Screenshots`. В репозиторий картинки не кладутся, чтобы README не ссылался на отсутствующие файлы.

| Экран | Файл в артефакте |
| --- | --- |
| Главная, 1920×1080 | `home-1920x1080.png` |
| Стратегии | `strategies-1920x1080.png` |
| Тест стратегий | `test-1920x1080.png` |
| Списки | `lists-1920x1080.png` |
| Сервис | `service-1920x1080.png` |
| Диагностика | `diagnostics-1920x1080.png` |
| Настройки | `settings-1920x1080.png` |
| Меню трея | `tray-menu.png` |

Руководство пользователя: [docs/index.html](docs/index.html). Правила интерфейса: [DESIGN.md](DESIGN.md).

## Сборка

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd apps/aeroway-tauri && npm ci && npm run build
cargo build -p aeroway-tauri --release
```

Пайплайн `.github/workflows/release-test.yml` сначала гоняет тесты, clippy, сборку UI и headless smoke со скриншотами, и только потом собирает Inno Setup: продакшн `Aeroway-Setup.exe` и тестовый `Aeroway-Preview-Setup.exe`. Продакшн ставится в `%LOCALAPPDATA%\Aeroway\Aeroway.exe` с тем же `AppId`, что и версия 2.1.20. Preview ставится в `%LOCALAPPDATA%\Aeroway-Preview` и не трогает глобальную установку Aeroway.

Клиент 2.1.20 читает `https://raw.githubusercontent.com/RaccoonLaptop/Aeroway/main/update.json` и скачивает ассет `Aeroway-Setup.exe` по полю `installerUrl`. Пока релиз 3.0.0 не опубликован, оба файла `update.json` по-прежнему указывают на 2.1.20.

Debug-прогон через tauri-pilot:

```bash
cargo build -p aeroway-tauri --features pilot
# capability pilot-debug подключается конфигом apps/aeroway-tauri/src-tauri/tauri.pilot.conf.json
tauri-pilot run scripts/pilot-smoke.toml
node scripts/ui-smoke.mjs
```

## Лицензия

MIT, см. [LICENSE](LICENSE). Движок zapret распространяется по своей лицензии.
