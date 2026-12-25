# Smooth RU

Оболочка для Windows 11: вместо панели задач — плавающая панель из «островов». Это изменённая версия
[Smooth](https://github.com/fursonek/smooth) с чтением заряда беспроводных устройств из
[BatteryHub](https://github.com/ferloom/Wireless-Device-Battery-Monitor).

## Что изменено (декабрь 2026)

- русский язык интерфейса;
- остров с зарядом мыши, гарнитуры, клавиатуры и геймпада;
- кнопка «Свернуть все окна» в углу экрана;
- свои острова (до четырёх): приложения и значки из «В фоне» переносятся перетаскиванием, переставляются и сворачиваются;
- порядок островов меняется в настройках, «пилюлю» можно спрятать;
- всё в одном `exe`, который сам себя устанавливает;
- проверка обновлений по умолчанию выключена.

## Установка

Скачайте `Smooth-Setup.exe` из раздела Releases и запустите. Права администратора не нужны.
Удалить можно через «Установленные приложения».

## Сборка

Нужны Rust (`stable-x86_64-pc-windows-msvc`) и инструменты сборки Visual Studio.

```powershell
cargo build --release
```

Готовый файл: `target\release\smooth.exe`. Чтобы он работал как установщик, переименуйте его в `Smooth-Setup.exe`.

## Авторы и лицензия

Весь основной код написан авторами Smooth и BatteryHub (и krisgfx9, автором оригинального BatteryHub).
Изменения сделаны с помощью Claude (Anthropic). Лицензия — GPL-3.0, см. [LICENSE](LICENSE),
[batteryhub/LICENSE](batteryhub/LICENSE) и [batteryhub/THIRD-PARTY-NOTICES.md](batteryhub/THIRD-PARTY-NOTICES.md).
Описания оригинальных проектов: [README.upstream.md](README.upstream.md), [batteryhub/README.md](batteryhub/README.md).
