document.addEventListener('DOMContentLoaded', () => {
    
    // Подключаем API Tauri
    // window.__TAURI__ доступен, если в tauri.conf.json включен withGlobalTauri
    const invoke = window.__TAURI__?.core?.invoke;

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
    let currentTrackUrl = ""; 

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

    // Кнопка Play/Pause
    mainPlayBtn.addEventListener('click', () => {
        // Если ссылки нет, ничего не делаем
        if (!currentTrackUrl) return; 
        
        isPlaying = !isPlaying;
        updatePlayButton();

        // Вызов Rust для паузы/воспроизведения
        if (invoke) {
            const command = isPlaying ? 'play_audio' : 'pause_audio';
            invoke(command).catch(err => console.error("Ошибка при " + command + ":", err));
        }
    });

    // ==========================================
    // 3. ДИНАМИЧЕСКИЙ РЕНДЕР СПИСКА ПОИСКА
    // ==========================================
    window.renderSearchResults = function(tracks) {
        const listContainer = document.querySelector('.track-list');
        listContainer.innerHTML = ''; 

        tracks.forEach(track => {
            const trackHTML = `
                <div class="track-item" data-url="${track.stream_url}">
                    <div class="playing-indicator"><span></span><span></span><span></span></div>
                    <div class="track-item-cover">
                        ${track.cover_url ? `<img src="${track.cover_url}" alt="Cover">` : '🎵'}
                    </div>
                    <div class="track-item-info">
                        <h4>${track.title}</h4>
                        <p>${track.artist}</p>
                    </div>
                    <div class="track-item-duration">${track.duration}</div>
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
                
                currentTrackUrl = item.getAttribute('data-url');
                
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

                // Вызов Rust для запуска трека из сети
                if (invoke) {
                    invoke('play_audio', { url: currentTrackUrl })
                        .then(response => console.log("Rust:", response))
                        .catch(err => console.error("Ошибка запуска:", err));
                }
            });
        });
    }

    // ==========================================
    // 4. ДИНАМИЧЕСКИЙ РЕНДЕР БИБЛИОТЕКИ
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
                
                currentTrackUrl = card.getAttribute('data-url');

                playerTrackTitle.innerText = title;
                playerTrackArtist.innerText = artist;
                if (imgElement) {
                    playerCover.innerHTML = `<img src="${imgElement.src}" alt="Cover">`;
                } else {
                    playerCover.innerHTML = '🎵';
                }

                isPlaying = true;
                updatePlayButton();
                
                // Вызов Rust для запуска локального файла
                if (invoke) {
                    invoke('play_local_file', { path: currentTrackUrl })
                        .then(response => console.log("Rust:", response))
                        .catch(err => console.error("Ошибка запуска локального файла:", err));
                }
            });
        });
    }

    // ==========================================
    // 5. ИМИТАЦИЯ АКТИВНОЙ ЗАГРУЗКИ (Визуал)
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
    // 6. ТЕСТОВЫЙ ЗАПУСК (ОСТАВЛЯЕМ ДЛЯ ПРОВЕРКИ)
    // ==========================================
    // Этот блок имитирует ответ от Rust. Когда бэкенд будет готов,
    // ты сможешь вызывать эти функции из Rust напрямую (через events).
    window.addEventListener('load', () => {
        window.renderSearchResults([
            { title: "In the End", artist: "Linkin Park", duration: "3:36", cover_url: "https://upload.wikimedia.org/wikipedia/en/2/2a/Linkin_Park_-_In_the_End.jpg", stream_url: "test_url_1" },
            { title: "Numb", artist: "Linkin Park", duration: "3:05", cover_url: "", stream_url: "test_url_2" }
        ]);
        
        window.renderLibrary([
            { title: "In the End", artist: "Linkin Park", cover_url: "https://upload.wikimedia.org/wikipedia/en/2/2a/Linkin_Park_-_In_the_End.jpg", file_path: "C:/music/in_the_end.mp3" }
        ]);
    });
});