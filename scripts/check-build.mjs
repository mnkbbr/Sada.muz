import { readFileSync, statSync, existsSync, openSync, readSync, closeSync } from 'node:fs';
import { join } from 'node:path';

const root = process.cwd();
const failures = [];

function read(path) {
    return readFileSync(join(root, path), 'utf8');
}

function versionFrom(path, regex) {
    const match = read(path).match(regex);
    return match?.[1] || '';
}

const versions = {
    package: JSON.parse(read('package.json')).version,
    cargo: versionFrom('src-tauri/Cargo.toml', /^version\s*=\s*"([^"]+)"/m),
    tauri: JSON.parse(read('src-tauri/tauri.conf.json')).version
};

for (const [name, version] of Object.entries(versions)) {
    if (version !== versions.package) {
        failures.push(`${name}: версия ${version}, ожидается ${versions.package}`);
    }
}

for (const name of ['ffmpeg', 'yt-dlp']) {
    const path = join(root, 'src-tauri', 'binaries', `${name}-x86_64-pc-windows-msvc.exe`);
    if (!existsSync(path)) {
        failures.push(`${name}: нет ${path}`);
        continue;
    }
    const size = statSync(path).size;
    if (size < 1024 * 1024) {
        failures.push(`${name}: файл ${size} байт — это Git LFS pointer, а не бинарник`);
        continue;
    }
    if (name === 'ffmpeg') {
        const fd = openSync(path, 'r');
        const header = Buffer.alloc(2);
        readSync(fd, header, 0, 2, 0);
        closeSync(fd);
        if (header.toString('ascii') !== 'MZ') failures.push('ffmpeg: файл не является Windows exe');
    }
}

if (!existsSync(join(root, 'src-tauri', 'icons', 'icon.ico'))) {
    failures.push('нет src-tauri/icons/icon.ico');
}

if (failures.length > 0) {
    console.error('Проверка перед сборкой не пройдена:');
    for (const failure of failures) console.error(` - ${failure}`);
    process.exit(1);
}

console.log(`Проверка перед сборкой пройдена: версия ${versions.package}, бинарники на месте.`);
