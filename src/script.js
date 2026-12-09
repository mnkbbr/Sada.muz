document.addEventListener('DOMContentLoaded', () => {
    
    // Подключаем API Tauri
    const invoke = window.__TAURI__?.core?.invoke;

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

    // ==========================================
    // 1. НАСТРОЙКИ (ЗАГРУЗКА И СОХРАНЕНИЕ)
    // ==========================================
    let currentSettings = null;

    async function loadSettings() {
        if (!invoke) return;
        try {
            currentSettings = await invoke('load_settings');
            
            const tokenYandex = document.getElementById('token-yandex');
            const tokenSoundcloud = document.getElementById('token-soundcloud');
            const tokenAudius = document.getElementById('token-audius');
            const mediaLibInput = document.getElementById('media-lib-path');

            if (mediaLibInput) mediaLibInput.value = currentSettings.media_lib_dir || '';
            if (tokenYandex) tokenYandex.value = currentSettings.token_yandex || '';
            if (tokenSoundcloud) tokenSoundcloud.value = currentSettings.token_soundcloud || '';
            if (tokenAudius) tokenAudius.value = currentSettings.token_audius || '';
            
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
            const settings = {
                token_yandex: document.getElementById('token-yandex')?.value || '',
                token_soundcloud: document.getElementById('token-soundcloud')?.value || '',
                token_audius: document.getElementById('token-audius')?.value || '',
                filter_yandex: document.querySelector('.platform-filter[value="yandex"]')?.checked ?? true,
                filter_soundcloud: document.querySelector('.platform-filter[value="soundcloud"]')?.checked ?? true,
                filter_audius: document.querySelector('.platform-filter[value="audius"]')?.checked ?? true,
                filter_youtube: document.querySelector('.platform-filter[value="youtube"]')?.checked ?? true,
                media_lib_dir: document.getElementById('media-lib-path')?.value || '',
            };
            
            await invoke('save_settings', { newSettings: settings });
            console.log("Настройки сохранены");
            await showAlert("Настройки сохранены!", "Успех");
        } catch (e) {
            console.error("Ошибка сохранения настроек:", e);
            await showAlert("Ошибка сохранения: " + e, "Ошибка");
        }
    }

    document.getElementById('save-settings-btn')?.addEventListener('click', saveSettings);

    // ==========================================
    // 2. ПЕРЕКЛЮЧЕНИЕ ВКЛАДОК (МЕНЮ)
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
    // 3. ГЛОБАЛЬНЫЕ ПЕРЕМЕННЫЕ ПЛЕЕРА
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
    let isShuffle = false;
    let isRepeat = false;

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
        
        isPlaying = !isPlaying;
        updatePlayButton();

        if (invoke) {
            if (isPlaying) {
                invoke('resume_audio').catch(err => console.error("Ошибка resume:", err));
            } else {
                invoke('pause_audio').catch(err => console.error("Ошибка pause:", err));
            }
        }
    });

    // ==========================================
    // 4. ПОИСК (С УЧЕТОМ ФИЛЬТРОВ)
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
        if (!invoke || !query) return;
        try {
            const allResults = await invoke('search_all', { query: query });
            window.renderSearchResults(allResults);
        } catch (e) {
            console.error("Ошибка поиска:", e);
        }
    };

    // ==========================================
    // 5. РЕНДЕР РЕЗУЛЬТАТОВ ПОИСКА
    // ==========================================
    window.renderSearchResults = function(tracks) {
        currentPlaylist = tracks; 
        currentTrackIndex = -1;   

        const listContainer = document.querySelector('.track-list');
        listContainer.innerHTML = ''; 

        tracks.forEach((track, index) => {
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
                        onmouseover="this.style.transform='scale(1.1)'"
                        onmouseout="this.style.transform='scale(1)'"
                >+</button>
            `;

            const trackHTML = `
                <div class="track-item" data-id="${track.stream_url}" data-source="${track.source}" data-duration="${track.duration || 0}" data-index="${index}">
                    <div class="playing-indicator"><span></span><span></span><span></span></div>
                    <div class="track-item-cover">
                        ${track.cover_url ? `<img src="${track.cover_url}" alt="Cover">` : '🎵'}
                    </div>
                    <div class="track-item-info">
                        <h4>${track.title} <span class="track-source">${track.source || ''}</span></h4>
                        <p>${track.artist}</p>
                    </div>
                    <div class="track-item-duration">${track.duration || ''}</div>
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
                const track = tracks[trackIndex];
                if (track) {
                    openPlaylistModal(track);
                }
            });
        });
    };

    function attachSearchTrackClicks() {
        const newTrackItems = document.querySelectorAll('.track-item');
        
        newTrackItems.forEach(item => {
            item.addEventListener('click', async () => {
                currentTrackIndex = parseInt(item.getAttribute('data-index'));
                
                const title = item.querySelector('h4').innerText;
                const artist = item.querySelector('p').innerText;
                const imgElement = item.querySelector('.track-item-cover img');
                const source = item.getAttribute('data-source');
                const durationStr = item.getAttribute('data-duration');
                
                if (durationStr && durationStr.includes(':')) {
                    const [mins, secs] = durationStr.split(':');
                    currentTrackDuration = parseInt(mins) * 60 + parseInt(secs);
                } else {
                    currentTrackDuration = 0; 
                }
                
                const totalMins = Math.floor(currentTrackDuration / 60);
                const totalSecs = Math.floor(currentTrackDuration % 60);
                totalTimeEl.innerText = `${totalMins}:${totalSecs.toString().padStart(2, '0')}`;
                
                currentTrackSource = item.getAttribute('data-id');
                
                playerTrackTitle.innerText = title;
                playerTrackArtist.innerText = artist;
                if (imgElement) {
                    playerCover.innerHTML = `<img src="${imgElement.src}" alt="Cover">`;
                } else {
                    playerCover.innerHTML = '🎵';
                }

                document.querySelectorAll('.playing-indicator').forEach(ind => ind.classList.remove('active'));
                item.querySelector('.playing-indicator').classList.add('active');

                isPlaying = true;
                updatePlayButton();

                if (invoke) {
                    if (source === 'yandex') {
                        invoke('play_yandex_track', { trackId: currentTrackSource, title: title }).catch(err => showAlert(err, "Ошибка"));
                    } else if (source === 'audius') {
                        invoke('play_audius_track', { trackId: currentTrackSource, title: title }).catch(err => showAlert(err, "Ошибка"));
                    } else if (source === 'soundcloud') {
                        invoke('play_soundcloud_track', { trackId: currentTrackSource, title: title }).catch(err => showAlert(err, "Ошибка"));
                    } else if (source === 'local') {
                        invoke('play_local_file', { path: currentTrackSource }).catch(err => showAlert(err, "Ошибка"));
                    } else if (source === 'youtube') {
                        invoke('play_youtube_track', { trackId: currentTrackSource, title: title }).catch(err => showAlert(err, "Ошибка"));
                    }
                }
            });
        });
    }

    // ==========================================
    // 6. БИБЛИОТЕКА (ЛОКАЛЬНЫЕ ФАЙЛЫ)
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
        const downloadedPlaylist = playlists[0];
        if (!downloadedPlaylist) return;

        downloadedPlaylist.tracks = [];

        localTracks.forEach(track => {
            downloadedPlaylist.tracks.push({
                title: track.title,
                artist: track.artist,
                stream_url: track.file_path,
                source: 'local',
                duration: track.duration || '0:00',
                cover_url: track.cover_url || ''
            });
        });

        renderPlaylists();
        savePlaylistsToDisk();
    };

    // ==========================================
    // 7. ПРОГРЕСС-БАР И ПЕРЕМОТКА (ПЛЕЕР)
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

                const mins = Math.floor(pos / 60);
                const secs = Math.floor(pos % 60);
                currentTimeEl.innerText = `${mins}:${secs.toString().padStart(2, '0')}`;

                if (total > 0) {
                    const percent = (pos / total) * 100;
                    progressFill.style.width = `${Math.min(percent, 100)}%`;
                } else {
                    progressFill.style.width = '0%';
                }
            } catch (e) {
                // Игнорируем ошибки
            }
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
    // 8. ПЕРЕКЛЮЧЕНИЕ ТРЕКОВ (NEXT/PREV)
    // ==========================================
    const prevBtn = document.querySelector('.controls-buttons .control-btn:first-child');
    const nextBtn = document.querySelector('.controls-buttons .control-btn:last-child');

    if (prevBtn) {
        prevBtn.addEventListener('click', () => {
            if (currentPlaylist.length === 0) return;
            let newIndex = currentTrackIndex - 1;
            if (newIndex < 0) {
                newIndex = isRepeat ? currentPlaylist.length - 1 : 0;
            }
            playTrackByIndex(newIndex);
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
                    newIndex = isRepeat ? 0 : currentPlaylist.length - 1;
                }
            }
            playTrackByIndex(newIndex);
        });
    }

    async function playTrackByIndex(index) {
        if (index < 0 || index >= currentPlaylist.length) return;

        const track = currentPlaylist[index];
        currentTrackIndex = index;

        playerTrackTitle.innerText = track.title;
        playerTrackArtist.innerText = track.artist;
        if (track.cover_url) {
            playerCover.innerHTML = `<img src="${track.cover_url}" alt="Cover">`;
        } else {
            playerCover.innerHTML = '🎵';
        }

        if (track.duration && track.duration.includes(':')) {
            const [mins, secs] = track.duration.split(':');
            currentTrackDuration = parseInt(mins) * 60 + parseInt(secs);
        } else {
            currentTrackDuration = 0;
        }
        const totalMins = Math.floor(currentTrackDuration / 60);
        const totalSecs = Math.floor(currentTrackDuration % 60);
        totalTimeEl.innerText = `${totalMins}:${totalSecs.toString().padStart(2, '0')}`;

        document.querySelectorAll('.track-item').forEach(el => el.classList.remove('active'));
        document.querySelectorAll('.playing-indicator').forEach(ind => ind.classList.remove('active'));

        const activeEl = document.querySelector(`.track-item[data-index="${index}"]`);
        if (activeEl) {
            activeEl.classList.add('active');
            activeEl.querySelector('.playing-indicator').classList.add('active');
        }

        isPlaying = true;
        updatePlayButton();

        if (invoke) {
            const source = track.source;
            const trackId = track.stream_url;
            const title = track.title;
            if (source === 'yandex') {
                invoke('play_yandex_track', { trackId, title });
            } else if (source === 'audius') {
                invoke('play_audius_track', { trackId, title });
            } else if (source === 'soundcloud') {
                invoke('play_soundcloud_track', { trackId, title });
            } else if (source === 'local') {
                invoke('play_local_file', { path: trackId });
            }
        }
    }

    // ==========================================
    // 9. SHUFFLE И REPEAT
    // ==========================================
    const shuffleBtn = document.getElementById('shuffle-btn');
    const repeatBtn = document.getElementById('repeat-btn');

    if (shuffleBtn) {
        shuffleBtn.addEventListener('click', () => {
            isShuffle = !isShuffle;
            shuffleBtn.classList.toggle('active', isShuffle);
            console.log("Shuffle:", isShuffle);
        });
    }

    if (repeatBtn) {
        repeatBtn.addEventListener('click', () => {
            isRepeat = !isRepeat;
            repeatBtn.classList.toggle('active', isRepeat);
            console.log("Repeat:", isRepeat);
        });
    }

    // ==========================================
    // 10. ГРОМКОСТЬ
    // ==========================================
    const volumeBar = document.getElementById('volume-bar');
    const volumeFill = document.getElementById('volume-fill');
    let currentVolume = 0.7;

    if (volumeFill) volumeFill.style.width = `${currentVolume * 100}%`;

    if (volumeBar) {
        volumeBar.addEventListener('click', async (e) => {
            if (!invoke) return;
            const rect = volumeBar.getBoundingClientRect();
            const x = e.clientX - rect.left;
            currentVolume = Math.max(0, Math.min(1, x / rect.width));
            volumeFill.style.width = `${currentVolume * 100}%`;
            await invoke('set_volume', { volume: currentVolume });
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
            console.log("Плейлисты сохранены на диск");
        } catch (e) {
            console.error("Ошибка сохранения плейлистов:", e);
        }
    }

    function getTrackCountText(count) {
        if (count === 0) return '0 треков';
        if (count === 1) return '1 трек';
        if (count >= 2 && count <= 4) return `${count} трека`;
        return `${count} треков`;
    }

    function renderPlaylists() {
    const grid = document.getElementById('playlists-grid');
    if (!grid) return;
    
    grid.innerHTML = '';
    
    playlists.forEach((playlist, index) => {
        const card = document.createElement('div');
        card.className = 'playlist-card';
        card.style.position = 'relative';
        card.innerHTML = `
            <div class="playlist-cover">
                ${playlist.cover ? `<img src="${playlist.cover}" alt="Cover">` : '🎵'}
            </div>
            <div class="playlist-name">${playlist.name}</div>
            <div class="playlist-count">${getTrackCountText(playlist.tracks.length)}</div>
            
            <!-- Кнопки управления с SVG -->
            <div style="position: absolute; top: 10px; right: 10px; display: flex; gap: 5px;">
                <button class="edit-playlist-btn" data-index="${index}" style="
                    background: rgba(0,0,0,0.6); border: none; border-radius: 6px; 
                    color: #fff; cursor: pointer; padding: 6px; display: flex; align-items: center; justify-content: center;
                    transition: background 0.2s;
                " onmouseover="this.style.background='rgba(255,255,255,0.2)'" onmouseout="this.style.background='rgba(0,0,0,0.6)'">
                    <svg viewBox="0 0 24 24" width="16" height="16" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"></path>
                        <path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"></path>
                    </svg>
                </button>
                
                <button class="delete-playlist-btn" data-index="${index}" style="
                    background: rgba(0,0,0,0.6); border: none; border-radius: 6px; 
                    color: #ff4d4d; cursor: pointer; padding: 6px; display: flex; align-items: center; justify-content: center;
                    transition: background 0.2s;
                " onmouseover="this.style.background='rgba(255,255,255,0.2)'" onmouseout="this.style.background='rgba(0,0,0,0.6)'">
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
                // 1. Собираем ID треков, которые есть в других плейлистах
                const otherTracks = new Set();
                playlists.forEach((pl, idx) => {
                    if (idx !== index) {
                        pl.tracks.forEach(t => {
                            if (t.stream_url) otherTracks.add(t.stream_url);
                        });
                    }
                });

                // 2. Удаляем кэш для треков, которые больше нигде не используются
                for (const track of playlist.tracks) {
                    if (track.source && track.source !== 'local' && track.stream_url && !otherTracks.has(track.stream_url)) {
                        try {
                            await invoke('revert_cache_to_temp', { 
                                trackId: track.stream_url, 
                                source: track.source 
                            });
                        } catch (e) {
                            console.warn("Не удалось удалить кэш:", e);
                        }
                    }
                }

                // 3. Удаляем сам плейлист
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
        }
        renderPlaylists();
    }

    function openPlaylistView(playlist) {
    const playlistsView = document.getElementById('playlists-view');
    const detailView = document.getElementById('playlist-detail-view');
    const detailTitle = document.getElementById('playlist-detail-title');
    const detailTracks = document.getElementById('playlist-detail-tracks');

    if (!playlistsView || !detailView || !detailTitle || !detailTracks) return;

    playlistsView.style.display = 'none';
    detailView.style.display = 'block';

    detailTitle.innerText = playlist.name;
    detailTracks.innerHTML = '';

    if (playlist.tracks.length === 0) {
        detailTracks.innerHTML = '<p style="color: var(--text-muted); text-align: center; margin-top: 2rem;">Плейлист пуст. Добавьте треки из поиска.</p>';
        return;
    }

    playlist.tracks.forEach((track, index) => {
        const trackHTML = `
            <div class="track-item" data-id="${track.stream_url}" data-source="${track.source}" data-duration="${track.duration || 0}" data-index="${index}">
                <div class="playing-indicator"><span></span><span></span><span></span></div>
                <div class="track-item-cover">
                    ${track.cover_url ? `<img src="${track.cover_url}" alt="Cover">` : '🎵'}
                </div>
                <div class="track-item-info">
                    <h4>${track.title} <span class="track-source">${track.source || ''}</span></h4>
                    <p>${track.artist}</p>
                </div>
                <div class="track-item-duration">${track.duration || ''}</div>
                <button class="delete-track-btn" data-index="${index}" style="background: transparent; border: none; color: #ff4d4d; font-size: 1.2rem; cursor: pointer; margin-left: auto; padding: 10px;">✖</button>
            </div>
        `;
        detailTracks.insertAdjacentHTML('beforeend', trackHTML);
    });

    detailTracks.querySelectorAll('.track-item').forEach((item, index) => {
        item.addEventListener('click', async (e) => {
            if (e.target.classList.contains('delete-track-btn')) return;
            
            const track = playlist.tracks[index];
            currentTrackSource = track.stream_url;
            playerTrackTitle.innerText = track.title;
            playerTrackArtist.innerText = track.artist;
            if (track.cover_url) {
                playerCover.innerHTML = `<img src="${track.cover_url}" alt="Cover">`;
            } else {
                playerCover.innerHTML = '🎵';
            }
            isPlaying = true;
            updatePlayButton();

            if (invoke) {
                if (track.source === 'yandex') {
                    invoke('play_yandex_track', { trackId: track.stream_url, title: track.title });
                } else if (track.source === 'audius') {
                    invoke('play_audius_track', { trackId: track.stream_url, title: track.title });
                } else if (track.source === 'soundcloud') {
                    invoke('play_soundcloud_track', { trackId: track.stream_url, title: track.title });
                } else if (track.source === 'local') {
                    invoke('play_local_file', { path: track.stream_url });
                }
            }
        });
    });

    detailTracks.querySelectorAll('.delete-track-btn').forEach(btn => {
        btn.addEventListener('click', async (e) => {
            e.stopPropagation();
            const index = parseInt(btn.getAttribute('data-index'));
            if (index >= 0) {
                const track = playlist.tracks[index];
                
                // Удаляем трек из массива
                playlist.tracks.splice(index, 1);
                await savePlaylistsToDisk();

                // Если это не локальный файл, удаляем кэш
                if (track.source && track.source !== 'local' && track.stream_url) {
                    try {
                        await invoke('revert_cache_to_temp', { 
                            trackId: track.stream_url, 
                            source: track.source 
                        });
                    } catch (e) {
                        console.warn("Не удалось удалить кэш:", e);
                    }
                }

                openPlaylistView(playlist); // Перерисовываем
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
                // 1. Добавляем трек в плейлист
                pl.tracks.push(track);
                renderPlaylists();
                await savePlaylistsToDisk();
                
                // 2. Пытаемся сделать кэш постоянным
                if (track.source && track.source !== 'local' && track.stream_url) {
                    try {
                        console.log(`Попытка сделать кэш постоянным: ${track.stream_url}`);
                        await invoke('make_cache_permanent', { 
                            trackId: track.stream_url, 
                            source: track.source,
                            title: track.title
                        });
                    } catch (e) {
                        console.warn("Не удалось сделать трек постоянным в кэше:", e);
                    }
                }

                // 3. Показываем сообщение и ЗАКРЫВАЕМ модалку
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
    // 13. ИМПОРТ ПАПКИ С МУЗЫКОЙ
    // ==========================================
    document.getElementById('import-folder-btn')?.addEventListener('click', async () => {
        if (!invoke) return;
        
        const mediaLibPath = document.getElementById('media-lib-path')?.value;
        if (!mediaLibPath) {
            await showAlert("Сначала укажите папку для музыки в настройках!", "Внимание");
            return;
        }

        const sourcePath = await showPrompt("Введите путь к папке, откуда импортировать музыку:", "", "Импорт из папки");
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
    // 14. ВЫБОР ГЛАВНОЙ ДИРЕКТОРИИ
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
    // 15. СОХРАНЕНИЕ ПУТИ ПРИ ИЗМЕНЕНИИ
    // ==========================================
    document.getElementById('media-lib-path')?.addEventListener('change', async (e) => {
        if (!invoke) return;
        const newPath = e.target.value.trim();
        if (!newPath) return;

        try {
            await invoke('set_media_lib', { path: newPath });
            await loadSettings();
            console.log("Путь обновлен:", newPath);
        } catch (err) {
            await showAlert("Ошибка сохранения пути: " + err, "Ошибка");
        }
    });

    // ==========================================
    // 16. МОДАЛЬНОЕ ОКНО ВЫБОРА ПЛЕЙЛИСТА (ИМПОРТ)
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

    // Обработка выбора платформы
    document.querySelectorAll('.import-source-btn').forEach(btn => {
        btn.addEventListener('click', async () => {
            const platform = btn.getAttribute('data-platform');
            if (importModal) importModal.style.display = 'none';

            if (platform === 'soundcloud') {
                const url = await showPrompt("Вставьте ссылку на плейлист SoundCloud:", "", "Импорт SoundCloud");
                if (url) {
                    document.querySelectorAll('.nav-links li').forEach(nav => nav.classList.remove('active'));
                    document.querySelectorAll('.tab-content').forEach(tab => tab.classList.remove('active'));
                    
                    const importNav = document.querySelector('.nav-links li[data-target="import-tab"]');
                    if (importNav) importNav.classList.add('active');
                    
                    const importTab = document.getElementById('import-tab');
                    if (importTab) importTab.classList.add('active');

                    await runSoundCloudImport(url);
                }
            } else if (platform === 'youtube') {
                await showAlert("YouTube Music в разработке. Следите за обновлениями!", "В разработке");
            }
        });
    });

    // ==========================================
    // 17. ФУНКЦИЯ ИМПОРТА С ПРОГРЕСС-БАРОМ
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

    // ==========================================
    // 18. СТАРТ
    // ==========================================
    startPositionTracking();
    initPlaylists();
    loadSettings();
});