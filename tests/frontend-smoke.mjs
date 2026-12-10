import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (path) => readFileSync(join(root, path), 'utf8');

const html = read('src/index.html');
const js = read('src/script.js');
const lib = read('src-tauri/src/lib.rs');
const permissions = read('src-tauri/permissions/default.toml');
const capabilities = read('src-tauri/capabilities/default.json');

const failures = [];
const report = (message) => failures.push(message);

// 1. Все id, которые ищет JS, должны существовать в HTML.
const htmlIds = new Map();
for (const match of html.matchAll(/\bid="([^"]+)"/g)) {
    htmlIds.set(match[1], (htmlIds.get(match[1]) || 0) + 1);
}

const usedIds = new Set(
    [...js.matchAll(/getElementById\(\s*'([^']+)'\s*\)/g)].map((match) => match[1])
);

for (const id of usedIds) {
    if (!htmlIds.has(id)) report(`getElementById('${id}') — такого id нет в index.html`);
}
for (const [id, count] of htmlIds) {
    if (count > 1) report(`id="${id}" встречается в index.html ${count} раза`);
}

// 2. Команды invoke() должны быть зарегистрированы и разрешены.
const invoked = new Set(
    [...js.matchAll(/invoke\(\s*'([a-z0-9_]+)'/g)].map((match) => match[1])
);

const handlerBlock = lib.match(/generate_handler!\[([\s\S]*?)\]\)/)?.[1] || '';
const handlers = new Set(
    [...handlerBlock.matchAll(/([a-z_][a-z0-9_]*)/g)].map((match) => match[1])
);

for (const command of invoked) {
    const registered = handlers.has(command) || handlerBlock.includes(`::${command}`);
    if (!registered) report(`invoke('${command}') — команда не зарегистрирована в lib.rs`);

    const permissionId = `allow-${command.replaceAll('_', '-')}`;
    if (!permissions.includes(`identifier = "${permissionId}"`)) {
        report(`invoke('${command}') — нет permission ${permissionId}`);
    }
    if (!capabilities.includes(`"${permissionId}"`)) {
        report(`permission ${permissionId} не подключён в capabilities/default.json`);
    }

    const block = permissions
        .split('[[permission]]')
        .find((chunk) => chunk.includes(`identifier = "${permissionId}"`)) || '';
    if (!block.includes(`"${command}"`)) {
        report(`permission ${permissionId} не разрешает команду ${command}`);
    }
}

// 3. Inline-обработчики нарушают CSP.
const inlineHandlers = [
    ...html.matchAll(/\son[a-z]+=/gi),
    ...js.matchAll(/\son[a-z]+=/gi)
];
for (const match of inlineHandlers) {
    report(`inline-обработчик ${match[0].trim()} — CSP его заблокирует`);
}

if (failures.length > 0) {
    console.error(`Найдено проблем: ${failures.length}`);
    for (const failure of failures) console.error(` - ${failure}`);
    process.exit(1);
}

console.log(
    `OK: ${invoked.size} invoke-команд, ${usedIds.size} id из JS, ${htmlIds.size} id в HTML`
);
