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
- Тест стратегий написан на Rust (`tokio` + `reqwest`): HTTPS/TLS, ping, кнопка «Стоп», сортировка лучших результатов.
- YouTube WS по умолчанию `ws-disorder`. Скрытие WinDivert / служба `Monkey` по умолчанию выключены.
- Настройки и `test_results.json` хранятся в `%LOCALAPPDATA%\Aeroway`.

## Сборка

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cd apps/aeroway-tauri && npm ci && npm run build
cargo build -p aeroway-tauri --release
```

Windows-установщик собирает workflow `.github/workflows/windows-installers.yml`: `Aeroway-Setup.exe`. После установки программа лежит в `%LOCALAPPDATA%\Aeroway\Aeroway.exe`.

## Лицензия

MIT, см. [LICENSE](LICENSE). Движок zapret распространяется по своей лицензии.
