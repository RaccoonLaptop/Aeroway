<p align="center">
  <img src="Assets/icon-readme.png" alt="Aeroway" width="128">
</p>

<h1 align="center">Aeroway</h1>

<p align="center"><strong>Программа, которая одной кнопкой открывает Discord, YouTube и другие сервисы на Windows.</strong></p>

Это черновик переписывания Aeroway на Rust. Общее ядро лежит в `crates/aeroway-core`, поверх него два интерфейса: Tauri v2 (`apps/aeroway-tauri`) и нативный Slint (`apps/aeroway-slint`). Ветка предназначена для личной проверки установщиков на Windows. В `main` ничего не сливается, релизы не публикуются.

## Что изменилось

- Стратегии Flowseal 2.0.0 перенесены в `packaging/strategies.json`.
- Авторская `Niko_ALT11` переписана на синтаксис `winws2`.
- Старый `winws.exe`, `.bat`-стратегии, `service.bat` и PowerShell-тесты больше не используются.
- Тест стратегий написан на Rust (`tokio` + `reqwest`): HTTPS/TLS, ping, кнопка «Стоп», сортировка лучших результатов.
- YouTube WS по умолчанию `ws-disorder`. Скрытие WinDivert / служба `Monkey` по умолчанию выключены.

## Сборка

```bash
cargo test -p aeroway-core
cargo clippy -p aeroway-core --all-targets -- -D warnings
cd apps/aeroway-tauri && npm ci && npm run build
cargo build -p aeroway-tauri --release
cargo build -p aeroway-slint --release
```

Windows-установщики собирает workflow `.github/workflows/windows-installers.yml`: `Aeroway-Tauri-Setup.exe` и `Aeroway-Slint-Setup.exe`.

## Лицензия

MIT, см. [LICENSE](LICENSE). Движок zapret распространяется по своей лицензии.
