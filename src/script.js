document.addEventListener('DOMContentLoaded', () => {
    
    // Подключаем API Tauri
    const invoke = window.__TAURI__?.core?.invoke;

    // === SVG-ИКОНКИ ===
    const SVG_MUSIC = `
        <svg class="svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
            <path d="M9 18V5l12-2v13"></path>
            <circle cx="6" cy="18" r="3"></circle>
            <circle cx="18" cy="16" r="3"></circle>
        </svg>`;
    const SVG_IMAGE = `
        <svg class="svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
            <rect x="3" y="3" width="18" height="18" rx="3"></rect>
            <circle cx="8.5" cy="8.5" r="1.5"></circle>
            <path d="m21 15-5-5L5 21"></path>
        </svg>`;
    const SVG_NEXT = `
        <svg class="svg-icon" viewBox="0 0 24 24" fill="currentColor" stroke="none" aria-hidden="true" focusable="false">
            <path d="M6 5.5v13a1 1 0 0 0 1.55.83L17 13.2V18a1 1 0 0 0 2 0V6a1 1 0 0 0-2 0v4.8L7.55 4.67A1 1 0 0 0 6 5.5Z"></path>
        </svg>`;
    const SVG_SYNC = `
        <svg class="svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">
            <path d="M21 12a9 9 0 0 1-15.5 6.3L3 16"></path>
            <path d="M3 21v-5h5"></path>
            <path d="M3 12a9 9 0 0 1 15.5-6.3L21 8"></path>
            <path d="M21 3v5h-5"></path>
        </svg>`;
    const SVG_CLOSE = `
        <svg class="svg-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true" focusable="false">
            <path d="M18 6 6 18M6 6l12 12"></path>
        </svg>`;

    // === ВСПОМОГАТЕЛЬНЫЕ ФУНКЦИИ ===
    function escapeHtml(value) {
        return String(value ?? '').replace(/[&<>"']/g, (ch) => ({
            '&': '&amp;',
            '<': '&lt;',
            '>': '&gt;',
            '"': '&quot;',
            "'": '&#39;'
        }[ch]));
    }

    function safeImageUrl(value) {
        const raw = String(value ?? '');
        try {
            const url = new URL(raw);
            if (url.protocol === 'https:') return url.href;
            if (url.protocol === 'data:' && raw.startsWith('data:image/')) return raw;
            return '';
        } catch {
            return '';
        }
    }

    function formatTime(totalSeconds) {
        const whole = Math.max(0, Math.floor(Number(totalSeconds) || 0));
        const hours = Math.floor(whole / 3600);
        const mins = Math.floor((whole % 3600) / 60);
        const secs = whole % 60;
        return hours > 0
            ? `${hours}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`
            : `${mins}:${String(secs).padStart(2, '0')}`;
    }

    function makeButtonAccessible(element, label, action) {
        element.tabIndex = 0;
        if (!element.querySelector('button')) {
            element.setAttribute('role', 'button');
        }
        element.setAttribute('aria-label', label);
        element.addEventListener('keydown', (event) => {
            if (event.target !== element) return;
            if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault();
                action();
            }
        });
    }

    // === УНИВЕРСАЛЬНЫЕ МОДАЛКИ ===
    document.querySelectorAll('[id$="-modal"]').forEach(modal => {
        modal.setAttribute('role', 'dialog');
        modal.setAttribute('aria-modal', 'true');
        const title = modal.querySelector('h3');
        if (title) {
            if (!title.id) title.id = `${modal.id}-title`;
            modal.setAttribute('aria-labelledby', title.id);
        }
    });

    function focusFirst(modal) {
        if (!modal) return;
        const target = modal.querySelector('input, button, select, textarea, [tabindex]:not([tabindex="-1"])');
        target?.focus();
    }

    function visibleModal() {
        return [...document.querySelectorAll('[id$="-modal"]')]
            .find(modal => modal.style.display === 'flex');
    }

    document.addEventListener('keydown', (event) => {
        const modal = visibleModal();
        if (!modal) return;

        if (event.key === 'Escape') {
            event.preventDefault();
            if (modal.id === 'custom-alert-modal') {
                document.getElementById('custom-alert-ok-btn')?.click();
            } else if (modal.id === 'custom-prompt-modal') {
                document.getElementById('custom-prompt-cancel-btn')?.click();
            } else {
                modal.style.display = 'none';
            }
            return;
        }

        if (event.key !== 'Tab') return;
        const focusable = [...modal.querySelectorAll('button, input, select, textarea, [tabindex]:not([tabindex="-1"])')]
            .filter(element => !element.disabled && element.offsetParent !== null);
        if (focusable.length === 0) return;

        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        if (event.shiftKey && document.activeElement === first) {
            event.preventDefault();
            last.focus();
        } else if (!event.shiftKey && document.activeElement === last) {
            event.preventDefault();
            first.focus();
        }
    });

    const alertQueue = [];
    let alertActive = false;

    function showAlert(text, title = "Сообщение") {
        return new Promise((resolve) => {
            alertQueue.push({ text, title, resolve });
            if (!alertActive) processAlertQueue();
        });
    }

    function processAlertQueue() {
        const modal = document.getElementById('custom-alert-modal');
        const next = alertQueue.shift();
        if (!next) {
            alertActive = false;
            if (modal) modal.style.display = 'none';
            return;
        }

        alertActive = true;
        document.getElementById('custom-alert-title').innerText = next.title;
        document.getElementById('custom-alert-text').innerText = next.text;
        modal.style.display = 'flex';
        focusFirst(modal);

        const okBtn = document.getElementById('custom-alert-ok-btn');
        okBtn.onclick = () => {
            modal.style.display = 'none';
            alertActive = false;
            next.resolve();
            processAlertQueue();
        };
    }

    const promptQueue = [];
    let promptActive = false;

    function showPrompt(text, defaultValue = "", title = "Ввод данных") {
        return new Promise((resolve) => {
            promptQueue.push({ text, defaultValue, title, resolve });
            if (!promptActive) processPromptQueue();
        });
    }

    function processPromptQueue() {
        const modal = document.getElementById('custom-prompt-modal');
        const next = promptQueue.shift();
        if (!next) {
            promptActive = false;
            if (modal) modal.style.display = 'none';
            return;
        }

        promptActive = true;
        const input = document.getElementById('custom-prompt-input');
        document.getElementById('custom-prompt-title').innerText = next.title;
        document.getElementById('custom-prompt-text').innerText = next.text;
        input.value = next.defaultValue || '';
        modal.style.display = 'flex';
        input.focus();

        const okBtn = document.getElementById('custom-prompt-ok-btn');
        const cancelBtn = document.getElementById('custom-prompt-cancel-btn');

        okBtn.onclick = () => {
            modal.style.display = 'none';
            promptActive = false;
            next.resolve(input.value);
            processPromptQueue();
        };
        cancelBtn.onclick = () => {
            modal.style.display = 'none';
            promptActive = false;
            next.resolve(null);
            processPromptQueue();
        };
    }

    function showVpnAlert() {
        if (localStorage.getItem('vpnAlertDismissed') === 'true') return;

        const modal = document.getElementById('vpn-modal');
        if (!modal) return;
        
        modal.style.display = 'flex';
        focusFirst(modal);
        
        document.getElementById('vpn-ok-btn').onclick = () => {
            const dontShow = document.getElementById('vpn-dont-show').checked;
            if (dontShow) {
                localStorage.setItem('vpnAlertDismissed', 'true');
            }
            modal.style.display = 'none';
        };
    }

    function showThanks() {
        if (localStorage.getItem('thanksShown') === 'true') return;

        const modal = document.getElementById('thanks-modal');
        if (!modal) return;
        
        modal.style.display = 'flex';
        focusFirst(modal);
        
        document.getElementById('thanks-ok-btn').onclick = () => {
            modal.style.display = 'none';
            localStorage.setItem('thanksShown', 'true');
        };
    }

    // ==========================================
    // 1. НАСТРОЙКИ
    // ==========================================
    let currentSettings = null;

    async function loadSettings() {
        if (!invoke) return;
        try {
            currentSettings = await invoke('load_settings');
            
            const tokenYandex = document.getElementById('token-yandex');
            const tokenAudius = document.getElementById('token-audius');
            const mediaLibInput = document.getElementById('media-lib-path');

            if (mediaLibInput) mediaLibInput.value = currentSettings.media_lib_dir || '';
            if (tokenYandex) {
                tokenYandex.value = '';
                tokenYandex.placeholder = currentSettings.has_token_yandex
                    ? 'Токен сохранён (оставьте пустым)'
                    : 'Вставьте токен...';
            }
            if (tokenAudius) {
                tokenAudius.value = '';
                tokenAudius.placeholder = currentSettings.has_token_audius
                    ? 'API Key сохранён (оставьте пустым)'
                    : 'Вставьте API Key...';
            }

            const losslessToggle = document.getElementById('yandex-lossless');
            if (losslessToggle) losslessToggle.checked = currentSettings.yandex_lossless ?? false;

            const eqToggle = document.getElementById('eq-enabled');
            if (eqToggle) eqToggle.checked = currentSettings.eq_enabled ?? false;

            const normalizationToggle = document.getElementById('normalization');
            if (normalizationToggle) normalizationToggle.checked = currentSettings.normalization ?? false;

            const discordToggle = document.getElementById('discord-presence');
            if (discordToggle) discordToggle.checked = currentSettings.discord_presence ?? true;

            const savedVolume = Number(currentSettings.volume);
            if (Number.isFinite(savedVolume)) {
                currentVolume = Math.max(0, Math.min(1, savedVolume));
                lastVolume = currentVolume > 0 ? currentVolume : 0.7;
                applyVolume();
            }
            isShuffle = !!currentSettings.shuffle;
            isRepeat = !!currentSettings.repeat;
            document.getElementById('shuffle-btn')?.classList.toggle('active', isShuffle);
            document.getElementById('repeat-btn')?.classList.toggle('active', isRepeat);
            document.getElementById('shuffle-btn')?.setAttribute('aria-pressed', String(isShuffle));
            document.getElementById('repeat-btn')?.setAttribute('aria-pressed', String(isRepeat));

            updateEqAvailability();

            const bands = Array.isArray(currentSettings.eq_bands)
                ? currentSettings.eq_bands
                : [0, 0, 0, 0, 0];
            document.querySelectorAll('.eq-band-input').forEach(input => {
                const band = Number(input.dataset.band);
                if (Number.isFinite(band) && Number.isFinite(Number(bands[band]))) {
                    input.value = bands[band];
                }
                updateEqValue(input);
            });
            
            document.querySelectorAll('.platform-filter').forEach(cb => {
                const val = cb.value;
                if (val === 'yandex') cb.checked = currentSettings.filter_yandex;
                if (val === 'soundcloud') cb.checked = currentSettings.filter_soundcloud;
                if (val === 'audius') cb.checked = currentSettings.filter_audius;
                if (val === 'youtube') cb.checked = currentSettings.filter_youtube;
            });
        } catch (e) {
            console.error("Ошибка загрузки настроек:", e);
        }
    }

    async function saveSettings() {
        if (!invoke) return;
        try {
            const mediaLibDir = document.getElementById('media-lib-path')?.value?.trim() || '';
            if (!mediaLibDir) {
                await showAlert("Укажите папку для музыки в настройках.", "Внимание");
                return;
            }

            const normalizationEnabled = document.getElementById('normalization')?.checked ?? false;
            const eqEnabled = normalizationEnabled
                ? false
                : (document.getElementById('eq-enabled')?.checked ?? false);

            const tokenYandexValue = document.getElementById('token-yandex')?.value?.trim() || '';
            const tokenAudiusValue = document.getElementById('token-audius')?.value?.trim() || '';

            const settings = {
                token_yandex: '',
                token_audius: '',
                filter_yandex: document.querySelector('.platform-filter[value="yandex"]')?.checked ?? true,
                filter_soundcloud: document.querySelector('.platform-filter[value="soundcloud"]')?.checked ?? true,
                filter_audius: document.querySelector('.platform-filter[value="audius"]')?.checked ?? true,
                filter_youtube: document.querySelector('.platform-filter[value="youtube"]')?.checked ?? true,
                yandex_lossless: document.getElementById('yandex-lossless')?.checked ?? false,
                eq_enabled: eqEnabled,
                eq_bands: [0, 1, 2, 3, 4].map(band => {
                    const input = document.querySelector(`.eq-band-input[data-band="${band}"]`);
                    return Number(input?.value || 0);
                }),
                normalization: normalizationEnabled,
                discord_presence: document.getElementById('discord-presence')?.checked ?? true,
                volume: currentVolume,
                shuffle: isShuffle,
                repeat: isRepeat,
                media_lib_dir: mediaLibDir,
            };
            
            await invoke('save_settings', {
                newSettings: settings,
                tokenYandex: tokenYandexValue || null,
                tokenAudius: tokenAudiusValue || null
            });
            const tokenYandexInput = document.getElementById('token-yandex');
            const tokenAudiusInput = document.getElementById('token-audius');
            if (tokenYandexInput) {
                tokenYandexInput.value = '';
                tokenYandexInput.placeholder = tokenYandexValue || currentSettings?.has_token_yandex
                    ? 'Токен сохранён (оставьте пустым)'
                    : 'Вставьте токен...';
            }
            if (tokenAudiusInput) {
                tokenAudiusInput.value = '';
                tokenAudiusInput.placeholder = tokenAudiusValue || currentSettings?.has_token_audius
                    ? 'API Key сохранён (оставьте пустым)'
                    : 'Вставьте API Key...';
            }
            currentSettings = {
                ...settings,
                has_token_yandex: Boolean(tokenYandexValue || currentSettings?.has_token_yandex),
                has_token_audius: Boolean(tokenAudiusValue || currentSettings?.has_token_audius)
            };
            if (!settings.discord_presence) {
                invoke('update_discord', {
                    title: '',
                    artist: '',
                    playing: false,
                    position: 0,
                    duration: 0
                }).catch(() => {});
            }
            await showAlert("Настройки сохранены!", "Успех");
        } catch (e) {
            console.error("Ошибка сохранения настроек:", e);
            await showAlert("Ошибка сохранения: " + e, "Ошибка");
        }
    }

    document.getElementById('save-settings-btn')?.addEventListener('click', saveSettings);

    function formatBytes(bytes) {
        const value = Number(bytes) || 0;
        if (value < 1024) return `${value} Б`;
        if (value < 1024 * 1024) return `${(value / 1024).toFixed(1)} КБ`;
        if (value < 1024 * 1024 * 1024) return `${(value / (1024 * 1024)).toFixed(1)} МБ`;
        return `${(value / (1024 * 1024 * 1024)).toFixed(2)} ГБ`;
    }

    async function refreshCache() {
        if (!invoke) return;

        const info = document.getElementById('cache-info');
        const list = document.getElementById('cache-list');

        try {
            const [stats, files] = await Promise.all([
                invoke('cache_info'),
                invoke('cache_files')
            ]);

            if (info) {
                info.textContent = `Всего: ${formatBytes(stats.total_bytes)} · файлов: ${stats.files} · temp: ${formatBytes(stats.temp_bytes)} · perm: ${formatBytes(stats.perm_bytes)}`;
            }

            if (!list) return;
            list.innerHTML = '';

            files.forEach(file => {
                const row = document.createElement('div');
                row.className = 'cache-row';

                const name = document.createElement('span');
                name.className = 'cache-row-name';
                name.textContent = file.name;

                const size = document.createElement('span');
                size.className = 'cache-row-size';
                size.textContent = formatBytes(file.size);

                const remove = document.createElement('button');
                remove.className = 'cache-remove';
                remove.innerHTML = SVG_CLOSE;
                remove.title = 'Удалить файл';
                remove.addEventListener('click', async () => {
                    const confirm = await showPrompt(
                        `Удалить файл кэша "${file.name}"? Напишите "ДА" для подтверждения:`,
                        "",
                        "Удаление кэша"
                    );
                    if (!confirm || confirm.toUpperCase() !== "ДА") return;
                    try {
                        await invoke('delete_cache_file', { name: file.name });
                        await refreshCache();
                    } catch (e) {
                        await showAlert("Не удалось удалить файл: " + e, "Ошибка");
                    }
                });

                row.append(name, size, remove);
                list.appendChild(row);
            });

            if (files.length === 0) {
                const empty = document.createElement('p');
                empty.className = 'cache-info';
                empty.textContent = 'Кэш пуст';
                list.appendChild(empty);
            }
        } catch (e) {
            if (info) info.textContent = 'Не удалось прочитать кэш: ' + e;
        }
    }

    document.getElementById('cache-refresh-btn')?.addEventListener('click', refreshCache);

    function updateEqValue(input) {
        const value = Number(input.value || 0);
        const label = document.querySelector(`.eq-value[data-band="${input.dataset.band}"]`);
        if (label) label.textContent = `${value > 0 ? '+' : ''}${value}`;
    }

    const EQ_PRESETS = {
        flat: [0, 0, 0, 0, 0],
        bass: [6, 4, 0, -1, 0],
        vocal: [-2, 0, 4, 5, 2],
        rock: [5, 3, -1, 3, 5]
    };

    function updateEqAvailability() {
        const normalization = document.getElementById('normalization');
        const eqToggle = document.getElementById('eq-enabled');
        const disabled = !!(normalization && normalization.checked);

        if (disabled && eqToggle) eqToggle.checked = false;
        if (eqToggle) eqToggle.disabled = disabled;

        document.querySelectorAll('.eq-band-input, .eq-preset').forEach(element => {
            element.disabled = disabled;
        });

        const bands = document.getElementById('eq-bands');
        if (bands) bands.style.opacity = disabled ? '0.45' : '1';
    }

    document.getElementById('normalization')?.addEventListener('change', () => {
        updateEqAvailability();
        applyEqLive(true);
    });

    document.querySelectorAll('.eq-band-input').forEach(input => {
        input.addEventListener('input', () => updateEqValue(input));
        input.addEventListener('change', () => applyEqLive());
    });

    document.getElementById('eq-enabled')?.addEventListener('change', () => applyEqLive(true));

    document.querySelectorAll('.eq-preset').forEach(button => {
        button.addEventListener('click', () => {
            const preset = EQ_PRESETS[button.dataset.preset];
            if (!preset) return;
            document.querySelectorAll('.eq-band-input').forEach(input => {
                const band = Number(input.dataset.band);
                if (Number.isFinite(band)) {
                    input.value = preset[band];
                    updateEqValue(input);
                }
            });
            applyEqLive();
        });
    });

    let eqLiveTimer = null;

    function applyEqLive(force = false) {
        if (!invoke) return;

        clearTimeout(eqLiveTimer);
        eqLiveTimer = setTimeout(() => {
            const normalization = document.getElementById('normalization')?.checked ?? false;
            const eqEnabled = !normalization && (document.getElementById('eq-enabled')?.checked ?? false);
            if (!eqEnabled && !normalization && !force) return;
            const eqBands = [0, 1, 2, 3, 4].map(band => {
                const input = document.querySelector(`.eq-band-input[data-band="${band}"]`);
                return Number(input?.value || 0);
            });

            invoke('set_audio_fx', {
                eqEnabled,
                eqBands,
                normalization
            }).catch(() => {});
        }, 80);
    }

    // ==========================================
    // 2. ВКЛАДКИ
    // ==========================================
    const navItems = document.querySelectorAll('.nav-links li');
    const tabs = document.querySelectorAll('.tab-content');

    navItems.forEach(item => {
        const activate = () => {
            navItems.forEach(nav => {
                nav.classList.remove('active');
                nav.setAttribute('aria-selected', 'false');
            });
            tabs.forEach(tab => tab.classList.remove('active'));

            item.classList.add('active');
            item.setAttribute('aria-selected', 'true');
            const targetId = item.getAttribute('data-target');
            document.getElementById(targetId).classList.add('active');

            if (targetId === 'library-tab') {
                loadLocalTracks();
            }
        };

        item.addEventListener('click', activate);
        item.addEventListener('keydown', (event) => {
            if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault();
                activate();
            }
        });
    });

    // ==========================================
    // 3. ПЛЕЕР
    // ==========================================
    const mainPlayBtn = document.getElementById('main-play-btn');
    const playIcon = document.getElementById('play-icon');
    const pauseIcon = document.getElementById('pause-icon');
    
    const playerTrackTitle = document.querySelector('.track-details h4');
    const playerTrackArtist = document.querySelector('.track-details p');
    const playerCover = document.querySelector('.track-cover-placeholder');

    document.getElementById('prev-btn')?.setAttribute('aria-label', 'Предыдущий трек');
    document.getElementById('next-btn')?.setAttribute('aria-label', 'Следующий трек');
    document.getElementById('main-play-btn')?.setAttribute('aria-label', 'Воспроизвести или поставить на паузу');
    document.getElementById('view-toggle-btn')?.setAttribute('aria-label', 'Переключить вид плейлиста');
    document.querySelectorAll('button svg').forEach(icon => {
        icon.setAttribute('aria-hidden', 'true');
        icon.setAttribute('focusable', 'false');
    });
    document.querySelectorAll('.switch input').forEach(input => {
        const label = input.closest('.setting-row')?.querySelector('h4')?.innerText;
        if (label) input.setAttribute('aria-label', label);
    });
    document.querySelectorAll('.eq-band-input').forEach(input => {
        const band = input.closest('.eq-band');
        const label = band?.querySelector('.eq-name')?.innerText;
        const freq = band?.querySelector('.eq-freq')?.innerText;
        input.setAttribute('aria-label', `Эквалайзер ${label || ''} ${freq || ''}`.trim());
    });
    document.querySelectorAll('input[placeholder], select').forEach(input => {
        if (!input.getAttribute('aria-label')) {
            input.setAttribute('aria-label', input.getAttribute('placeholder') || input.id || 'Поле');
        }
    });

    let isPlaying = false;
    let isLoading = false;
    let pauseAfterLoad = false;
    let currentTrack = null;
    let currentTrackSource = ""; 
    let currentTrackDuration = 0; 
    let currentPosition = 0;
    let currentPlaylist = []; 
    let currentTrackIndex = -1; 
    let currentQueueIsPlaylist = false;
    let currentPlaylistRef = null;
    let isShuffle = false;
    let isRepeat = false;
    let isPlaylistGridView = false; 
    let playRequestId = Date.now();
    let playbackEnded = false;
    let searchTracks = [];
    let searchRequestSeq = 0;

    function updatePlayButton() {
        mainPlayBtn.setAttribute('aria-pressed', String(isPlaying));
        mainPlayBtn.setAttribute('aria-label', isPlaying ? 'Пауза' : 'Воспроизвести');
        if (isPlaying) {
            playIcon.style.display = 'none';
            pauseIcon.style.display = 'block';
            mainPlayBtn.classList.add('playing');
        } else {
            playIcon.style.display = 'block';
            pauseIcon.style.display = 'none';
            mainPlayBtn.classList.remove('playing');
        }
    }

    function setMediaActive(active) {
        if (invoke) invoke('set_media_active', { active }).catch(() => {});
    }

    function updateSmtc(playing = isPlaying) {        if (!invoke || !currentTrack) return;

        invoke('update_smtc', {
            title: currentTrack.title || '',
            artist: currentTrack.artist || '',
            playing,
            position: currentPosition,
            duration: currentTrackDuration || 0
        }).catch(() => {});
    }

    function updateDiscord(playing = isPlaying) {
        if (!invoke || !currentTrack) return;
        if (currentSettings?.discord_presence === false) return;

        invoke('update_discord', {
            title: currentTrack.title || '',
            artist: currentTrack.artist || '',
            playing,
            position: currentPosition,
            duration: currentTrackDuration || 0
        }).catch(() => {});
    }

    function stopAtQueueEnd() {
        isPlaying = false;
        playbackEnded = true;
        updatePlayButton();
        if (invoke) invoke('pause_audio').catch(() => {});
        updateSmtc(false);
        updateDiscord(false);
        const vinyl = document.querySelector('.vinyl-record');
        if (vinyl) vinyl.classList.add('paused');
        document.querySelectorAll('.playing-indicator.active').forEach(indicator => {
            indicator.classList.remove('active');
            indicator.classList.add('paused');
        });
        document.querySelectorAll('.queue-item.active, .track-item.active').forEach(element => {
            element.classList.remove('active');
        });
    }

    function finishPlayLoad(requestId) {
        if (requestId !== playRequestId) return;
        isLoading = false;

        if (pauseAfterLoad) {
            pauseAfterLoad = false;
            isPlaying = false;
            updatePlayButton();
            if (invoke) invoke('pause_audio').catch(() => {});
            updateSmtc(false);
            updateDiscord(false);
        }
    }

    function togglePlayback() {
        if (!currentTrackSource) return;

        if (isLoading) {
            pauseAfterLoad = isPlaying;
            isPlaying = !isPlaying;
            updatePlayButton();
            updateSmtc(isPlaying);
            updateDiscord(isPlaying);
            if (invoke) {
                invoke(isPlaying ? 'resume_audio' : 'pause_audio')
                    .catch(err => console.error("Ошибка переключения во время загрузки:", err));
            }
            return;
        }

        if (playbackEnded && currentPlaylist.length > 0) {
            playTrackByIndex(currentTrackIndex >= 0 ? currentTrackIndex : 0, currentQueueIsPlaylist);
            return;
        }

        isPlaying = !isPlaying;
        updatePlayButton();
        updateSmtc(isPlaying);
        updateDiscord(isPlaying);

        if (invoke) {
            if (isPlaying) {
                invoke('resume_audio').catch(err => console.error("Ошибка resume:", err));
            } else {
                invoke('pause_audio').catch(err => console.error("Ошибка pause:", err));
            }
        }

        const vinyl = document.querySelector('.vinyl-record');
        if (vinyl) {
            if (isPlaying) {
                vinyl.classList.remove('paused');
            } else {
                vinyl.classList.add('paused');
            }
        }

        document.querySelectorAll('.playing-indicator.active').forEach(indicator => {
            indicator.classList.toggle('paused', !isPlaying);
        });
    }

    mainPlayBtn.addEventListener('click', togglePlayback);

    // ==========================================
    // 4. ПОИСК
    // ==========================================
    const searchInput = document.getElementById('search-input');
    if (searchInput) {
        let timeout;
        searchInput.addEventListener('input', (e) => {
            clearTimeout(timeout);
            timeout = setTimeout(() => {
                window.performSearch(e.target.value);
            }, 500);
        });
    }

    window.performSearch = async function(query) {
        const normalized = (query || '').trim();
        if (!invoke) return;
        if (normalized.length < 2) {
            searchRequestSeq++;
            window.renderSearchResults([]);
            renderSearchErrors([]);
            return;
        }

        const seq = ++searchRequestSeq;
        try {
            const response = await invoke('search_all', { query: normalized });
            if (seq !== searchRequestSeq) return;

            const tracks = Array.isArray(response) ? response : (response?.tracks || []);
            const errors = Array.isArray(response) ? [] : (response?.errors || []);
            window.renderSearchResults(tracks);
            renderSearchErrors(errors);
            rememberSearch(normalized);
        } catch (e) {
            if (seq === searchRequestSeq) console.error("Ошибка поиска:", e);
        }
    };

    const SEARCH_HISTORY_KEY = 'sadaSearchHistory';

    function getSearchHistory() {
        try {
            const parsed = JSON.parse(localStorage.getItem(SEARCH_HISTORY_KEY) || '[]');
            return Array.isArray(parsed) ? parsed.filter(item => typeof item === 'string') : [];
        } catch {
            return [];
        }
    }

    function renderSearchHistory() {
        const list = document.getElementById('search-history');
        if (!list) return;
        list.innerHTML = '';
        getSearchHistory().forEach(query => {
            const option = document.createElement('option');
            option.value = query;
            list.appendChild(option);
        });
    }

    function rememberSearch(query) {
        const lower = query.toLowerCase();
        const history = getSearchHistory().filter(item => {
            const itemLower = item.toLowerCase();
            return !itemLower.startsWith(lower) && !lower.startsWith(itemLower);
        });
        const next = [query, ...history].slice(0, 10);
        localStorage.setItem(SEARCH_HISTORY_KEY, JSON.stringify(next));
        renderSearchHistory();
    }

    function renderSearchErrors(errors) {
        const box = document.getElementById('search-errors');
        if (!box) return;

        if (!Array.isArray(errors) || errors.length === 0) {
            box.style.display = 'none';
            box.textContent = '';
            return;
        }

        const names = {
            yandex: 'Яндекс',
            audius: 'Audius',
            soundcloud: 'SoundCloud',
            youtube: 'YouTube'
        };

        box.textContent = errors
            .map(error => {
                const message = String(error.message || '').slice(0, 240);
                return `${names[error.provider] || error.provider}: ${message}`;
            })
            .join('\n');
        box.style.display = 'block';
    }

    // ==========================================
    // 5. РЕНДЕР ПОИСКА
    // ==========================================
    window.renderSearchResults = function(tracks) {
        searchTracks = Array.isArray(tracks) ? tracks : [];

        const listContainer = document.querySelector('#search-tab .track-list');
        if (!listContainer) return;
        listContainer.innerHTML = ''; 

        searchTracks.forEach((track, index) => {
            const cover = safeImageUrl(track.cover_url);
            const addBtnHtml = `
                <button class="add-to-playlist-btn" 
                        data-track-index="${index}"
                            style="
                            background-color: var(--mint-bright);
                            color: var(--black-deep);
                            border: none;
                            width: 28px;
                            height: 28px;
                            border-radius: 6px;
                            font-size: 1.2rem;
                            font-weight: 700;
                            display: flex;
                            align-items: center;
                            justify-content: center;
                            cursor: pointer;
                            margin-left: 15px;
                            transition: transform 0.2s;
                            line-height: 1; 
                            padding-bottom: 2px;
                        "
                >+</button>
            `;

            const queueBtnHtml = `
                <button class="queue-next-btn" data-track-index="${index}" title="Играть следующим">${SVG_NEXT}</button>
            `;

            const trackHTML = `
                <div class="track-item" data-id="${escapeHtml(track.stream_url)}" data-source="${escapeHtml(track.source || '')}" data-duration="${escapeHtml(track.duration || '0')}" data-index="${index}">
                    <div class="playing-indicator"><span></span><span></span><span></span></div>
                    <div class="track-item-cover">
                        ${cover ? `<img src="${escapeHtml(cover)}" alt="Cover">` : SVG_MUSIC}
                    </div>
                    <div class="track-item-info">
                        <h4>${escapeHtml(track.title)} <span class="track-source">${escapeHtml(track.source || '')}</span></h4>
                        <p>${escapeHtml(track.artist)}</p>
                    </div>
                    <div class="track-item-duration">${escapeHtml(track.duration || '')}</div>
                    ${queueBtnHtml}
                    ${addBtnHtml}
                </div>
            `;
            listContainer.insertAdjacentHTML('beforeend', trackHTML);
        });

        attachSearchTrackClicks();
        
        document.querySelectorAll('.add-to-playlist-btn').forEach(btn => {
            btn.addEventListener('click', (e) => {
                e.stopPropagation();
                const trackIndex = parseInt(btn.getAttribute('data-track-index'));
                const track = searchTracks[trackIndex];
                if (track) {
                    openPlaylistModal(track);
                }
            });
        });

        document.querySelectorAll('#search-tab .queue-next-btn').forEach(btn => {
            btn.addEventListener('click', (e) => {
                e.stopPropagation();
                const trackIndex = parseInt(btn.getAttribute('data-track-index'));
                const track = searchTracks[trackIndex];
                if (track) queueTrackNext(track);
            });
        });

        listContainer.querySelectorAll('.track-item').forEach((item, index) => {
            item.draggable = true;
            item.addEventListener('dragstart', (event) => {
                const track = searchTracks[index];
                if (!track || !event.dataTransfer) return;
                event.dataTransfer.effectAllowed = 'copy';
                event.dataTransfer.setData('application/json', JSON.stringify(track));
            });
        });
    };

    function attachSearchTrackClicks() {
        const list = document.querySelector('#search-tab .track-list');
        if (!list) return;

        list.querySelectorAll('.track-item').forEach(item => {
            const action = () => {
                const index = parseInt(item.getAttribute('data-index'), 10);
                if (!Number.isInteger(index) || !searchTracks[index]) return;
                currentPlaylist = [...searchTracks];
                currentQueueIsPlaylist = false;
                currentPlaylistRef = null;
                playTrackByIndex(index, false);
            };
            item.addEventListener('click', action);
            makeButtonAccessible(item, `Воспроизвести ${item.querySelector('h4')?.innerText || 'трек'}`, action);
        });
    }

    // ==========================================
    // 6. ЛОКАЛЬНЫЕ ТРЕКИ
    // ==========================================
    async function loadLocalTracks() {
        if (!invoke) return;
        try {
            if (!Array.isArray(playlists) || playlists.length === 0) {
                await initPlaylists();
            }
            const localTracks = await invoke('get_local_tracks');
            window.renderLibrary(localTracks);
        } catch (e) {
            console.error("Ошибка загрузки локальных треков:", e);
        }
    }

    window.renderLibrary = function(localTracks) {
        if (!Array.isArray(playlists)) return;

        let downloadedPlaylist = playlists.find(pl => pl.name === 'Скачанное');
        if (!downloadedPlaylist) {
            downloadedPlaylist = { name: 'Скачанное', tracks: [], cover: null, local_hidden: [] };
            playlists.unshift(downloadedPlaylist);
        }

        if (!Array.isArray(downloadedPlaylist.local_hidden)) {
            downloadedPlaylist.local_hidden = [];
        }

        // Локальные треки пересобираем из медиатеки, добавленные вручную — сохраняем.
        const manualTracks = downloadedPlaylist.tracks.filter(t => t.source !== 'local');
        const hiddenLocal = new Set(downloadedPlaylist.local_hidden || []);
        const localEntries = localTracks
            .filter(track => !hiddenLocal.has(track.file_path))
            .map(track => ({
            title: track.title,
            artist: track.album ? `${track.artist} — ${track.album}` : track.artist,
            album: track.album || '',
            stream_url: track.file_path,
            source: 'local',
            duration: track.duration || '0:00',
            cover_url: track.cover_url || ''
        }));

        downloadedPlaylist.tracks = manualTracks.concat(localEntries);

        renderPlaylists();
        savePlaylistsToDisk();
    };

    // ==========================================
    // 7. ПРОГРЕСС-БАР
    // ==========================================
    const progressBar = document.getElementById('progress-bar');
    const progressFill = document.getElementById('progress-fill');
    const currentTimeEl = document.getElementById('current-time');
    const totalTimeEl = document.getElementById('total-time');

    let positionInterval = null;
    let pendingSeek = null;

    if (progressBar) {
        progressBar.tabIndex = 0;
        progressBar.setAttribute('role', 'slider');
        progressBar.setAttribute('aria-label', 'Позиция трека');
        progressBar.setAttribute('aria-valuemin', '0');
        progressBar.addEventListener('keydown', async (event) => {
            if (!invoke || currentTrackDuration <= 0) return;
            if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
            event.preventDefault();
            const delta = event.key === 'ArrowRight' ? 5 : -5;
            const newPos = Math.max(0, Math.min(currentTrackDuration, currentPosition + delta));
            currentPosition = newPos;
            pendingSeek = { pos: newPos, until: Date.now() + 900 };
            progressFill.style.width = `${(newPos / currentTrackDuration) * 100}%`;
            currentTimeEl.innerText = formatTime(newPos);
            await invoke('seek_audio', { position: newPos });
            updateSmtc(isPlaying);
            updateDiscord(isPlaying);
        });
    }

    function startPositionTracking() {
        if (positionInterval) clearInterval(positionInterval);
        positionInterval = setInterval(async () => {
            if (!invoke) return;
            try {
                let pos = isLoading ? 0 : await invoke('get_current_position');

                if (pendingSeek) {
                    if (Date.now() < pendingSeek.until) {
                        pos = pendingSeek.pos;
                    } else {
                        pendingSeek = null;
                    }
                }

                currentPosition = pos;
                const total = currentTrackDuration;

                currentTimeEl.innerText = formatTime(pos);
                progressBar?.setAttribute('aria-valuenow', String(Math.round(pos)));
                progressBar?.setAttribute('aria-valuemax', String(Math.round(total)));

                if (total > 0) {
                    const percent = (pos / total) * 100;
                    progressFill.style.width = `${Math.min(percent, 100)}%`;
                } else {
                    progressFill.style.width = '0%';
                }

                updateSmtc(isPlaying);
            } catch (e) {}
        }, 1000);
    }

    if (progressBar) {
        progressBar.addEventListener('click', async (e) => {
            if (!invoke) return;
            const rect = progressBar.getBoundingClientRect();
            const x = e.clientX - rect.left;
            const percent = x / rect.width;
            const total = currentTrackDuration;
            if (!Number.isFinite(total) || total <= 0) return;
            const newPos = percent * total;
            currentPosition = newPos;
            pendingSeek = { pos: newPos, until: Date.now() + 900 };

            progressFill.classList.add('seeking');
            progressFill.style.width = `${Math.min(percent * 100, 100)}%`;
            progressBar.setAttribute('aria-valuenow', String(Math.round(newPos)));
            currentTimeEl.innerText = formatTime(newPos);
            setTimeout(() => progressFill.classList.remove('seeking'), 350);

            await invoke('seek_audio', { position: newPos });
            updateSmtc(isPlaying);
            updateDiscord(isPlaying);
        });
    }

    // ==========================================
    // 8. NEXT / PREV
    // ==========================================
    const prevBtn = document.getElementById('prev-btn');
    const nextBtn = document.getElementById('next-btn');

    function playPrev() {
        if (currentPlaylist.length === 0) return;
        let newIndex = currentTrackIndex - 1;
        if (newIndex < 0) {
            newIndex = isRepeat ? currentPlaylist.length - 1 : 0;
        }
        playTrackByIndex(newIndex, currentQueueIsPlaylist);
    }

    function playNext() {
        if (currentPlaylist.length === 0) return;
        let newIndex;
        if (isShuffle) {
            newIndex = Math.floor(Math.random() * currentPlaylist.length);
        } else {
            newIndex = currentTrackIndex + 1;
            if (newIndex >= currentPlaylist.length) {
                if (!isRepeat) {
                    stopAtQueueEnd();
                    return;
                }
                newIndex = 0;
            }
        }
        playTrackByIndex(newIndex, currentQueueIsPlaylist);
    }

    if (prevBtn) {
        prevBtn.addEventListener('click', playPrev);
    }

    if (nextBtn) {
        nextBtn.addEventListener('click', playNext);
    }

    document.getElementById('lyrics-btn')?.addEventListener('click', async () => {
        if (!invoke) return;
        if (!currentTrack) {
            await showAlert("Сначала включите трек.", "Текст песни");
            return;
        }

        const modal = document.getElementById('lyrics-modal');
        const text = document.getElementById('lyrics-text');
        if (!modal || !text) return;

        text.textContent = 'Загрузка...';
        modal.style.display = 'flex';
        focusFirst(modal);

        try {
            const lyrics = await invoke('get_lyrics', {
                trackId: currentTrack.stream_url,
                source: currentTrack.source || '',
                path: currentTrack.source === 'local' ? currentTrack.stream_url : null
            });
            const plain = String(lyrics || '').replace(/\[\d{1,2}:\d{2}(?:[.:]\d{1,3})?\]/g, '').trim();
            text.textContent = plain || 'Текст пуст.';
        } catch (e) {
            text.textContent = String(e);
        }
    });

    document.getElementById('close-lyrics-btn')?.addEventListener('click', () => {
        const modal = document.getElementById('lyrics-modal');
        if (modal) modal.style.display = 'none';
    });

    document.getElementById('lyrics-modal')?.addEventListener('click', (event) => {
        if (event.target.id === 'lyrics-modal') {
            event.target.style.display = 'none';
        }
    });

    let visualizerActive = false;
    let visualizerFetchTimer = null;
    let visualizerRaf = null;
    let visualizerLevels = [];
    let visualizerTargets = [];

    function scheduleVisualizerFetch() {
        if (!visualizerActive || !invoke) return;

        invoke('get_spectrum')
            .then(bands => {
                if (!visualizerActive) return;
                const values = Array.isArray(bands) ? bands : [];
                visualizerTargets = values.map(value => Math.max(0, Math.min(1, Number(value) || 0)));
                if (visualizerLevels.length !== visualizerTargets.length) {
                    visualizerLevels = new Array(visualizerTargets.length).fill(0);
                }
            })
            .catch(() => {});

        if (visualizerActive) {
            visualizerFetchTimer = setTimeout(scheduleVisualizerFetch, 33);
        }
    }
    function renderVisualizerFrame() {
        if (!visualizerActive) return;

        const canvas = document.getElementById('visualizer-canvas');
        if (!canvas) return;

        const rect = canvas.getBoundingClientRect();
        const dpr = window.devicePixelRatio || 1;
        const width = Math.max(1, Math.floor(rect.width));
        const height = Math.max(1, Math.floor(rect.height));

        if (canvas.width !== Math.floor(width * dpr) || canvas.height !== Math.floor(height * dpr)) {
            canvas.width = Math.floor(width * dpr);
            canvas.height = Math.floor(height * dpr);
        }

        const context = canvas.getContext('2d');
        if (context) {
            context.setTransform(dpr, 0, 0, dpr, 0, 0);
            context.clearRect(0, 0, width, height);

            const count = visualizerTargets.length || visualizerLevels.length || 32;
            if (visualizerLevels.length !== count) {
                visualizerLevels = new Array(count).fill(0);
            }

            const gap = 3;
            const barWidth = Math.max(2, (width - gap * (count - 1)) / Math.max(1, count));

            for (let index = 0; index < count; index++) {
                const target = visualizerTargets[index] || 0;
                const current = visualizerLevels[index] || 0;
                const next = current + (target - current) * (target > current ? 0.45 : 0.16);
                visualizerLevels[index] = next;

                const barHeight = Math.max(2, next * (height - 8));
                const x = index * (barWidth + gap);
                const gradient = context.createLinearGradient(0, height, 0, height - barHeight);
                gradient.addColorStop(0, 'rgba(43, 189, 150, 0.35)');
                gradient.addColorStop(1, 'rgba(61, 245, 192, 1)');
                context.fillStyle = gradient;
                context.fillRect(x, height - barHeight, barWidth, barHeight);
            }
        }

        visualizerRaf = requestAnimationFrame(renderVisualizerFrame);
    }

    document.getElementById('visualizer-btn')?.addEventListener('click', () => {
        const panel = document.getElementById('visualizer-panel');
        if (!panel) return;

        visualizerActive = !visualizerActive;
        panel.classList.toggle('open', visualizerActive);
        document.getElementById('visualizer-btn')?.classList.toggle('active', visualizerActive);

        if (visualizerActive) {
            visualizerLevels = [];
            visualizerTargets = [];
            document.querySelector('.main-content')?.classList.add('visualizer-open');
            scheduleVisualizerFetch();
            visualizerRaf = requestAnimationFrame(renderVisualizerFrame);
        } else {
            document.querySelector('.main-content')?.classList.remove('visualizer-open');
            if (visualizerFetchTimer) {
                clearTimeout(visualizerFetchTimer);
                visualizerFetchTimer = null;
            }
            if (visualizerRaf) {
                cancelAnimationFrame(visualizerRaf);
                visualizerRaf = null;
            }
            visualizerLevels = [];
            visualizerTargets = [];
        }
    });

    if (window.__TAURI__?.event) {
        window.__TAURI__.event.listen('track-ended', () => {
            if (isLoading) return;
            if (isRepeat) {
                playTrackByIndex(currentTrackIndex, currentQueueIsPlaylist);
                return;
            }
            playNext();
        });

        window.__TAURI__.event.listen('playback-error', (event) => {
            if (isLoading) return;
            playbackEnded = true;
            isPlaying = false;
            updatePlayButton();
            updateSmtc(false);
            updateDiscord(false);
            showAlert(String(event.payload || "Не удалось воспроизвести трек"), "Ошибка воспроизведения");
        });

        window.__TAURI__.event.listen('audio-init-error', (event) => {
            showAlert("Аудиоустройство недоступно: " + event.payload, "Нет звука");
        });

        window.__TAURI__.event.listen('seek-error', () => {
            showAlert("Не удалось перемотать этот трек.", "Перемотка");
        });

        window.__TAURI__.event.listen('media-key', (event) => {
            if (event.payload === 'play_pause') togglePlayback();
            if (event.payload === 'play' && !isPlaying) togglePlayback();
            if (event.payload === 'pause' && isPlaying) togglePlayback();
            if (event.payload === 'stop' && isPlaying) togglePlayback();
            if (event.payload === 'next') playNext();
            if (event.payload === 'prev') playPrev();
        });
    }

    async function playTrackByIndex(index, isPermanent = false) {
        if (index < 0 || index >= currentPlaylist.length) return;

        const track = currentPlaylist[index];
        currentTrack = track;
        currentTrackIndex = index;
        currentTrackSource = track.stream_url;
        setMediaActive(true);
        playbackEnded = false;

        playerTrackTitle.innerText = track.title;
        playerTrackArtist.innerText = track.artist;
        const cover = safeImageUrl(track.cover_url);
        playerCover.replaceChildren();
        if (cover) {
            const coverImg = document.createElement('img');
            coverImg.src = cover;
            coverImg.alt = 'Cover';
            playerCover.appendChild(coverImg);
        } else {
            playerCover.innerHTML = SVG_MUSIC;
        }

        const vinylHistory = document.getElementById('vinyl-history');
        if (vinylHistory) {
            vinylHistory.style.display = 'block';
            document.getElementById('vinyl-title').innerText = track.title;
            document.getElementById('vinyl-artist').innerText = track.artist;
            
            const vinylCover = document.getElementById('vinyl-cover');
            vinylCover.replaceChildren();
            if (cover) {
                const coverImg = document.createElement('img');
                coverImg.src = cover;
                coverImg.alt = 'Cover';
                coverImg.style.cssText = 'width:100%; height:100%; object-fit:cover;';
                vinylCover.appendChild(coverImg);
            } else {
                vinylCover.innerHTML = SVG_MUSIC;
            }
        }

        if (typeof track.duration === 'string' && track.duration.includes(':')) {
            const parts = track.duration.split(':').map(Number);
            currentTrackDuration = parts.length === 3
                ? parts[0] * 3600 + parts[1] * 60 + parts[2]
                : parts[0] * 60 + parts[1];
            if (!Number.isFinite(currentTrackDuration)) currentTrackDuration = 0;
        } else {
            currentTrackDuration = 0;
        }
        totalTimeEl.innerText = currentTrackDuration > 0 ? formatTime(currentTrackDuration) : '—:—';
        currentTimeEl.innerText = '0:00';
        progressFill.style.width = '0%';

        const queueRoot = currentQueueIsPlaylist
            ? document.getElementById('playlist-detail-tracks')
            : document.querySelector('#search-tab .track-list');

        if (queueRoot) {
            queueRoot.querySelectorAll('.track-item').forEach(el => el.classList.remove('active'));
            queueRoot.querySelectorAll('.playing-indicator').forEach(ind => ind.classList.remove('active', 'paused'));

            const activeEl = [...queueRoot.querySelectorAll('.track-item')].find(el =>
                el.dataset.id === track.stream_url &&
                (el.dataset.source || '') === (track.source || '')
            );
            if (activeEl) {
                activeEl.classList.add('active');
                activeEl.querySelector('.playing-indicator')?.classList.add('active');
            }
        }

        isPlaying = true;
        updatePlayButton();
        renderQueue();
        currentPosition = 0;
        pendingSeek = null;
        updateSmtc(true);
        updateDiscord(true);

        const vinyl = document.querySelector('.vinyl-record');
        if (vinyl) {
            vinyl.classList.remove('paused');
        }

        if (invoke) {
            const source = track.source;
            const trackId = track.stream_url;
            const title = track.title;
            const requestId = ++playRequestId;
            isLoading = true;
            pauseAfterLoad = false;

            const fail = (err) => {
                if (requestId !== playRequestId) return;
                isLoading = false;
                stopAtQueueEnd();
                showAlert(err, "Ошибка");
            };

            if (source === 'yandex') {
                invoke('play_yandex_track', { trackId, title, isPermanent, requestId })
                    .then(() => finishPlayLoad(requestId))
                    .catch(fail);
            } else if (source === 'audius') {
                invoke('play_audius_track', { trackId, title, isPermanent, requestId })
                    .then(() => finishPlayLoad(requestId))
                    .catch(fail);
            } else if (source === 'soundcloud') {
                invoke('play_soundcloud_track', { trackId, title, isPermanent, requestId })
                    .then(() => finishPlayLoad(requestId))
                    .catch(fail);
            } else if (source === 'local') {
                invoke('play_local_file', { path: trackId, requestId }).then(async () => {
                    finishPlayLoad(requestId);
                    if (requestId !== playRequestId) return;
                    try {
                        const duration = await invoke('get_local_duration', { path: trackId });
                        if (requestId !== playRequestId) return;
                        if (duration > 0) {
                            currentTrackDuration = duration;
                            totalTimeEl.innerText = formatTime(duration);
                        }
                    } catch (e) {
                        console.warn("Не удалось определить длительность:", e);
                    }
                }).catch(fail);
            } else if (source === 'youtube') {
                invoke('play_youtube_track', { trackId, title, isPermanent, requestId })
                    .then(() => finishPlayLoad(requestId))
                    .catch(fail);
            } else {
                isLoading = false;
                fail("Неизвестный источник трека");
            }
        }
    }

    // ==========================================
    // 9. ОЧЕРЕДЬ
    // ==========================================
    const queuePanel = document.getElementById('queue-panel');
    const queueList = document.getElementById('queue-list');
    const queueBtn = document.getElementById('queue-btn');
    const queueCloseBtn = document.getElementById('queue-close-btn');
    if (queueCloseBtn) queueCloseBtn.innerHTML = SVG_CLOSE;
    const queueClearBtn = document.getElementById('queue-clear-btn');
    if (queuePanel) {
        queuePanel.inert = true;
        queuePanel.setAttribute('aria-hidden', 'true');
    }
    let queuePointer = null;
    let playlistPointer = null;
    let playlistDragMoved = false;

    function toggleQueuePanel(force) {
        if (!queuePanel) return;
        const open = typeof force === 'boolean'
            ? force
            : !queuePanel.classList.contains('open');
        queuePanel.classList.toggle('open', open);
        queuePanel.inert = !open;
        queuePanel.setAttribute('aria-hidden', String(!open));
        queueBtn?.classList.toggle('active', open);
    }

    function renderQueue() {
        if (!queueList) return;
        const scrollTop = queueList.scrollTop;
        queueList.innerHTML = '';

        if (currentPlaylist.length === 0) {
            const empty = document.createElement('p');
            empty.className = 'queue-empty';
            empty.textContent = 'Очередь пуста';
            queueList.appendChild(empty);
            return;
        }

        currentPlaylist.forEach((track, index) => {
            const row = document.createElement('div');
            row.className = 'queue-item' + (index === currentTrackIndex ? ' active' : '');

            const cover = safeImageUrl(track.cover_url);
            const coverEl = document.createElement('div');
            coverEl.className = 'queue-item-cover';
            if (cover) {
                const img = document.createElement('img');
                img.src = cover;
                img.alt = '';
                coverEl.appendChild(img);
            } else {
                coverEl.innerHTML = SVG_MUSIC;
            }

            const info = document.createElement('div');
            info.className = 'queue-item-info';
            const title = document.createElement('div');
            title.className = 'queue-item-title';
            title.textContent = track.title || 'Без названия';
            const artist = document.createElement('div');
            artist.className = 'queue-item-artist';
            artist.textContent = track.artist || '';
            info.append(title, artist);

            const remove = document.createElement('button');
            remove.className = 'queue-remove';
            remove.innerHTML = SVG_CLOSE;
            remove.title = 'Убрать из очереди';
            remove.addEventListener('click', (event) => {
                event.stopPropagation();
                removeQueueItem(index);
            });

            row.append(coverEl, info, remove);
            makeButtonAccessible(row, `Воспроизвести ${track.title || 'трек'}`, () => playTrackByIndex(index, true));

            row.addEventListener('pointerdown', (event) => {
                if (event.button !== 0 || event.target.closest('button')) return;
                queuePointer = {
                    index,
                    startY: event.clientY,
                    moved: false,
                    pointerId: event.pointerId
                };
                row.setPointerCapture(event.pointerId);
            });

            row.addEventListener('pointermove', (event) => {
                if (!queuePointer || queuePointer.index !== index) return;
                if (Math.abs(event.clientY - queuePointer.startY) <= 6) return;

                queuePointer.moved = true;
                row.classList.add('dragging');

                const target = document.elementFromPoint(event.clientX, event.clientY);
                const targetRow = target?.closest?.('.queue-item') || null;
                queueList.querySelectorAll('.queue-item').forEach(item => {
                    item.classList.toggle('drag-over', item === targetRow && item !== row);
                });
            });

            row.addEventListener('pointerup', (event) => {
                if (!queuePointer || queuePointer.index !== index) return;

                const state = queuePointer;
                queuePointer = null;
                row.classList.remove('dragging');
                queueList.querySelectorAll('.queue-item').forEach(item => {
                    item.classList.remove('drag-over');
                });

                if (!state.moved) {
                    playTrackByIndex(index, true);
                    return;
                }

                const target = document.elementFromPoint(event.clientX, event.clientY);
                const targetRow = target?.closest?.('.queue-item') || null;
                if (!targetRow) return;

                const targetIndex = [...queueList.children].indexOf(targetRow);
                if (targetIndex >= 0 && targetIndex !== state.index) {
                    moveQueueItem(state.index, targetIndex);
                }
            });

            row.addEventListener('pointercancel', () => {
                queuePointer = null;
                row.classList.remove('dragging');
                queueList.querySelectorAll('.queue-item').forEach(item => {
                    item.classList.remove('drag-over');
                });
            });

            queueList.appendChild(row);
        });

        queueList.scrollTop = scrollTop;
    }

    function moveQueueItem(from, to) {
        if (from === to || from < 0 || to < 0) return;

        const [moved] = currentPlaylist.splice(from, 1);
        currentPlaylist.splice(to, 0, moved);

        if (currentTrackIndex === from) {
            currentTrackIndex = to;
        } else if (from < currentTrackIndex && to >= currentTrackIndex) {
            currentTrackIndex--;
        } else if (from > currentTrackIndex && to <= currentTrackIndex) {
            currentTrackIndex++;
        }

        renderQueue();
    }

    function queueTrackNext(track) {
        const copy = { ...track };
        if (currentPlaylist.length === 0 || currentTrackIndex < 0) {
            currentPlaylist.push(copy);
        } else {
            currentPlaylist.splice(currentTrackIndex + 1, 0, copy);
        }
        renderQueue();
        toggleQueuePanel(true);
    }

    function removeQueueItem(index) {
        if (index === currentTrackIndex) {
            showAlert("Сейчас играет этот трек. Сначала переключите его.", "Очередь");
            return;
        }
        currentPlaylist.splice(index, 1);
        if (index < currentTrackIndex) currentTrackIndex--;
        renderQueue();
    }

    async function clearQueue() {
        if (currentPlaylist.length === 0) return;

        const confirm = await showPrompt(
            'Очистить очередь? Напишите "ДА" для подтверждения:',
            "",
            "Очередь"
        );
        if (!confirm || confirm.toUpperCase() !== "ДА") return;

        if (invoke) {
            invoke('pause_audio').catch(() => {});
            invoke('update_smtc', {
                title: '',
                artist: '',
                playing: false,
                position: 0,
                duration: 0
            }).catch(() => {});
            invoke('update_discord', {
                title: '',
                artist: '',
                playing: false,
                position: 0,
                duration: 0
            }).catch(() => {});
        }
        currentPlaylist = [];
        currentTrackIndex = -1;
        currentTrack = null;
        currentTrackSource = '';
        setMediaActive(false);
        currentTrackDuration = 0;
        currentPosition = 0;
        pendingSeek = null;
        isPlaying = false;
        isLoading = false;
        playbackEnded = true;
        updatePlayButton();
        playerTrackTitle.innerText = 'Название трека';
        playerTrackArtist.innerText = 'Исполнитель';
        playerCover.replaceChildren();
        playerCover.innerHTML = SVG_MUSIC;
        currentTimeEl.innerText = '0:00';
        totalTimeEl.innerText = '0:00';
        progressFill.style.width = '0%';
        const vinylHistory = document.getElementById('vinyl-history');
        if (vinylHistory) vinylHistory.style.display = 'none';
        renderQueue();
        updateSmtc(false);
        updateDiscord(false);
    }

    queueBtn?.addEventListener('click', () => toggleQueuePanel());
    queueCloseBtn?.addEventListener('click', () => toggleQueuePanel(false));
    queueClearBtn?.addEventListener('click', clearQueue);

    // ==========================================
    // 10. SHUFFLE / REPEAT
    // ==========================================
    const shuffleBtn = document.getElementById('shuffle-btn');
    const repeatBtn = document.getElementById('repeat-btn');
    shuffleBtn?.setAttribute('aria-pressed', String(isShuffle));
    repeatBtn?.setAttribute('aria-pressed', String(isRepeat));

    if (shuffleBtn) {
        shuffleBtn.addEventListener('click', () => {
            isShuffle = !isShuffle;
            shuffleBtn.classList.toggle('active', isShuffle);
            shuffleBtn.setAttribute('aria-pressed', String(isShuffle));
        });
    }

    if (repeatBtn) {
        repeatBtn.addEventListener('click', () => {
            isRepeat = !isRepeat;
            repeatBtn.classList.toggle('active', isRepeat);
            repeatBtn.setAttribute('aria-pressed', String(isRepeat));
        });
    }

    // ==========================================
    // 10. ГРОМКОСТЬ
    // ==========================================
    const volumeBar = document.getElementById('volume-bar');
    const volumeFill = document.getElementById('volume-fill');
    const muteBtn = document.getElementById('mute-btn');
    let currentVolume = 0.7;
    let lastVolume = 0.7;

    function applyVolume() {
        if (volumeFill) volumeFill.style.width = `${currentVolume * 100}%`;
        volumeBar?.setAttribute('aria-valuenow', String(Math.round(currentVolume * 100)));
        if (muteBtn) muteBtn.classList.toggle('active', currentVolume === 0);
        if (invoke) {
            invoke('set_volume', { volume: currentVolume })
                .catch(err => console.warn("Не удалось установить громкость:", err));
        }
    }

    applyVolume();

    if (volumeBar) {
        volumeBar.tabIndex = 0;
        volumeBar.setAttribute('role', 'slider');
        volumeBar.setAttribute('aria-label', 'Громкость');
        volumeBar.setAttribute('aria-valuemin', '0');
        volumeBar.setAttribute('aria-valuemax', '100');
        volumeBar.setAttribute('aria-valuenow', String(Math.round(currentVolume * 100)));
        volumeBar.addEventListener('keydown', (event) => {
            if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
            event.preventDefault();
            currentVolume = Math.max(0, Math.min(1, currentVolume + (event.key === 'ArrowRight' ? 0.05 : -0.05)));
            if (currentVolume > 0) lastVolume = currentVolume;
            applyVolume();
        });
        volumeBar.addEventListener('click', (e) => {
            const rect = volumeBar.getBoundingClientRect();
            const x = e.clientX - rect.left;
            currentVolume = Math.max(0, Math.min(1, x / rect.width));
            if (currentVolume > 0) lastVolume = currentVolume;
            applyVolume();
        });
    }

    if (muteBtn) {
        muteBtn.addEventListener('click', () => {
            if (currentVolume > 0) {
                lastVolume = currentVolume;
                currentVolume = 0;
            } else {
                currentVolume = lastVolume || 0.7;
            }
            applyVolume();
        });
    }

    // ==========================================
    // 11. ПЛЕЙЛИСТЫ
    // ==========================================
    let playlists = [];
    let libraryQuery = '';
    let librarySort = 'default';

    async function savePlaylistsToDisk() {
        if (!invoke) return;
        try {
            await invoke('save_playlists', { playlists: playlists });
        } catch (e) {
            console.error("Ошибка сохранения плейлистов:", e);
        }
    }

    function getTrackCountText(count) {
        const n = Math.abs(Number(count) || 0);
        const mod10 = n % 10;
        const mod100 = n % 100;
        if (mod10 === 1 && mod100 !== 11) return `${n} трек`;
        if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) return `${n} трека`;
        return `${n} треков`;
    }

    function renderPlaylists() {
        const grid = document.getElementById('playlists-grid');
        if (!grid) return;
        
        grid.innerHTML = '';
        
        const entries = playlists.map((playlist, index) => ({ playlist, index }));
        const query = libraryQuery.trim().toLowerCase();

        let filtered = query
            ? entries.filter(({ playlist }) =>
                playlist.name.toLowerCase().includes(query) ||
                (playlist.tracks || []).some(track =>
                    `${track.title || ''} ${track.artist || ''}`.toLowerCase().includes(query)
                )
            )
            : entries;

        if (librarySort === 'name') {
            filtered = [...filtered].sort((a, b) =>
                a.playlist.name.localeCompare(b.playlist.name, 'ru')
            );
        } else if (librarySort === 'tracks') {
            filtered = [...filtered].sort((a, b) =>
                b.playlist.tracks.length - a.playlist.tracks.length
            );
        }

        filtered.forEach(({ playlist, index }) => {
            const card = document.createElement('div');
            card.className = 'playlist-card';
            card.style.position = 'relative';
            const cover = safeImageUrl(playlist.cover);
            const mosaicCovers = (playlist.tracks || [])
                .slice(0, 4)
                .map(track => safeImageUrl(track.cover_url))
                .filter(Boolean)
                .slice(0, 4);

            let coverHtml = SVG_MUSIC;
            if (cover) {
                coverHtml = `<img src="${escapeHtml(cover)}" alt="Cover">`;
            } else if (mosaicCovers.length >= 2) {
                const cells = mosaicCovers.map(src => `<img src="${escapeHtml(src)}" alt="">`);
                while (cells.length < 4) cells.push('<span class="empty"></span>');
                coverHtml = `<div class="playlist-mosaic">${cells.join('')}</div>`;
            } else if (mosaicCovers.length === 1) {
                coverHtml = `<img src="${escapeHtml(mosaicCovers[0])}" alt="Cover">`;
            }

            const syncButtonHtml = playlist.source_url
                ? `<button class="sync-playlist-btn" data-index="${index}" title="Синхронизировать" style="background: rgba(0,0,0,0.6); border: none; border-radius: 6px; color: var(--mint-bright); cursor: pointer; padding: 6px; display: flex; align-items: center; justify-content: center;">${SVG_SYNC}</button>`
                : '';

            card.innerHTML = `
                <div class="playlist-cover">
                    ${coverHtml}
                </div>
                <div class="playlist-name">${escapeHtml(playlist.name)}</div>
                <div class="playlist-count">${getTrackCountText(playlist.tracks.length)}</div>
                
                <div style="position: absolute; top: 10px; right: 10px; display: flex; gap: 5px;">
                    ${syncButtonHtml}
                    <button class="cover-playlist-btn" data-index="${index}" title="Своя обложка" style="background: rgba(0,0,0,0.6); border: none; border-radius: 6px; color: #fff; cursor: pointer; padding: 6px; display: flex; align-items: center; justify-content: center;">${SVG_IMAGE}</button>
                    <button class="edit-playlist-btn" data-index="${index}" style="background: rgba(0,0,0,0.6); border: none; border-radius: 6px; color: #fff; cursor: pointer; padding: 6px; display: flex; align-items: center; justify-content: center; transition: background 0.2s;">
                        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round">
                            <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"></path>
                            <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"></path>
                        </svg>
                    </button>
                    <button class="delete-playlist-btn" data-index="${index}" style="background: rgba(0,0,0,0.6); border: none; border-radius: 6px; color: #ff4d4d; cursor: pointer; padding: 6px; display: flex; align-items: center; justify-content: center; transition: background 0.2s;">
                        <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round">
                            <polyline points="3 6 5 6 21 6"></polyline>
                            <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"></path>
                            <line x1="10" y1="11" x2="10" y2="17"></line>
                            <line x1="14" y1="11" x2="14" y2="17"></line>
                        </svg>
                    </button>
                </div>
            `;
            
            card.addEventListener('click', (e) => {
                if (!e.target.closest('button')) {
                    openPlaylistView(playlist);
                }
            });
            makeButtonAccessible(card, `Открыть плейлист ${playlist.name}`, () => openPlaylistView(playlist));

            card.addEventListener('dragover', (event) => {
                if (event.dataTransfer?.types.includes('application/json')) {
                    event.preventDefault();
                    card.classList.add('drag-over');
                }
            });
            card.addEventListener('dragleave', () => card.classList.remove('drag-over'));
            card.addEventListener('drop', async (event) => {
                event.preventDefault();
                card.classList.remove('drag-over');

                const raw = event.dataTransfer?.getData('application/json');
                if (!raw) return;

                let track;
                try {
                    track = JSON.parse(raw);
                } catch {
                    return;
                }
                if (!track || !track.stream_url) return;

                const duplicate = playlist.tracks.some(item =>
                    (item.source || '') === (track.source || '') &&
                    item.stream_url === track.stream_url
                );
                if (duplicate) return;

                playlist.tracks.push(track);
                await savePlaylistsToDisk();
                renderPlaylists();
            });

            const editBtn = card.querySelector('.edit-playlist-btn');
            editBtn.addEventListener('click', async (e) => {
                e.stopPropagation();
                if (playlist.name === 'Скачанное') {
                    await showAlert("Плейлист «Скачанное» создаётся автоматически и не переименовывается.", "Плейлист");
                    return;
                }
                const newName = await showPrompt("Новое название плейлиста:", playlist.name, "Переименовать");
                if (newName && newName.trim()) {
                    playlist.name = newName.trim();
                    renderPlaylists();
                    await savePlaylistsToDisk();
                }
            });

            const syncBtn = card.querySelector('.sync-playlist-btn');
            if (syncBtn) {
                syncBtn.addEventListener('click', async (e) => {
                    e.stopPropagation();
                    await syncPlaylist(playlist);
                });
            }

            const coverBtn = card.querySelector('.cover-playlist-btn');
            if (coverBtn) {
                coverBtn.addEventListener('click', (e) => {
                    e.stopPropagation();
                    pickPlaylistCover(playlist);
                });
            }

            const deleteBtn = card.querySelector('.delete-playlist-btn');
            deleteBtn.addEventListener('click', async (e) => {
                e.stopPropagation();
                if (playlist.name === 'Скачанное') {
                    await showAlert("Плейлист «Скачанное» удалить нельзя.", "Плейлист");
                    return;
                }
                const confirm = await showPrompt(`Вы уверены, что хотите удалить плейлист "${playlist.name}"? Напишите "ДА" для подтверждения:`, "", "Удаление");
                if (confirm && confirm.toUpperCase() === "ДА") {
                    const otherTracks = new Set();
                    playlists.forEach((pl, idx) => {
                        if (idx !== index) {
                            pl.tracks.forEach(t => {
                                if (t.stream_url) otherTracks.add(t.stream_url);
                            });
                        }
                    });

                    for (const track of playlist.tracks) {
                        if (track.source && track.source !== 'local' && track.stream_url && !otherTracks.has(track.stream_url)) {
                            try {
                                await invoke('revert_cache_to_temp', { trackId: track.stream_url, source: track.source });
                            } catch (e) {
                                console.warn("Не удалось вернуть кэш в temp:", e);
                            }
                        }
                    }

                    playlists.splice(index, 1);
                    renderPlaylists();
                    await savePlaylistsToDisk();
                }
            });

            grid.appendChild(card);
        });
    }

    function pickPlaylistCover(playlist) {
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = 'image/*';

        input.addEventListener('change', () => {
            const file = input.files?.[0];
            if (!file) return;

            if (file.size > 1.5 * 1024 * 1024) {
                showAlert("Обложка слишком большая (максимум 1.5 МБ).", "Обложка");
                return;
            }

            const reader = new FileReader();
            reader.onload = async () => {
                playlist.cover = String(reader.result || '');
                await savePlaylistsToDisk();
                renderPlaylists();
            };
            reader.readAsDataURL(file);
        });

        input.click();
    }

    async function syncPlaylist(playlist) {
        if (!playlist.source_url || !playlist.source) return;

        const command = playlist.source === 'yandex'
            ? 'import_yandex_playlist'
            : 'import_soundcloud_playlist';

        const progress = document.getElementById('sync-progress');
        const progressText = document.getElementById('sync-progress-text');
        if (progress) progress.style.display = 'flex';
        if (progressText) progressText.textContent = `Синхронизация: ${playlist.name}...`;

        let unlisten = null;
        if (playlist.source === 'soundcloud' && window.__TAURI__?.event) {
            unlisten = await window.__TAURI__.event.listen('sc-import-progress', (event) => {
                const count = event.payload?.count || 0;
                if (progressText) progressText.textContent = `SoundCloud: обработано ${count}...`;
            });
        }

        try {
            const tracks = await invoke(command, { url: playlist.source_url });

            const key = track => `${track.source || ''}|${track.stream_url || track.file_path || ''}|${track.title || ''}`;
            const oldByKey = new Map(playlist.tracks.map(track => [key(track), track]));
            const newKeys = new Set(tracks.map(key));

            const added = tracks.filter(track => !oldByKey.has(key(track))).length;
            const removedTracks = playlist.tracks.filter(track => !newKeys.has(key(track)) && track.source === playlist.source);
            const removed = removedTracks.length;

            // Ручные треки других источников (локальные и т.п.) сохраняем.
            const manual = playlist.tracks.filter(track => track.source !== playlist.source && !newKeys.has(key(track)));

            const merged = [];
            const seen = new Set();
            for (const track of [...manual, ...tracks]) {
                const trackKey = key(track);
                if (seen.has(trackKey)) continue;
                seen.add(trackKey);
                merged.push(track);
            }

            playlist.tracks = merged;
            await savePlaylistsToDisk();

            if (currentPlaylistRef === playlist) {
                currentPlaylist = [...playlist.tracks];
                currentTrackIndex = currentTrack
                    ? currentPlaylist.findIndex(item => item.stream_url === currentTrack.stream_url && item.source === currentTrack.source)
                    : -1;
                renderQueue();
            }

            const otherTracks = new Set();
            playlists.forEach(pl => {
                if (pl !== playlist) {
                    pl.tracks.forEach(t => {
                        if (t.stream_url) otherTracks.add(t.stream_url);
                    });
                }
            });
            for (const track of removedTracks) {
                if (track.source && track.source !== 'local' && track.stream_url && !otherTracks.has(track.stream_url)) {
                    invoke('revert_cache_to_temp', { trackId: track.stream_url, source: track.source })
                        .catch(() => {});
                }
            }

            renderPlaylists();
            await showAlert(
                `Синхронизировано: +${added}, −${removed}, всего ${merged.length}.`,
                "Готово"
            );
        } catch (e) {
            await showAlert("Ошибка синхронизации: " + e, "Ошибка");
        } finally {
            if (unlisten) unlisten();
            if (progress) progress.style.display = 'none';
        }
    }

    document.getElementById('library-search')?.addEventListener('input', (event) => {
        libraryQuery = event.target.value || '';
        renderPlaylists();
    });

    document.getElementById('library-sort')?.addEventListener('change', (event) => {
        librarySort = event.target.value || 'default';
        renderPlaylists();
    });

    document.getElementById('playlist-track-search')?.addEventListener('input', filterPlaylistTracks);

    function filterPlaylistTracks() {
        const input = document.getElementById('playlist-track-search');
        const root = document.getElementById('playlist-detail-tracks');
        if (!root) return;

        const query = (input?.value || '').trim().toLowerCase();
        root.querySelectorAll('.track-item').forEach(item => {
            const text = (item.querySelector('.track-item-info')?.innerText || '').toLowerCase();
            item.style.display = !query || text.includes(query) ? '' : 'none';
        });
    }

    document.getElementById('create-playlist-btn')?.addEventListener('click', async () => {
        const name = await showPrompt("Введите название плейлиста:", "", "Новый плейлист");
        if (name && name.trim()) {
            playlists.push({ name: name.trim(), tracks: [], cover: null });
            renderPlaylists();
            await savePlaylistsToDisk();
        }
    });

    async function initPlaylists() {
        if (!invoke) return;
        try {
            const loaded = await invoke('load_playlists');
            if (loaded && loaded.length > 0) {
                playlists = loaded;
            } else {
                playlists = [{ name: "Скачанное", tracks: [], cover: null }];
                await savePlaylistsToDisk();
            }
        } catch (e) {
            console.error("Ошибка загрузки плейлистов:", e);
            playlists = [{ name: "Скачанное", tracks: [], cover: null, local_hidden: [] }];
            await savePlaylistsToDisk();
            await showAlert(
                "Не удалось прочитать плейлисты. Создан пустой список; повреждённый файл сохранён рядом как playlists.corrupt-*.json.",
                "Плейлисты"
            );
        }
        renderPlaylists();
    }

    function openPlaylistView(playlist) {
        const playlistsView = document.getElementById('playlists-view');
        const detailView = document.getElementById('playlist-detail-view');
        const detailTitle = document.getElementById('playlist-detail-title');
        const detailTracks = document.getElementById('playlist-detail-tracks');
        const toggleBtn = document.getElementById('view-toggle-btn');
        const iconList = document.getElementById('view-icon-list');
        const iconGrid = document.getElementById('view-icon-grid');

        if (!playlistsView || !detailView || !detailTitle || !detailTracks) return;

        if (toggleBtn) {
            if (isPlaylistGridView) {
                iconList.style.display = 'none';
                iconGrid.style.display = 'block';
                detailTracks.classList.add('grid-view');
            } else {
                iconList.style.display = 'block';
                iconGrid.style.display = 'none';
                detailTracks.classList.remove('grid-view');
            }

            toggleBtn.onclick = () => {
                isPlaylistGridView = !isPlaylistGridView;
                openPlaylistView(playlist); 
            };
        }

        playlistsView.style.display = 'none';
        detailView.style.display = 'block';

        detailTitle.innerText = playlist.name;
        detailTracks.innerHTML = '';

        const trackSearch = document.getElementById('playlist-track-search');
        if (trackSearch) trackSearch.value = '';

        if (playlist.tracks.length === 0) {
            detailTracks.innerHTML = '<p style="color: var(--text-muted); text-align: center; margin-top: 2rem;">Плейлист пуст. Добавьте треки из поиска.</p>';
            return;
        }

        playlist.tracks.forEach((track, index) => {
            const cover = safeImageUrl(track.cover_url);
            const trackHTML = `
                <div class="track-item" data-id="${escapeHtml(track.stream_url)}" data-source="${escapeHtml(track.source || '')}" data-duration="${escapeHtml(track.duration || '0')}" data-index="${index}">
                    <div class="playing-indicator"><span></span><span></span><span></span></div>
                    <div class="track-item-cover">
                        ${cover ? `<img src="${escapeHtml(cover)}" alt="Cover">` : SVG_MUSIC}
                    </div>
                    <div class="track-item-info">
                        <h4>${escapeHtml(track.title)} <span class="track-source">${escapeHtml(track.source || '')}</span></h4>
                        <p>${escapeHtml(track.artist)}</p>
                    </div>
                    <div class="track-item-duration">${escapeHtml(track.duration || '')}</div>
                    <button class="queue-next-btn" data-index="${index}" title="Играть следующим">${SVG_NEXT}</button>
                    <button class="delete-track-btn" data-index="${index}" style="background: transparent; border: none; color: #ff4d4d; font-size: 1rem; cursor: pointer; margin-left: auto; padding: 10px;">${SVG_CLOSE}</button>
                </div>
            `;
            detailTracks.insertAdjacentHTML('beforeend', trackHTML);
        });

        detailTracks.querySelectorAll('.track-item').forEach((item, index) => {
            const action = () => {
                if (playlistDragMoved) return;
                currentPlaylist = [...playlist.tracks];
                currentQueueIsPlaylist = true;
                currentPlaylistRef = playlist;
                playTrackByIndex(index, true);
            };
            item.addEventListener('click', async (e) => {
                if (e.target.classList.contains('delete-track-btn')) return;
                action();
            });
            makeButtonAccessible(item, `Воспроизвести ${playlist.tracks[index]?.title || 'трек'}`, action);

            item.addEventListener('pointerdown', (event) => {
                if (event.button !== 0 || event.target.closest('button')) return;
                playlistPointer = {
                    index,
                    startY: event.clientY,
                    moved: false,
                    pointerId: event.pointerId
                };
                item.setPointerCapture(event.pointerId);
            });

            item.addEventListener('pointermove', (event) => {
                if (!playlistPointer || playlistPointer.index !== index) return;
                if (Math.abs(event.clientY - playlistPointer.startY) <= 6) return;

                playlistPointer.moved = true;
                playlistDragMoved = true;
                item.classList.add('dragging');

                const target = document.elementFromPoint(event.clientX, event.clientY);
                const targetRow = target?.closest?.('.track-item') || null;
                detailTracks.querySelectorAll('.track-item').forEach(row => {
                    row.classList.toggle('drag-over', row === targetRow && row !== item);
                });
            });

            item.addEventListener('pointerup', (event) => {
                if (!playlistPointer || playlistPointer.index !== index) return;

                const state = playlistPointer;
                playlistPointer = null;
                item.classList.remove('dragging');
                detailTracks.querySelectorAll('.track-item').forEach(row => {
                    row.classList.remove('drag-over');
                });

                if (!state.moved) return;

                const target = document.elementFromPoint(event.clientX, event.clientY);
                const targetRow = target?.closest?.('.track-item') || null;
                if (!targetRow) {
                    setTimeout(() => {
                        playlistDragMoved = false;
                    }, 100);
                    return;
                }

                const targetIndex = [...detailTracks.children].indexOf(targetRow);
                if (targetIndex >= 0 && targetIndex !== state.index) {
                    const [moved] = playlist.tracks.splice(state.index, 1);
                    playlist.tracks.splice(targetIndex, 0, moved);
                    savePlaylistsToDisk().then(() => openPlaylistView(playlist));
                    if (currentPlaylistRef === playlist) {
                        currentPlaylist = [...playlist.tracks];
                        currentTrackIndex = currentTrack
                            ? currentPlaylist.findIndex(item => item.stream_url === currentTrack.stream_url && item.source === currentTrack.source)
                            : -1;
                        renderQueue();
                    }
                }

                setTimeout(() => {
                    playlistDragMoved = false;
                }, 100);
            });

            item.addEventListener('pointercancel', () => {
                playlistPointer = null;
                playlistDragMoved = false;
                item.classList.remove('dragging');
                detailTracks.querySelectorAll('.track-item').forEach(row => {
                    row.classList.remove('drag-over');
                });
            });
        });

        detailTracks.querySelectorAll('.queue-next-btn').forEach(btn => {
            btn.addEventListener('click', (e) => {
                e.stopPropagation();
                const index = parseInt(btn.getAttribute('data-index'));
                const track = playlist.tracks[index];
                if (track) queueTrackNext(track);
            });
        });

        detailTracks.querySelectorAll('.delete-track-btn').forEach(btn => {
            btn.addEventListener('click', async (e) => {
                e.stopPropagation();
                const index = parseInt(btn.getAttribute('data-index'));
                if (index >= 0) {
                    const track = playlist.tracks[index];
                    if (!track) return;

                    const otherTracks = new Set();
                    playlists.forEach(pl => {
                        if (pl !== playlist) {
                            pl.tracks.forEach(t => {
                                if (t.stream_url) otherTracks.add(t.stream_url);
                            });
                        }
                    });

                    playlist.tracks.splice(index, 1);
                    if (track.source === 'local') {
                        playlist.local_hidden = Array.isArray(playlist.local_hidden)
                            ? playlist.local_hidden
                            : [];
                        if (!playlist.local_hidden.includes(track.stream_url)) {
                            playlist.local_hidden.push(track.stream_url);
                        }
                    }
                    await savePlaylistsToDisk();

                    if (track.source && track.source !== 'local' && track.stream_url && !otherTracks.has(track.stream_url)) {
                        try {
                            await invoke('revert_cache_to_temp', { trackId: track.stream_url, source: track.source });
                        } catch (e) {
                            console.warn("Не удалось вернуть кэш в temp:", e);
                        }
                    }

                    openPlaylistView(playlist); 
                    if (currentPlaylistRef === playlist) {
                        currentPlaylist = [...playlist.tracks];
                        currentTrackIndex = currentTrack
                            ? currentPlaylist.findIndex(item => item.stream_url === currentTrack.stream_url && item.source === currentTrack.source)
                            : -1;
                        renderQueue();
                    }
                }
            });
        });
    }

    document.getElementById('back-to-playlists-btn')?.addEventListener('click', () => {
        const playlistsView = document.getElementById('playlists-view');
        const detailView = document.getElementById('playlist-detail-view');
        if (playlistsView && detailView) {
            playlistsView.style.display = 'block';
            detailView.style.display = 'none';
        }
    });

    // ==========================================
    // 12. МОДАЛЬНОЕ ОКНО ВЫБОРА ПЛЕЙЛИСТА
    // ==========================================
    const playlistModal = document.getElementById('playlist-modal');
    const modalPlaylistList = document.getElementById('modal-playlist-list');
    const closeModalBtn = document.getElementById('close-modal-btn');

    function openPlaylistModal(model) {
        if (!playlistModal || !modalPlaylistList) return;
        
        modalPlaylistList.innerHTML = '';
        
        playlists.forEach((pl, index) => {
            const btn = document.createElement('button');
            btn.className = 'modal-playlist-item';
            btn.innerText = `${pl.name} (${getTrackCountText(pl.tracks.length)})`;
            
            btn.addEventListener('click', async () => {
                const duplicate = pl.tracks.some(track =>
                    (track.source || '') === (model.source || '') &&
                    track.stream_url === model.stream_url
                );
                if (duplicate) {
                    await showAlert("Этот трек уже есть в плейлисте.", "Плейлист");
                    return;
                }

                pl.tracks.push(model);
                if (model.source && model.source !== 'local' && model.stream_url) {
                    invoke('make_cache_permanent', { trackId: model.stream_url, source: model.source })
                        .catch(err => console.warn("Не удалось сделать кэш постоянным:", err));
                }
                renderPlaylists();
                await savePlaylistsToDisk();

                await showAlert(`Трек "${model.title}" добавлен в "${pl.name}"`, "Успех");

                if (playlistModal) playlistModal.style.display = 'none';
            });
            modalPlaylistList.appendChild(btn);
        });
        
        playlistModal.style.display = 'flex';
        focusFirst(playlistModal);
    }

    if (closeModalBtn) {
        closeModalBtn.addEventListener('click', () => {
            if (playlistModal) playlistModal.style.display = 'none';
        });
    }

    if (playlistModal) {
        playlistModal.addEventListener('click', (e) => {
            if (e.target === playlistModal) {
                playlistModal.style.display = 'none';
            }
        });
    }

    // ==========================================
    // 13. ИМПОРТ ПАПКИ
    // ==========================================
    document.getElementById('import-folder-btn')?.addEventListener('click', async () => {
        if (!invoke) return;
        
        const mediaLibPath = document.getElementById('media-lib-path')?.value;
        if (!mediaLibPath) {
            await showAlert("Сначала укажите папку для музыки в настройках!", "Внимание");
            return;
        }

        const sourceInput = document.getElementById('import-source-path');
        let sourcePath = sourceInput?.value?.trim() || '';
        if (!sourcePath) {
            sourcePath = await showPrompt("Введите путь к папке, откуда импортировать музыку:", "", "Импорт из папки");
        }
        if (!sourcePath) return;

        try {
            await invoke('set_media_lib', { path: mediaLibPath });
            const unsuitables = await invoke('copy_dir_to_ml', { path: sourcePath });
            
            if (unsuitables.length > 0) {
                await showAlert(`Импортировано, но ${unsuitables.length} файлов не подошли (не аудио или уже есть).`, "Импорт завершен");
            } else {
                await showAlert("Все треки успешно импортированы!", "Успех");
            }

            await loadLocalTracks();
        } catch (e) {
            await showAlert("Ошибка импорта: " + e, "Ошибка");
        }
    });

    // ==========================================
    // 14. ВЫБОР ДИРЕКТОРИИ
    // ==========================================
    document.getElementById('set-media-lib-btn')?.addEventListener('click', async () => {
        if (!invoke) return;
        
        const currentPath = document.getElementById('media-lib-path')?.value || '';
        const newPath = await showPrompt(`Текущая директория: ${currentPath}\n\nВведите новый путь к папке с музыкой:`, currentPath, "Главная директория");
        
        if (newPath && newPath !== currentPath) {
            try {
                await invoke('set_media_lib', { path: newPath });
                document.getElementById('media-lib-path').value = newPath;
                if (currentSettings) currentSettings.media_lib_dir = newPath;
                await showAlert("Главная директория обновлена!", "Успех");
            } catch (e) {
                await showAlert("Ошибка: " + e, "Ошибка");
            }
        }
    });

    // ==========================================
    // 15. СОХРАНЕНИЕ ПУТИ
    // ==========================================
    document.getElementById('media-lib-path')?.addEventListener('change', async (e) => {
        if (!invoke) return;
        const newPath = e.target.value.trim();
        if (!newPath) return;

        try {
            await invoke('set_media_lib', { path: newPath });
            if (currentSettings) currentSettings.media_lib_dir = newPath;
        } catch (err) {
            await showAlert("Ошибка сохранения пути: " + err, "Ошибка");
        }
    });

    // ==========================================
    // 16. ИМПОРТ ПЛЕЙЛИСТА
    // ==========================================
    const importModal = document.getElementById('import-platform-modal');
    const openImportModalBtn = document.getElementById('open-import-modal-btn');
    const closeImportModalBtn = document.getElementById('close-import-modal-btn');

    openImportModalBtn?.addEventListener('click', () => {
        if (importModal) {
            importModal.style.display = 'flex';
            focusFirst(importModal);
        }
    });

    closeImportModalBtn?.addEventListener('click', () => {
        if (importModal) importModal.style.display = 'none';
    });

    importModal?.addEventListener('click', (e) => {
        if (e.target === importModal) importModal.style.display = 'none';
    });

    document.querySelectorAll('.import-source-btn').forEach(btn => {
        btn.addEventListener('click', async () => {
            const platform = btn.getAttribute('data-platform');
            if (importModal) importModal.style.display = 'none';

            if (platform === 'soundcloud' || platform === 'yandex') {
                const titles = {
                    soundcloud: ["Вставьте ссылку на плейлист SoundCloud:", "Импорт SoundCloud"],
                    yandex: ["Вставьте ссылку на плейлист Яндекс.Музыки:", "Импорт Яндекс.Музыки"]
                };
                const url = await showPrompt(titles[platform][0], "", titles[platform][1]);
                if (url) {
                    document.querySelectorAll('.nav-links li').forEach(nav => nav.classList.remove('active'));
                    document.querySelectorAll('.tab-content').forEach(tab => tab.classList.remove('active'));
                    
                    const importNav = document.querySelector('.nav-links li[data-target="import-tab"]');
                    if (importNav) importNav.classList.add('active');
                    
                    const importTab = document.getElementById('import-tab');
                    if (importTab) importTab.classList.add('active');

                    if (platform === 'soundcloud') {
                        await runSoundCloudImport(url);
                    } else {
                        await runYandexImport(url);
                    }
                }
            } else if (platform === 'youtube') {
                await showAlert("YouTube Music в разработке. Следите за обновлениями!", "В разработке");
            }
        });
    });

    // ==========================================
    // 17. ФУНКЦИЯ ИМПОРТА
    // ==========================================
    const importPlaceholder = document.getElementById('import-placeholder');
    const importProgressContainer = document.getElementById('import-progress-container');
    const importProgressBar = document.getElementById('import-progress-bar');
    const importStatusText = document.getElementById('import-status-text');
    const importLog = document.getElementById('import-log');

    async function runSoundCloudImport(url) {
        if (!invoke) return;

        if (importPlaceholder) importPlaceholder.style.display = 'none';
        if (importProgressContainer) importProgressContainer.style.display = 'block';
        
        importStatusText.innerText = "Идет извлечение метаданных...";
        importProgressBar.style.width = '0%';
        importLog.innerText = "Подключение к SoundCloud...";

        const unlisten = await window.__TAURI__.event.listen('sc-import-progress', (event) => {
            const data = event.payload;
            const count = data.count;
            const trackTitle = data.track.title;

            importLog.innerText = `Обработан трек ${count}: ${trackTitle}`;
            
            let currentWidth = parseInt(importProgressBar.style.width) || 0;
            importProgressBar.style.width = `${Math.min(currentWidth + 3, 95)}%`;
            importProgressBar.setAttribute('aria-valuenow', String(Math.min(currentWidth + 3, 95)));
        });

        try {
            const tracks = await invoke('import_soundcloud_playlist', { url: url });
            
            importProgressBar.style.width = '100%';
            importProgressBar.setAttribute('aria-valuenow', '100');
            importStatusText.innerText = `Успешно импортировано ${tracks.length} треков!`;
            importLog.innerText = "Готово.";

            const playlistName = await showPrompt("Введите название для нового плейлиста:", "Импорт SC", "Сохранение плейлиста");
            if (playlistName && playlistName.trim()) {
                playlists.push({
                    name: playlistName.trim(),
                    tracks: tracks,
                    cover: null,
                    source: 'soundcloud',
                    source_url: url
                });
                renderPlaylists();
                await savePlaylistsToDisk();
            }

        } catch (e) {
            importStatusText.innerText = "Ошибка при импорте";
            importLog.innerText = `Ошибка: ${e}`;
            await showAlert("Ошибка: " + e, "Ошибка импорта");
        } finally {
            unlisten(); 
            setTimeout(() => {
                if (importProgressContainer) importProgressContainer.style.display = 'none';
                if (importPlaceholder) importPlaceholder.style.display = 'block';
            }, 3000);
        }
    }

    async function runYandexImport(url) {
        if (!invoke) return;

        if (importPlaceholder) importPlaceholder.style.display = 'none';
        if (importProgressContainer) importProgressContainer.style.display = 'block';

        importStatusText.innerText = "Идет импорт с Яндекс.Музыки...";
        importProgressBar.style.width = '15%';
        importProgressBar.setAttribute('aria-valuenow', '15');
        importLog.innerText = "Запрашиваю плейлист...";

        try {
            const tracks = await invoke('import_yandex_playlist', { url: url });

            importProgressBar.style.width = '100%';
            importProgressBar.setAttribute('aria-valuenow', '100');
            importStatusText.innerText = `Успешно импортировано ${tracks.length} треков!`;
            importLog.innerText = "Готово.";

            const playlistName = await showPrompt("Введите название для нового плейлиста:", "Импорт Яндекс", "Сохранение плейлиста");
            if (playlistName && playlistName.trim()) {
                playlists.push({
                    name: playlistName.trim(),
                    tracks: tracks,
                    cover: null,
                    source: 'yandex',
                    source_url: url
                });
                renderPlaylists();
                await savePlaylistsToDisk();
            }
        } catch (e) {
            importStatusText.innerText = "Ошибка при импорте";
            importLog.innerText = `Ошибка: ${e}`;
            await showAlert("Ошибка: " + e, "Ошибка импорта");
        } finally {
            setTimeout(() => {
                if (importProgressContainer) importProgressContainer.style.display = 'none';
                if (importPlaceholder) importPlaceholder.style.display = 'block';
            }, 3000);
        }
    }

    // ==========================================
    // 18. ДОКУМЕНТАЦИЯ
    // ==========================================
    document.getElementById('help-yandex-btn')?.addEventListener('click', () => {
        showAlert(
            "1. Откройте https://oauth.yandex.ru/ и создайте приложение.\n" +
            "2. Включите доступ к API Яндекс.Музыки.\n" +
            "3. Получите OAuth-токен (Device Flow или по коду).\n" +
            "4. Вставьте в поле выше именно токен, а не Client ID.\n\n" +
            "Client ID сам по себе доступ к API не даёт.",
            "Как получить токен Яндекса"
        );
    });

    // ==========================================
    // 19. ОЧИСТКА КЭША
    // ==========================================
    document.getElementById('clear-cache-btn')?.addEventListener('click', async () => {
        if (!invoke) return;
        
        const confirm = await showPrompt(
            "Вы уверены, что хотите удалить ВСЕ файлы из кэша? Это удалит и временные, и постоянные треки, которые вы добавляли в плейлисты.\n\nНапишите 'ДА' для подтверждения.", 
            "", 
            "Очистка кэша"
        );
        
        if (confirm && confirm.toUpperCase() === "ДА") {
            try {
                await invoke('clear_all_cache');
                await showAlert("Кэш успешно очищен!", "Успех");
                await refreshCache();
            } catch (e) {
                await showAlert("Ошибка очистки: " + e, "Ошибка");
            }
        }
    });

    // ==========================================
    // 20. СТАРТ
    // ==========================================
    startPositionTracking();
    initPlaylists();
    loadSettings();
    renderQueue();
    renderSearchHistory();
    refreshCache();

    invoke('smtc_error').then(error => {
        if (error) {
            showAlert(`Системный оверлей Windows недоступен: ${error}`, "SMTC");
        }
    }).catch(() => {});

    setTimeout(() => {
        if (currentSettings) {
            const needVpn = currentSettings.filter_youtube || 
                            currentSettings.filter_soundcloud || 
                            currentSettings.filter_audius;
            
            if (needVpn) {
                showVpnAlert();
            }
        }
    }, 1500);

    setTimeout(() => {
        showThanks();
    }, 4000);
});