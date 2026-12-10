# Sada.muz

Музыкальный плеер для Windows (Tauri 2 + Rust + ванильный JS): поиск и воспроизведение
треков из Яндекс.Музыки, SoundCloud, YouTube и Audius, локальная медиатека и плейлисты.

## Требования

- Windows 10/11, WebView2 Runtime.
- [Rust](https://rustup.rs/) (stable) и MSVC Build Tools.
- Node.js 18+ (для `npm run tauri`).
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) — для YouTube/SoundCloud.
- [ffmpeg](https://ffmpeg.org/) — для конвертации в mp3 (без него YouTube/SoundCloud не играют).

`yt-dlp` ищется в таком порядке: переменная `SADAMUZ_YTDLP` → `C:\bin\yt-dlp.exe` → `yt-dlp` из PATH.

## Запуск

```powershell
npm install
npm run tauri dev      # разработка
npm run tauri build    # сборка установщика
```

Проверки:

```powershell
npm test                                   # smoke: id в HTML, команды invoke, permissions
cargo test --manifest-path src-tauri/Cargo.toml --lib
```

Очистить build-артефакты (папка `src-tauri/target`, ~1.5 ГБ):

```powershell
npm run clean
```

## Настройки и токены

Настройки лежат в `%APPDATA%\sadamuz\settings.json`, плейлисты — рядом в `playlists.json`.

- **Яндекс.Музыка** — нужен OAuth-токен, а не Client ID (подсказка в приложении).
- **Audius** — API Key можно вставить в настройках или задать `SADA_MUZ_AUDIUS_KEY`.
- **SoundCloud** — отдельный Client ID не нужен: поиск идёт через `yt-dlp`.
- Токены сохраняются зашифрованными через Windows DPAPI (привязаны к учётной записи).

Кэш скачанных треков — `<медиатека>\.sadamuz_cache`. Временные файлы удаляются при старте,
постоянные — по кнопке «Очистить кэш». Общий размер ограничен 2 ГБ, при превышении
сначала удаляются самые старые временные файлы.

## Возможности

- Поиск по четырём платформам с показом ошибок конкретного провайдера.
- Импорт плейлистов SoundCloud и Яндекс.Музыки по ссылке.
- Очередь, shuffle/repeat, перемотка, громкость/mute.
- Локальные `mp3/flac/wav/ogg/m4a`, импорт папки в медиатеку.
- Кэш по ID трека (без коллизий по названию), постоянный/временный режим.
- Выбор качества Яндекса: mp3 или lossless FLAC.

## Ограничения

- YouTube/SoundCloud/Audius в России обычно требуют VPN.
- Opus/WebM не декодируются rodio; такие файлы не попадают в медиатеку.
- Импорт плейлиста Яндекса требует токен и доступ к API.
- Длинные треки (>1 ч) поддерживаются, но вручную не тестировались.
