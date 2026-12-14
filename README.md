# Sada.muz 0.2.1

Музыкальный плеер для Windows: поиск и воспроизведение треков из **Яндекс.Музыки, SoundCloud, YouTube и Audius**, локальная медиатека, плейлисты, эквалайзер и системный оверлей Windows.

Tauri 2 · Rust · vanilla JS/HTML/CSS.

## Возможности

### Поиск и источники
- Поиск по Яндекс.Музыке, SoundCloud, YouTube и Audius с показом ошибок конкретного провайдера.
- Импорт плейлистов SoundCloud и Яндекс.Музыки по ссылке.
- Синхронизация импортированного плейлиста кнопкой **↻** с отчётом `+добавлено / −удалено / всего`; ручные треки других источников сохраняются.
- История последних поисков в выпадающем списке.

### Воспроизведение
- Очередь: «Играть следующим», панель очереди, перетаскивание, удаление, очистка.
- Shuffle/repeat, громкость/mute.
- Перемотка вперёд и **назад** (fallback для MP3, где Symphonia умеет только forward seek).
- **Живой эквалайзер** (5 полос, пресеты) и нормализация громкости (AGC). Изменения применяются к текущему треку при отпускании ползунка, без «Сохранить».
- Медиа-клавиши Windows и системный оверлей **SMTC**: название, исполнитель, play/pause, next/prev, таймлайн.
- **Discord Rich Presence**: трек, исполнитель и таймер в профиле Discord.
- **Визуализатор**: FFT-спектр в canvas-панели над плеером.

### Библиотека
- Локальные `mp3/flac/wav/ogg/m4a`: теги, длительность, обложки из тегов или `cover.jpg/folder.jpg/front.jpg`.
- Кэш метаданных по пути + mtime + размеру — повторное открытие библиотеки быстрое.
- Обложка плейлиста: мозаика 2×2 или своя картинка (до 1.5 МБ).
- Поиск и сортировка плейлистов, поиск по трекам внутри плейлиста.
- Перетаскивание треков из поиска на карточку плейлиста и перестановка треков внутри плейлиста.
- Тексты песен: Яндекс.Музыка и локальные `.lrc` (кнопка **Aa**).

### Система
- Трей: закрытие окна скрывает приложение; меню «Показать/Выход».
- Single instance: второй запуск фокусирует открытое окно.
- Менеджер кэша: размер, temp/perm, список файлов, удаление по одному и полная очистка.
- Токены хранятся зашифрованными через Windows DPAPI.

## Установка

Скачайте со страницы релизов:

- `sadamuz_0.2.1_x64-setup.exe` — установщик (NSIS, текущий пользователь);
- при необходимости — портативный `sadamuz.exe` (собирается рядом, но в установщик не входит).

Требуется Windows 10/11 и WebView2 Runtime (в Windows 11 уже есть).

Установщик не подписан коммерческим сертификатом, поэтому SmartScreen может показать предупреждение «Неизвестный издатель» — это ожидаемо для сборки без кода подписи.

## Сборка

### Что нужно
- Windows 10/11.
- Rust stable (MSVC toolchain) и Visual Studio Build Tools с C++.
- Node.js 18+.
- `src-tauri/binaries/yt-dlp-x86_64-pc-windows-msvc.exe` и `src-tauri/binaries/ffmpeg-x86_64-pc-windows-msvc.exe` — настоящие бинарники, не Git LFS pointer.
- NSIS Tauri скачивает сам при первой сборке.

### Команда

```powershell
git lfs install
npm install
npm run build
```

`npm run build` сначала выполняет `scripts/check-build.mjs`: проверяет версии и что ffmpeg/yt-dlp — настоящие exe, а не LFS pointer.

Первый релизный билд долгий (release-компиляция Rust). Артефакты:

```
src-tauri/target/release/sadamuz.exe
src-tauri/target/release/bundle/nsis/sadamuz_0.2.1_x64-setup.exe
```

Если `tauri build` пишет `program not found` про `cargo metadata`, добавьте Rust в PATH на текущую сессию:

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
npm run build
```

Установщик — это и есть exe для GitHub Releases. Портативный `sadamuz.exe` можно загрузить отдельно, но ему рядом нужны `ffmpeg.exe` и `yt-dlp.exe` (Tauri кладёт их рядом с установленным exe).

### Если ffmpeg/yt-dlp отсутствуют
Приложение ищет их в таком порядке: переменная окружения → папка рядом с exe → `C:\bin` → PATH.

- `SADAMUZ_FFMPEG` — путь к ffmpeg.
- `SADAMUZ_YTDLP` — путь к yt-dlp.
- `SADA_MUZ_AUDIUS_KEY` — API-ключ Audius.
- `SADA_MUZ_DISCORD_APP_ID` — переопределить Discord Application ID (по умолчанию `1581875117498306592`).

## Релиз на GitHub

1. Версия уже поднята до **0.2.1** в `package.json`, `src-tauri/Cargo.toml` и `src-tauri/tauri.conf.json`.
2. Соберите: `npm run build`.
3. Создайте тег и релиз, например `v0.2.1`.
4. Загрузите в assets:
   - `src-tauri/target/release/bundle/nsis/sadamuz_0.2.1_x64-setup.exe` (обязательно);
   - при желании `sadamuz.exe` (портативный, с оговоркой про ffmpeg/yt-dlp).
5. Не загружайте папку `target` целиком — только эти файлы.

Автообновление в 0.2.1 не подключено: релизы публикуются вручную.

## Проверки

```powershell
npm test
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Ожидание: 33 invoke-команды, 92 id из JS, 95 id в HTML; 15 Rust-тестов.

## Настройки и данные

- Настройки: `%APPDATA%\sadamuz\settings.json`.
- Плейлисты: `%APPDATA%\sadamuz\playlists.json`.
- Кэш: `<медиатека>\.sadamuz_cache`.
- Токены шифруются DPAPI и привязаны к учётной записи Windows.

## Ограничения

- YouTube/SoundCloud/Audius в России обычно требуют VPN.
- Opus/WebM не декодируются rodio и не попадают в медиатеку.
- SMTC и Discord показывают текст/таймер, но без обложки.
- Тексты песен: только Яндекс.Музыка и локальные `.lrc`.
- Сортировка треков внутри плейлиста не сделана — есть поиск.
- Импорт плейлиста Яндекса требует токен и доступ к API.

## Структура

```
src/                 фронтенд (HTML/CSS/JS)
src-tauri/src/       Rust: аудио, провайдеры, кэш, SMTC, Discord, FFT
src-tauri/binaries/  yt-dlp и ffmpeg для бандла
src-tauri/target/    артефакты сборки (не коммитить)
```
