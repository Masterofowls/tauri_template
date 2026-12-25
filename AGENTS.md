# Для агентов

- Всё, что отличает один продукт от другого, лежит в `app.toml`, `frontend/` и папке backend. Меняйте `desktop/` только ради функций, нужных любому продукту.
- `app.toml` читают двое: `scripts/config.mjs` проверяет его и собирает настройки Tauri, `desktop/src/config.rs` берёт нужное программе. Новую настройку добавьте в оба места и в сам файл с пояснением.
- Запускайте Tauri и Cargo через `npm run …` или `node scripts/app.mjs <dev|build|tauri|cargo> [--app папка]`. Прямой `tauri build` не увидит `app.toml`.
- Новая команда Rust: функция в `commands.rs`, список в `lib.rs`, `COMMANDS` в `build.rs`, право в `desktop/capabilities/`, метод в `inject/native.js` и тип в `ui/src/desktop.ts`.
- Новый плагин: функция Cargo, строка в `plugins.rs`, права в `FEATURES` из `scripts/config.mjs`, таблица в README.
- Страница в `frontend/` собирается с Preact, компоненты в `ui/` проверяются с React. Не используйте то, чего нет в `preact/compat`.
- У пунктов меню Tauri одно пространство имён на всю программу: трей ставит `action:`, страница `page:`.
- `inject/native.js` выполняется на любой странице, поэтому в нём нет зависимостей и сборки.
- На Windows окно нельзя создавать в обработчике события, а `set_cookie` нельзя вызывать из главного потока: программа зависнет. Используйте отдельный поток, как в `window::open_later`.
- Цвета и размеры берите из `ui/src/styles/tokens.css`. Контраст пар проверяет `tokens.test.ts`.
- Тексты лежат в `frontend/src/locales`, `desktop/locales` и `desktop/loading/loading.js`. Меняйте `en` и `ru` вместе.
- Ключ подписи обновлений не должен попадать в проект.
- Перед сдачей: `npm run check`.
