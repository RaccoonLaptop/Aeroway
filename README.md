<p align="center">
  <img src="Assets/icon-readme.png" alt="Aeroway" width="128">
</p>

<h1 align="center">Aeroway</h1>

<p align="center"><strong>Программа, которая одной кнопкой открывает Discord, YouTube и другие сервисы на Windows.</strong></p>

<p align="center">
  <a href="https://github.com/RaccoonLaptop/Aeroway/releases/latest"><img alt="Версия" src="https://img.shields.io/github/v/release/RaccoonLaptop/Aeroway?style=for-the-badge&labelColor=12151c&color=e0b240&display_name=release&label=%D0%B2%D0%B5%D1%80%D1%81%D0%B8%D1%8F"></a>
  <a href="https://github.com/RaccoonLaptop/Aeroway/releases"><img alt="Скачиваний" src="https://img.shields.io/github/downloads/RaccoonLaptop/Aeroway/total?style=for-the-badge&labelColor=12151c&color=34D399&label=%D1%81%D0%BA%D0%B0%D1%87%D0%B8%D0%B2%D0%B0%D0%BD%D0%B8%D0%B9"></a>
  <a href="https://github.com/RaccoonLaptop/Aeroway/stargazers"><img alt="Звёзды" src="https://img.shields.io/github/stars/RaccoonLaptop/Aeroway?style=for-the-badge&labelColor=12151c&color=e0b240&label=%D0%B7%D0%B2%D1%91%D0%B7%D0%B4%D1%8B"></a>
  <a href="https://t.me/AerowayUI"><img alt="Telegram" src="https://img.shields.io/badge/Telegram-AerowayUI-2AABEE?style=for-the-badge&labelColor=12151c&logo=telegram&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://github.com/RaccoonLaptop/Aeroway/releases/latest/download/Aeroway-Setup.exe"><img alt="Скачать Aeroway 3.0.0" src="https://img.shields.io/badge/%D0%A1%D0%BA%D0%B0%D1%87%D0%B0%D1%82%D1%8C%20v3.0.0-e0b240?style=for-the-badge&logo=github&logoColor=050b1b"></a>
  &nbsp;
  <a href="https://raccoonlaptop.github.io/Aeroway/"><img alt="Руководство пользователя" src="https://img.shields.io/badge/%D0%A0%D1%83%D0%BA%D0%BE%D0%B2%D0%BE%D0%B4%D1%81%D1%82%D0%B2%D0%BE-12151c?style=for-the-badge&logo=readthedocs&logoColor=e0b240"></a>
</p>

