document.addEventListener('DOMContentLoaded', () => {
    
    // Подключаем API Tauri
    const invoke = window.__TAURI__?.core?.invoke;

    // ==========================================
    // ВЫБОР ИСТОЧНИКА (Яндекс / Audius)
    // ==========================================
    const sourceSelect = document.getElementById('source-select');
    let currentSource = 'yandex'; // По умолчанию Яндекс

    if (sourceSelect) {
        sourceSelect.addEventListener('change', (e) => {
            currentSource = e.target.value;
            console.log("Источник изменен на:", currentSource);
        });
    }

    // ==========================================
    // 1. ПЕРЕКЛЮЧЕНИЕ ВКЛАДОК (МЕНЮ)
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
    // 2. ГЛОБАЛЬНЫЕ ПЕРЕМЕННЫЕ ПЛЕЕРА
    // ==========================================
    const mainPlayBtn = document.getElementById('main-play-btn');
    const playIcon = document.getElementById('play-icon');
    const pauseIcon = document.getElementById('pause-icon');
    
    const playerTrackTitle = document.querySelector('.track-details h4');
    const playerTrackArtist = document.querySelector('.track-details p');
    const playerCover = document.querySelector('.track-cover-placeholder');

    let isPlaying = false;
    let currentTrackSource = ""; 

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

    // Кнопка Play/Pause (Главная внизу)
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
    // 3. ПОИСК (ВЫЗЫВАЕТСЯ ПРИ ВВОДЕ)
    // ==========================================
    const searchInput = document.getElementById('search-input');
    if (searchInput) {
        let timeout;
        searchInput.addEventListener('input', (e) => {
            clearTimeout(timeout);
            // Ждем 500 мс после последнего нажатия клавиши
            timeout = setTimeout(() => {
                window.performSearch(e.target.value);
            }, 500);
        });
    }

    window.performSearch = async function(query) {
        if (!invoke || !query) return;
        try {
            let results;
            if (currentSource === 'yandex') {
                results = await invoke('search_yandex', { query: query });
            } else {
                results = await invoke('search_audius', { query: query });
            }
            // Передаем массив напрямую, без JSON.parse
            window.renderSearchResults(results);
        } catch (e) {
            console.error("Ошибка поиска:", e);
        }
    };

    // ==========================================
    // 4. РЕНДЕР РЕЗУЛЬТАТОВ ПОИСКА
    // ==========================================
    window.renderSearchResults = function(tracks) {
        const listContainer = document.querySelector('.track-list');
        listContainer.innerHTML = ''; 

        tracks.forEach(track => {
            const trackHTML = `
                <div class="track-item" data-id="${track.stream_url}">
                    <div class="playing-indicator"><span></span><span></span><span></span></div>
                    <div class="track-item-cover">
                        ${track.cover_url ? `<img src="${track.cover_url}" alt="Cover">` : '🎵'}
                    </div>
                    <div class="track-item-info">
                        <h4>${track.title}</h4>
                        <p>${track.artist}</p>
                    </div>
                    <div class="track-item-duration">${track.duration || ''}</div>
                </div>
            `;
            listContainer.insertAdjacentHTML('beforeend', trackHTML);
        });

        attachSearchTrackClicks();
    };

    function attachSearchTrackClicks() {
        const newTrackItems = document.querySelectorAll('.track-item');
        
        newTrackItems.forEach(item => {
            item.addEventListener('click', () => {
                const title = item.querySelector('h4').innerText;
                const artist = item.querySelector('p').innerText;
                const imgElement = item.querySelector('.track-item-cover img');
                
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

                // ВЫБОР КОМАНДЫ В ЗАВИСИМОСТИ ОТ ИСТОЧНИКА
                if (invoke) {
                    if (currentSource === 'yandex') {
                        // Используем trackId (camelCase) для Tauri
                        invoke('play_yandex_track', { trackId: currentTrackSource })
                            .then(response => console.log("Rust:", response))
                            .catch(err => alert("Ошибка Яндекса: " + err));
                    } else {
                        // Используем trackId (camelCase) для Tauri
                        invoke('play_audius_track', { trackId: currentTrackSource })
                            .then(response => console.log("Rust:", response))
                            .catch(err => alert("Ошибка Audius: " + err));
                    }
                }
            });
        });
    }

    // ==========================================
    // 5. БИБЛИОТЕКА (ЛОКАЛЬНЫЕ ФАЙЛЫ)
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
    // 6. ЗАГРУЗКИ (Визуал)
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

});