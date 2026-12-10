document.addEventListener('DOMContentLoaded', () => {
    
    // Подключаем API Tauri
    const invoke = window.__TAURI__?.core?.invoke;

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
        try {
            const url = new URL(String(value));
            return (url.protocol === 'http:' || url.protocol === 'https:') ? url.href : '';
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

    // === УНИВЕРСАЛЬНЫЕ МОДАЛКИ ===
    function showAlert(text, title = "Сообщение") {
        return new Promise((resolve) => {
            const modal = document.getElementById('custom-alert-modal');
            document.getElementById('custom-alert-title').innerText = title;
            document.getElementById('custom-alert-text').innerText = text;
            
            modal.style.display = 'flex';
            
            const okBtn = document.getElementById('custom-alert-ok-btn');
            okBtn.onclick = () => {
                modal.style.display = 'none';
                resolve();
            };
        });
    }

    function showPrompt(text, defaultText = "", title = "Ввод данных") {
        return new Promise((resolve) => {
            const modal = document.getElementById('custom-prompt-modal');
            document.getElementById('custom-prompt-title').innerText = title;
            document.getElementById('custom-prompt-text').innerText = text;
            const input = document.getElementById('custom-prompt-input');
            input.value = defaultText;
            
            modal.style.display = 'flex';
            input.focus();

            const okBtn = document.getElementById('custom-prompt-ok-btn');
            const cancelBtn = document.getElementById('custom-prompt-cancel-btn');

            const newOkBtn = okBtn.cloneNode(true);
            const newCancelBtn = cancelBtn.cloneNode(true);
            okBtn.parentNode.replaceChild(newOkBtn, okBtn);
            cancelBtn.parentNode.replaceChild(newCancelBtn, cancelBtn);

            newOkBtn.onclick = () => {
                modal.style.display = 'none';
                resolve(input.value);
            };
            newCancelBtn.onclick = () => {
                modal.style.display = 'none';
                resolve(null);
            };
        });
    }

    function showVpnAlert() {
        if (localStorage.getItem('vpnAlertDismissed') === 'true') return;

        const modal = document.getElementById('vpn-modal');
        if (!modal) return;
        
        modal.style.display = 'flex';
        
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
            if (tokenYandex) tokenYandex.value = currentSettings.token_yandex || '';
            if (tokenAudius) tokenAudius.value = currentSettings.token_audius || '';

            const losslessToggle = document.getElementById('yandex-lossless');
            if (losslessToggle) losslessToggle.checked = currentSettings.yandex_lossless ?? false;
            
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

            const settings = {
                token_yandex: document.getElementById('token-yandex')?.value || '',
                token_audius: document.getElementById('token-audius')?.value || '',
                filter_yandex: document.querySelector('.platform-filter[value="yandex"]')?.checked ?? true,
                filter_soundcloud: document.querySelector('.platform-filter[value="soundcloud"]')?.checked ?? true,
                filter_audius: document.querySelector('.platform-filter[value="audius"]')?.checked ?? true,
                filter_youtube: document.querySelector('.platform-filter[value="youtube"]')?.checked ?? true,
                yandex_lossless: document.getElementById('yandex-lossless')?.checked ?? false,
                media_lib_dir: mediaLibDir,
            };
            
            await invoke('save_settings', { newSettings: settings });
            await showAlert("Настройки сохранены!", "Успех");
        } catch (e) {
            console.error("Ошибка сохранения настроек:", e);
            await showAlert("Ошибка сохранения: " + e, "Ошибка");
        }
    }

    document.getElementById('save-settings-btn')?.addEventListener('click', saveSettings);

    // ==========================================
    // 2. ВКЛАДКИ
    // ==========================================
    const navItems = document.querySelectorAll('.nav-links li');
    const tabs = document.querySelectorAll('.tab-content');

    navItems.forEach(item => {
        item.addEventListener('click', () => {
            navItems.forEach(nav => nav.classList.remove('active'));
            tabs.forEach(tab => tab.classList.remove('active'));

            item.classList.add('active');
            const targetId = item.getAttribute('data-target');
            document.getElementById(targetId).classList.add('active');

            if (targetId === 'library-tab') {
                loadLocalTracks();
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

    let isPlaying = false;
    let currentTrackSource = ""; 
    let currentTrackDuration = 0; 
    let currentPlaylist = []; 
    let currentTrackIndex = -1; 
    let currentQueueIsPlaylist = false;
    let isShuffle = false;
    let isRepeat = false;
    let isPlaylistGridView = false; 
    let playRequestId = 0;
    let playbackEnded = false;
    let searchTracks = [];
    let searchRequestSeq = 0;

    function updatePlayButton() {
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

    mainPlayBtn.addEventListener('click', () => {
        if (!currentTrackSource) return; 

        if (playbackEnded && currentPlaylist.length > 0) {
            playTrackByIndex(currentTrackIndex >= 0 ? currentTrackIndex : 0, currentQueueIsPlaylist);
            return;
        }
        
        isPlaying = !isPlaying;
        updatePlayButton();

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
    });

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
        } catch (e) {
            if (seq === searchRequestSeq) console.error("Ошибка поиска:", e);
        }
    };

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

            const trackHTML = `
                <div class="track-item" data-id="${escapeHtml(track.stream_url)}" data-source="${escapeHtml(track.source || '')}" data-duration="${escapeHtml(track.duration || '0')}" data-index="${index}">
                    <div class="playing-indicator"><span></span><span></span><span></span></div>
                    <div class="track-item-cover">
                        ${cover ? `<img src="${escapeHtml(cover)}" alt="Cover">` : '🎵'}
                    </div>
                    <div class="track-item-info">
                        <h4>${escapeHtml(track.title)} <span class="track-source">${escapeHtml(track.source || '')}</span></h4>
                        <p>${escapeHtml(track.artist)}</p>
                    </div>
                    <div class="track-item-duration">${escapeHtml(track.duration || '')}</div>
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
    };

    function attachSearchTrackClicks() {
        const list = document.querySelector('#search-tab .track-list');
        if (!list) return;

        list.querySelectorAll('.track-item').forEach(item => {
            item.addEventListener('click', () => {
                const index = parseInt(item.getAttribute('data-index'), 10);
                if (!Number.isInteger(index) || !searchTracks[index]) return;
                currentPlaylist = searchTracks;
                currentQueueIsPlaylist = false;
                playTrackByIndex(index, false);
            });
        });
    }

    // ==========================================
    // 6. ЛОКАЛЬНЫЕ ТРЕКИ
    // ==========================================
    async function loadLocalTracks() {
        if (!invoke) return;
        try {
            const localTracks = await invoke('get_local_tracks');
            window.renderLibrary(localTracks);
        } catch (e) {
            console.error("Ошибка загрузки локальных треков:", e);
        }
    }

    window.renderLibrary = function(localTracks) {
        if (!Array.isArray(playlists) || playlists.length === 0) return;

        let downloadedPlaylist = playlists.find(pl => pl.name === 'Скачанное');
        if (!downloadedPlaylist) {
            downloadedPlaylist = { name: 'Скачанное', tracks: [], cover: null };
            playlists.unshift(downloadedPlaylist);
        }

        // Локальные треки пересобираем из медиатеки, добавленные вручную — сохраняем.
        const manualTracks = downloadedPlaylist.tracks.filter(t => t.source !== 'local');
        const localEntries = localTracks.map(track => ({
            title: track.title,
            artist: track.artist,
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

    function startPositionTracking() {
        if (positionInterval) clearInterval(positionInterval);
        positionInterval = setInterval(async () => {
            if (!invoke) return;
            try {
                const pos = await invoke('get_current_position');
                const total = currentTrackDuration;

                currentTimeEl.innerText = formatTime(pos);

                if (total > 0) {
                    const percent = (pos / total) * 100;
                    progressFill.style.width = `${Math.min(percent, 100)}%`;
                } else {
                    progressFill.style.width = '0%';
                }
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
            const newPos = percent * total;
            await invoke('seek_audio', { position: newPos });
        });
    }

    // ==========================================
    // 8. NEXT / PREV
    // ==========================================
    const prevBtn = document.getElementById('prev-btn');
    const nextBtn = document.getElementById('next-btn');

    if (prevBtn) {
        prevBtn.addEventListener('click', () => {
            if (currentPlaylist.length === 0) return;
            let newIndex = currentTrackIndex - 1;
            if (newIndex < 0) {
                newIndex = isRepeat ? currentPlaylist.length - 1 : 0;
            }
            playTrackByIndex(newIndex, currentQueueIsPlaylist);
        });
    }

    if (nextBtn) {
        nextBtn.addEventListener('click', () => {
            if (currentPlaylist.length === 0) return;
            let newIndex;
            if (isShuffle) {
                newIndex = Math.floor(Math.random() * currentPlaylist.length);
            } else {
                newIndex = currentTrackIndex + 1;
                if (newIndex >= currentPlaylist.length) {
                    if (!isRepeat) {
                        isPlaying = false;
                        updatePlayButton();
                        return;
                    }
                    newIndex = 0;
                }
            }
            playTrackByIndex(newIndex, currentQueueIsPlaylist);
        });
    }

    if (window.__TAURI__?.event) {
        window.__TAURI__.event.listen('track-ended', () => {
            if (isRepeat) {
                playTrackByIndex(currentTrackIndex, currentQueueIsPlaylist);
                return;
            }
            if (currentTrackIndex + 1 >= currentPlaylist.length) {
                playbackEnded = true;
                isPlaying = false;
                updatePlayButton();
                return;
            }
            playTrackByIndex(currentTrackIndex + 1, currentQueueIsPlaylist);
        });

        window.__TAURI__.event.listen('playback-error', (event) => {
            playbackEnded = true;
            isPlaying = false;
            updatePlayButton();
            showAlert(String(event.payload || "Не удалось воспроизвести трек"), "Ошибка воспроизведения");
        });

        window.__TAURI__.event.listen('audio-init-error', (event) => {
            showAlert("Аудиоустройство недоступно: " + event.payload, "Нет звука");
        });
    }

    async function playTrackByIndex(index, isPermanent = false) {
        if (index < 0 || index >= currentPlaylist.length) return;

        const track = currentPlaylist[index];
        currentTrackIndex = index;
        currentTrackSource = track.stream_url;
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
            playerCover.textContent = '🎵';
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
                vinylCover.textContent = '🎵';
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
        totalTimeEl.innerText = formatTime(currentTrackDuration);
        currentTimeEl.innerText = '0:00';
        progressFill.style.width = '0%';

        const queueRoot = currentQueueIsPlaylist
            ? document.getElementById('playlist-detail-tracks')
            : document.querySelector('#search-tab .track-list');

        if (queueRoot) {
            queueRoot.querySelectorAll('.track-item').forEach(el => el.classList.remove('active'));
            queueRoot.querySelectorAll('.playing-indicator').forEach(ind => ind.classList.remove('active'));

            const activeEl = queueRoot.querySelector(`.track-item[data-index="${index}"]`);
            if (activeEl) {
                activeEl.classList.add('active');
                activeEl.querySelector('.playing-indicator')?.classList.add('active');
            }
        }

        isPlaying = true;
        updatePlayButton();

        const vinyl = document.querySelector('.vinyl-record');
        if (vinyl) {
            vinyl.classList.remove('paused');
        }

        if (invoke) {
            const source = track.source;
            const trackId = track.stream_url;
            const title = track.title;
            const requestId = ++playRequestId;
            const fail = (err) => {
                if (requestId === playRequestId) {
                    playbackEnded = true;
                    isPlaying = false;
                    updatePlayButton();
                }
                showAlert(err, "Ошибка");
            };

            if (source === 'yandex') {
                invoke('play_yandex_track', { trackId, title, isPermanent, requestId }).catch(fail);
            } else if (source === 'audius') {
                invoke('play_audius_track', { trackId, title, isPermanent, requestId }).catch(fail);
            } else if (source === 'soundcloud') {
                invoke('play_soundcloud_track', { trackId, title, isPermanent, requestId }).catch(fail);
            } else if (source === 'local') {
                invoke('play_local_file', { path: trackId }).then(async () => {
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
                invoke('play_youtube_track', { trackId, title, isPermanent, requestId }).catch(fail);
            }
        }
    }

    // ==========================================
    // 9. SHUFFLE / REPEAT
    // ==========================================
    const shuffleBtn = document.getElementById('shuffle-btn');
    const repeatBtn = document.getElementById('repeat-btn');

    if (shuffleBtn) {
        shuffleBtn.addEventListener('click', () => {
            isShuffle = !isShuffle;
            shuffleBtn.classList.toggle('active', isShuffle);
        });
    }

    if (repeatBtn) {
        repeatBtn.addEventListener('click', () => {
            isRepeat = !isRepeat;
            repeatBtn.classList.toggle('active', isRepeat);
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
        if (muteBtn) muteBtn.classList.toggle('active', currentVolume === 0);
        if (invoke) {
            invoke('set_volume', { volume: currentVolume })
                .catch(err => console.warn("Не удалось установить громкость:", err));
        }
    }

    applyVolume();

    if (volumeBar) {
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
        
        playlists.forEach((playlist, index) => {
            const card = document.createElement('div');
            card.className = 'playlist-card';
            card.style.position = 'relative';
            const cover = safeImageUrl(playlist.cover);
            card.innerHTML = `
                <div class="playlist-cover">
                    ${cover ? `<img src="${escapeHtml(cover)}" alt="Cover">` : '🎵'}
                </div>
                <div class="playlist-name">${escapeHtml(playlist.name)}</div>
                <div class="playlist-count">${getTrackCountText(playlist.tracks.length)}</div>
                
                <div style="position: absolute; top: 10px; right: 10px; display: flex; gap: 5px;">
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

            const editBtn = card.querySelector('.edit-playlist-btn');
            editBtn.addEventListener('click', async (e) => {
                e.stopPropagation();
                const newName = await showPrompt("Новое название плейлиста:", playlist.name, "Переименовать");
                if (newName && newName.trim()) {
                    playlist.name = newName.trim();
                    renderPlaylists();
                    await savePlaylistsToDisk();
                }
            });

            const deleteBtn = card.querySelector('.delete-playlist-btn');
            deleteBtn.addEventListener('click', async (e) => {
                e.stopPropagation();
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
            playlists = [{ name: "Скачанное", tracks: [], cover: null }];
            await savePlaylistsToDisk();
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

        if (playlist.tracks.length === 0) {
            currentPlaylist = [];
            currentTrackIndex = -1;
            currentQueueIsPlaylist = true;
            detailTracks.innerHTML = '<p style="color: var(--text-muted); text-align: center; margin-top: 2rem;">Плейлист пуст. Добавьте треки из поиска.</p>';
            return;
        }

        playlist.tracks.forEach((track, index) => {
            const cover = safeImageUrl(track.cover_url);
            const trackHTML = `
                <div class="track-item" data-id="${escapeHtml(track.stream_url)}" data-source="${escapeHtml(track.source || '')}" data-duration="${escapeHtml(track.duration || '0')}" data-index="${index}">
                    <div class="playing-indicator"><span></span><span></span><span></span></div>
                    <div class="track-item-cover">
                        ${cover ? `<img src="${escapeHtml(cover)}" alt="Cover">` : '🎵'}
                    </div>
                    <div class="track-item-info">
                        <h4>${escapeHtml(track.title)} <span class="track-source">${escapeHtml(track.source || '')}</span></h4>
                        <p>${escapeHtml(track.artist)}</p>
                    </div>
                    <div class="track-item-duration">${escapeHtml(track.duration || '')}</div>
                    <button class="delete-track-btn" data-index="${index}" style="background: transparent; border: none; color: #ff4d4d; font-size: 1.2rem; cursor: pointer; margin-left: auto; padding: 10px;">✖</button>
                </div>
            `;
            detailTracks.insertAdjacentHTML('beforeend', trackHTML);
        });

        currentPlaylist = playlist.tracks;
        currentTrackIndex = -1;
        currentQueueIsPlaylist = true;

        detailTracks.querySelectorAll('.track-item').forEach((item, index) => {
            item.addEventListener('click', async (e) => {
                if (e.target.classList.contains('delete-track-btn')) return;
                playTrackByIndex(index, true);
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
                    await savePlaylistsToDisk();

                    if (track.source && track.source !== 'local' && track.stream_url && !otherTracks.has(track.stream_url)) {
                        try {
                            await invoke('revert_cache_to_temp', { trackId: track.stream_url, source: track.source });
                        } catch (e) {
                            console.warn("Не удалось вернуть кэш в temp:", e);
                        }
                    }

                    openPlaylistView(playlist); 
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

    function openPlaylistModal(track) {
        if (!playlistModal || !modalPlaylistList) return;
        
        modalPlaylistList.innerHTML = '';
        
        playlists.forEach((pl, index) => {
            const btn = document.createElement('button');
            btn.className = 'modal-playlist-item';
            btn.innerText = `${pl.name} (${getTrackCountText(pl.tracks.length)})`;
            
            btn.addEventListener('click', async () => {
                pl.tracks.push(track);
                if (track.source && track.source !== 'local' && track.stream_url) {
                    invoke('make_cache_permanent', { trackId: track.stream_url, source: track.source })
                        .catch(err => console.warn("Не удалось сделать кэш постоянным:", err));
                }
                renderPlaylists();
                await savePlaylistsToDisk();
                
                await showAlert(`Трек "${track.title}" добавлен в "${pl.name}"`, "Успех");
                
                if (playlistModal) playlistModal.style.display = 'none';
            });
            modalPlaylistList.appendChild(btn);
        });
        
        playlistModal.style.display = 'flex';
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
                await loadSettings();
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
            await loadSettings();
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
        if (importModal) importModal.style.display = 'flex';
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
        });

        try {
            const tracks = await invoke('import_soundcloud_playlist', { url: url });
            
            importProgressBar.style.width = '100%';
            importStatusText.innerText = `Успешно импортировано ${tracks.length} треков!`;
            importLog.innerText = "Готово.";

            const playlistName = await showPrompt("Введите название для нового плейлиста:", "Импорт SC", "Сохранение плейлиста");
            if (playlistName && playlistName.trim()) {
                playlists.push({
                    name: playlistName.trim(),
                    tracks: tracks,
                    cover: null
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
        importLog.innerText = "Запрашиваю плейлист...";

        try {
            const tracks = await invoke('import_yandex_playlist', { url: url });

            importProgressBar.style.width = '100%';
            importStatusText.innerText = `Успешно импортировано ${tracks.length} треков!`;
            importLog.innerText = "Готово.";

            const playlistName = await showPrompt("Введите название для нового плейлиста:", "Импорт Яндекс", "Сохранение плейлиста");
            if (playlistName && playlistName.trim()) {
                playlists.push({
                    name: playlistName.trim(),
                    tracks: tracks,
                    cover: null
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