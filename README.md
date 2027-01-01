<p align="center">
  <img src="Assets/icon-readme.png" alt="Aeroway" width="128">
</p>

<h1 align="center">Aeroway</h1>

<p align="center"><strong>Программа, которая одной кнопкой открывает Discord, YouTube и другие сервисы на Windows.</strong></p>

Aeroway 3.0.0 — интерфейс для движка `winws2`. Общее ядро написано на Rust (`crates/aeroway-core`), окно собрано на Tauri v2 (`apps/aeroway-tauri`). Предыдущая версия на C# и WPF сохранена в [`legacy/v2.1.20/`](legacy/v2.1.20/).

## Возможности

- Стратегии Flowseal 2.0.0 в `packaging/strategies.json` и авторская `Niko_ALT11` на синтаксисе `winws2`.
- Вкладки: Главная, Стратегии, Тест стратегий, Списки, Сервис, Диагностика, Настройки.
- Сине-золотой интерфейс и плавный график скорости на 60 FPS.
- Тест стратегий в двух режимах: «Стандартный» (HTTP/TLS/ping) и «DPI 16–20 КБ». В раскрытых DPI-целях стоят SVG-флаги стран. Частичный проход провайдера или сервиса красится оранжевым, полный — зелёным, нулевой — красным. Стратегии с результатом 0% не попадают в Топ-3.
- Цветная диагностика с быстрыми действиями, включая кнопку «Остановить WinDivert», если служба зависла после остановки обхода.
- Редактор стратегий проверяет синтаксис по официальному мануалу `zapret2`, показывает номера строк и подсвечивает ошибки.
- Живые логи `winws2` открываются кнопкой «Логи» в верхней панели окна.
- Экспорт и импорт настроек, пользовательских стратегий и списков `*-user.txt`. Сброс настроек не удаляет личные стратегии и списки.
- Установка поверх Aeroway 2.1.20 сохраняет `settings.json`, выбранную стратегию, `Niko_ALT11` и списки `*-user.txt`.

## Скриншоты

| Главная | Тест стратегий |
| --- | --- |
| ![Главная](docs/screenshots/home-1920x1080.png) | ![Тест стратегий](docs/screenshots/test-1920x1080.png) |

| DPI 16–20 КБ | Диагностика |
| --- | --- |
| ![DPI 16–20 КБ](docs/screenshots/test-dpi-1280x800.png) | ![Диагностика](docs/screenshots/diagnostics-1920x1080.png) |

| Стратегии | Сервис |
| --- | --- |
| ![Стратегии](docs/screenshots/strategies-1920x1080.png) | ![Сервис](docs/screenshots/service-1920x1080.png) |

Руководство пользователя: [raccoonlaptop.github.io/Aeroway](https://raccoonlaptop.github.io/Aeroway/).

## Скачать

Скачайте последний установщик: [Aeroway-Setup.exe](https://github.com/RaccoonLaptop/Aeroway/releases/latest/download/Aeroway-Setup.exe) (страница последнего релиза — [GitHub Releases](https://github.com/RaccoonLaptop/Aeroway/releases/latest)).

## Лицензия

MIT, см. [LICENSE](LICENSE). Движок zapret распространяется по своей лицензии.