Удобная оболочка для стратегий [Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube) и движка [zapret2](https://github.com/bol-van/zapret2) (`winws2`). Не нужно разбираться в командной строке: выберите стратегию и нажмите **Запустить**.

Уже установленная Aeroway обновляется сама, а переход с версии 2.1.20 сохраняет ваши настройки, личные стратегии и списки.

Новости и вопросы — в [Telegram-канале Aeroway](https://t.me/AerowayUI).

<p align="center">
  <img src="docs/screenshots/home-1920x1080.png" alt="Главный экран Aeroway 3.0" width="760">
  <br>
  <em>Главный экран Aeroway 3.0</em>
</p>

> Инструмент для исследовательских и образовательных целей. Используйте по законам своей страны.

---

## Документация

Короткая выжимка — ниже. Подробная установка, антивирус, брандмауэр и ответы на частые вопросы — на сайте [raccoonlaptop.github.io/Aeroway](https://raccoonlaptop.github.io/Aeroway/).

| | |
|---|---|
| [Скачать](https://github.com/RaccoonLaptop/Aeroway/releases/latest/download/Aeroway-Setup.exe) | Установщик `Aeroway-Setup.exe` (v3.0.0), дополнительные библиотеки ставить не нужно |
| [Руководство](https://raccoonlaptop.github.io/Aeroway/) | Быстрый старт, интерфейс, если не работает, файлы и удаление |
| [Донат](https://raccoonlaptop.github.io/Aeroway/donate.html) | Сумму указываете сами, оплата через ЮKassa |
| [Telegram](https://t.me/AerowayUI) | Канал с новостями, обновлениями и вопросами |

---

## Содержание

- [Что это](#что-это)
- [Что умеет программа](#что-умеет-программа)
- [Скриншоты](#скриншоты)
- [Быстрый старт](#быстрый-старт)
- [Интерфейс](#интерфейс)
- [Поддержать](#поддержать)
- [Благодарности](#благодарности)
- [Лицензия](#лицензия)

---

## Что это

Aeroway 3.0.0 запускает готовые стратегии Flowseal 2.0.0 и авторскую стратегию `Niko_ALT11` на современном движке zapret2 (`winws2`).

Интерфейс выполнен в фирменном сине-золотом стиле, работает быстро и без .NET. Программа открывается от имени администратора: Windows спрашивает разрешение один раз при запуске, а не при каждом включении обхода.

---

## Что умеет программа

- **Запуск одной кнопкой** на главном экране и из системного трея, с живым графиком скорости на 60 FPS.
- **Готовые стратегии Flowseal 2.0.0 и `Niko_ALT11`** на движке `winws2`, плюс поддержка собственных стратегий.
- **Тест стратегий в двух режимах** — «Стандартный» (HTTP, TLS и ping) и «DPI 16–20 КБ» с чёткими SVG-флагами стран. Полный проход провайдера или сервиса подсвечивается зелёным, частичный — оранжевым, нулевой — красным. Стратегии с 0% не попадают в Топ-3, а лучшую можно сразу применить одной кнопкой.
- **Редактор стратегий** с номерами строк, подсветкой синтаксиса и проверкой аргументов по официальному мануалу `zapret2` прямо перед сохранением.
- **Цветная диагностика** системы и файлов обхода с быстрыми действиями — включая кнопку «Остановить WinDivert», если служба осталась активной после остановки обхода.
- **Живые логи `winws2`** в реальном времени по кнопке «Логи» в верхней панели окна.
- **Скрытие WinDivert** — по желанию, в разделе «Сервис». Подменяет драйвер на пакет [bol-van windivert-hide](https://github.com/bol-van/zapret-win-bundle/tree/master/windivert-hide) (служба `Monkey`, файл `Monkey64.sys`). По умолчанию выключено.
- **Экспорт и импорт** настроек, личных стратегий и пользовательских списков. Сброс настроек не удаляет ваши личные файлы.
- **Автообновление** программы и компонентов Flowseal, а также **автозапуск** в трее при входе в Windows.

---

## Скриншоты

| Тест стратегий | DPI 16–20 КБ |
| --- | --- |
| ![Тест стратегий](docs/screenshots/test-1920x1080.png) | ![DPI 16–20 КБ](docs/screenshots/test-dpi-1280x800.png) |

| Стратегии | Диагностика |
| --- | --- |
| ![Стратегии](docs/screenshots/strategies-1920x1080.png) | ![Диагностика](docs/screenshots/diagnostics-1920x1080.png) |

| Сервис | Главная |
| --- | --- |
| ![Сервис](docs/screenshots/service-1920x1080.png) | ![Главная](docs/screenshots/home-1920x1080.png) |

Руководство пользователя: [raccoonlaptop.github.io/Aeroway](https://raccoonlaptop.github.io/Aeroway/).

---

## Быстрый старт

1. Скачайте и установите [Aeroway-Setup.exe](https://github.com/RaccoonLaptop/Aeroway/releases/latest/download/Aeroway-Setup.exe).
2. При первом запуске дождитесь загрузки компонентов Flowseal.
3. Добавьте папку `%LOCALAPPDATA%\Aeroway` в исключения антивируса и разрешите `Aeroway.exe` и `winws2.exe` в брандмауэре. Подробнее по шагам — в [руководстве](https://raccoonlaptop.github.io/Aeroway/).
4. Подтвердите запуск от имени администратора, выберите стратегию на главной и нажмите **Запустить**.

Зелёная иконка в трее — обход работает. Синяя — остановлен. Правый клик по иконке: статус, запуск, остановка, открыть окно, выход.

---

## Интерфейс

| Раздел | Что там |
|---|---|
| **Главная** | Выбор стратегии, кнопка запуска, живой график скорости и статус обхода |
| **Стратегии** | Готовые и личные стратегии, встроенный редактор с проверкой синтаксиса `winws2` |
| **Тест стратегий** | Режимы «Стандартный» и «DPI 16–20 КБ», Топ-3, SVG-флаги стран и применение одной кнопкой |
| **Списки** | Редактирование списков доменов и IP-адресов (общих и пользовательских) |
| **Сервис** | Game Filter, IPSet, скрытие WinDivert, YouTube WS, обновления Flowseal и программы |
| **Диагностика** | Цветная проверка `winws2.exe`, WinDivert, сети и быстрые действия |
| **Настройки** | Автозапуск, трей, анимация фона, экспорт, импорт и сброс настроек |

В верхней панели окна всегда доступна кнопка **Логи** для просмотра вывода `winws2` в реальном времени.

Если обход не запускается или нужно полностью удалить программу, всё подробно разобрано в [руководстве](https://raccoonlaptop.github.io/Aeroway/).

### Античит и WinDivert

В «Сервисе» есть тумблер **«Скрыть WinDivert от античита»**. Он выключен, пока вы не включите его сами. Включение останавливает обход, удаляет службы `WinDivert` и `WinDivert14` и кладёт рядом с `winws2.exe` файлы из официального пакета bol-van: пропатченный `WinDivert.dll` и `Monkey64.sys`. Следующий запуск поднимает службу `Monkey`. Выключение останавливает обход, удаляет службу `Monkey` и возвращает обычные `WinDivert.dll` и `WinDivert64.sys`.

Там же переключается **YouTube WS** — отдельный профиль загрузки видео (по умолчанию включён `ws-disorder`).

Так рекомендует [Flowseal](https://github.com/Flowseal/zapret-discord-youtube/blob/main/README.md) (раздел «Античит ругается на WinDivert»): [bol-van/zapret-win-bundle, windivert-hide](https://github.com/bol-van/zapret-win-bundle/tree/master/windivert-hide).

Скрытие помогает, только если проверка ищет службу `WinDivert` или файл `WinDivert64.sys`. Имя устройства по-прежнему `WinDivert`, и некоторые античиты всё равно могут выдать бан. Ручное переименование службы в `aaaaaaaaa` не используется.

---

## Поддержать

Если программа пригодилась:

- [поставьте звезду](https://github.com/RaccoonLaptop/Aeroway) на этой странице;
- [поддержите проект](https://raccoonlaptop.github.io/Aeroway/donate.html) — сумму указываете сами, оплата через ЮKassa;
- напишите в [Telegram](https://t.me/AerowayUI), какая стратегия заработала у вашего провайдера.

---

## Благодарности

- [bol-van/zapret2](https://github.com/bol-van/zapret2) — движок обхода DPI (`winws2`).
- [Flowseal/zapret-discord-youtube](https://github.com/Flowseal/zapret-discord-youtube) — стратегии и списки.

## Лицензия

MIT, см. [LICENSE](LICENSE). Движок zapret распространяется по своей лицензии.
