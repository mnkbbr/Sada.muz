document.addEventListener('DOMContentLoaded', () => {
    
    // Подключаем API Tauri
    const invoke = window.__TAURI__?.core?.invoke;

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

            if (tokenYandex) tokenYandex.value = currentSettings.token_yandex || '';
            if (tokenSoundcloud) tokenSoundcloud.value = currentSettings.token_soundcloud || '';
            if (tokenAudius) tokenAudius.value = currentSettings.token_audius || '';
            
            document.querySelectorAll('.platform-filter').forEach(cb => {
                const val = cb.value;
                if (val === 'yandex') cb.checked = currentSettings.filter_yandex;
                if (val === 'soundcloud') cb.checked = currentSettings.filter_soundcloud;
                if (val === 'audius') cb.checked = currentSettings.filter_audius;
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
            };
            await invoke('save_settings', { newSettings: settings });
            console.log("Настройки сохранены");
            alert("Настройки сохранены!");
        } catch (e) {
            console.error("Ошибка сохранения настроек:", e);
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
        
        const useYandex = document.querySelector('.platform-filter[value="yandex"]')?.checked ?? true;
        const useAudius = document.querySelector('.platform-filter[value="audius"]')?.checked ?? true;
        const useSoundcloud = document.querySelector('.platform-filter[value="soundcloud"]')?.checked ?? true;
        
        let allResults = [];
        
        if (useYandex) {
            try {
                const yandexResults = await invoke('search_yandex', { query: query });
                allResults = allResults.concat(yandexResults);
            } catch (e) {
                console.error("Ошибка поиска Яндекса:", e);
            }
        }
        
        if (useAudius) {
            try {
                const audiusResults = await invoke('search_audius', { query: query });
                allResults = allResults.concat(audiusResults);
            } catch (e) {
                console.error("Ошибка поиска Audius:", e);
            }
        }
        
        if (useSoundcloud) {
            try {
                const scResults = await invoke('search_soundcloud', { query: query });
                allResults = allResults.concat(scResults);
            } catch (e) {
                console.error("Ошибка поиска SoundCloud:", e);
            }
        }
        
        window.renderSearchResults(allResults);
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
            item.addEventListener('click', () => {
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
                        invoke('play_yandex_track', { trackId: currentTrackSource })
                            .then(response => console.log("Rust:", response))
                            .catch(err => alert("Ошибка Яндекса: " + err));
                    } else if (source === 'audius') {
                        invoke('play_audius_track', { trackId: currentTrackSource })
                            .then(response => console.log("Rust:", response))
                            .catch(err => alert("Ошибка Audius: " + err));
                    } else if (source === 'soundcloud') {
                        invoke('play_soundcloud_track', { trackId: currentTrackSource })
                            .then(response => console.log("Rust:", response))
                            .catch(err => alert("Ошибка SoundCloud: " + err));
                    }
                }
            });
        });
    }

    // ==========================================
    // 6. БИБЛИОТЕКА (ЛОКАЛЬНЫЕ ФАЙЛЫ)
    // ==========================================
    window.renderLibrary = function(localTracks) {
        const libraryGrid = document.querySelector('.library-grid');
        libraryGrid.innerHTML = '';

        localTracks.forEach(track => {
            const cardHTML = `
                <div class="library-card" data-url="${track.file_path}">
                    <div class="library-cover">
                        ${track.cover_url ? `<img src="${track.cover_url}" alt="Cover">` : '🎵'}
                    </div>
                    <h4>${track.title}</h4>
                    <p>${track.artist}</p>
                </div>
            `;
            libraryGrid.insertAdjacentHTML('beforeend', cardHTML);
        });

        attachLibraryClicks();
    };

    function attachLibraryClicks() {
        const cards = document.querySelectorAll('.library-card');
        cards.forEach(card => {
            card.addEventListener('click', () => {
                const title = card.querySelector('h4').innerText;
                const artist = card.querySelector('p').innerText;
                const imgElement = card.querySelector('.library-cover img');
                
                const filePath = card.getAttribute('data-url');

                playerTrackTitle.innerText = title;
                playerTrackArtist.innerText = artist;
                if (imgElement) {
                    playerCover.innerHTML = `<img src="${imgElement.src}" alt="Cover">`;
                } else {
                    playerCover.innerHTML = '🎵';
                }

                isPlaying = true;
                updatePlayButton();
                
                if (invoke) {
                    invoke('play_local_file', { path: filePath })
                        .then(res => console.log(res))
                        .catch(err => console.error(err));
                }
            });
        });
    }

    // ==========================================
    // 7. ЗАГРУЗКИ (Визуал)
    // ==========================================
    const activeDownload = document.querySelector('.download-item:not(.completed)');
    if (activeDownload) {
        let progress = 45;
        const fill = activeDownload.querySelector('.download-bar-fill');
        const text = activeDownload.querySelector('.download-percent');

        setInterval(() => {
            if (progress < 100) {
                progress += 1;
                fill.style.width = progress + '%';
                text.innerText = progress + '%';
            } else {
                activeDownload.classList.add('completed');
                text.innerText = 'Готово';
                activeDownload.querySelector('.track-item-cover').innerText = '✅';
            }
        }, 500);
    }

    // ==========================================
    // 8. ПРОГРЕСС-БАР И ПЕРЕМОТКА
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
    // 9. ПЕРЕКЛЮЧЕНИЕ ТРЕКОВ (NEXT/PREV)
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
            if (source === 'yandex') {
                invoke('play_yandex_track', { trackId });
            } else if (source === 'audius') {
                invoke('play_audius_track', { trackId });
            } else if (source === 'soundcloud') {
                invoke('play_soundcloud_track', { trackId });
            }
        }
    }

    // ==========================================
    // 10. SHUFFLE И REPEAT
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
    // 11. ГРОМКОСТЬ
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
    // 12. ПЛЕЙЛИСТЫ
    // ==========================================
    let playlists = [];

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
            card.innerHTML = `
                <div class="playlist-cover">
                    ${playlist.cover ? `<img src="${playlist.cover}" alt="Cover">` : '🎵'}
                </div>
                <div class="playlist-name">${playlist.name}</div>
                <div class="playlist-count">${getTrackCountText(playlist.tracks.length)}</div>
            `;
            card.addEventListener('click', () => {
                openPlaylistView(playlist);
            });
            grid.appendChild(card);
        });
    }

    document.getElementById('create-playlist-btn')?.addEventListener('click', () => {
        const name = prompt("Введите название плейлиста:");
        if (name && name.trim()) {
            playlists.push({ name: name.trim(), tracks: [], cover: null });
            renderPlaylists();
        }
    });

    if (playlists.length === 0) {
        playlists.push({ name: "Скачанное", tracks: [], cover: null });
        renderPlaylists();
    }

    // Открытие плейлиста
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
                </div>
            `;
            detailTracks.insertAdjacentHTML('beforeend', trackHTML);
        });

        detailTracks.querySelectorAll('.track-item').forEach((item, index) => {
            item.addEventListener('click', () => {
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
                        invoke('play_yandex_track', { trackId: track.stream_url });
                    } else if (track.source === 'audius') {
                        invoke('play_audius_track', { trackId: track.stream_url });
                    } else if (track.source === 'soundcloud') {
                        invoke('play_soundcloud_track', { trackId: track.stream_url });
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
    // 13. МОДАЛЬНОЕ ОКНО ВЫБОРА ПЛЕЙЛИСТА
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
            btn.addEventListener('click', () => {
                pl.tracks.push(track);
                renderPlaylists();
                alert(`Трек "${track.title}" добавлен в "${pl.name}"`);
                closeModal();
            });
            modalPlaylistList.appendChild(btn);
        });
        
        playlistModal.style.display = 'flex';
    }

    function closeModal() {
        if (playlistModal) playlistModal.style.display = 'none';
    }

    closeModalBtn?.addEventListener('click', closeModal);
    
    playlistModal?.addEventListener('click', (e) => {
        if (e.target === playlistModal) closeModal();
    });

    // ==========================================
    // 14. СТАРТ
    // ==========================================
    startPositionTracking();
    loadSettings();
});