# 🎬 resolve-flow

**`resolve-flow`** — це легковагова, фонова пасивна утиліта на **Rust**, розроблена спеціально для оптимізації роботи з **DaVinci Resolve** (зокрема для Linux та безкоштовної версії DaVinci Resolve Free).

Вона працює за принципом пасивного демона (як HandBrake на фоні), автоматично готуючи відео для монтажу (Ingest) та перекодовуючи готові рендери DaVinci для публікації у веб (Export).

---

## 🚀 Основні Можливості

1. **Пасивний фоновий моніторинг (Low CPU/RAM)**:
   - Споживає всього ~10-15 МБ оперативної пам'яті у режимі очікування.
   - Використовує події файлової системи ОС (`inotify` на Linux, `kqueue` на macOS, `ReadDirectoryChangesW` на Windows) замість постійного опитування процесора.
2. **Автоматична підготовка файлів (Ingest Mode)**:
   - При появі нового файлу у папці входу програма перекодовує його у відеоформат, ідеально сумісний з DaVinci Resolve:
     - **Apple ProRes 422** (+ PCM 24-bit audio) — ідеальна швидкість монтажу та відсутності затримок.
     - **Avid DNxHR HQ/SQ** (+ PCM audio).
     - **H.264 + PCM Audio** — полегшений варіант.
   - Вирішує проблеми з відсутністю декодування H.264/AAC в безкоштовній версії DaVinci Resolve під Linux.
3. **Автоматична конвертація рендерів (Export Mode)**:
   - Стежить за папкою вигрузки DaVinci Resolve.
   - Як тільки DaVinci завершує рендер вашого проекту, `resolve-flow` перетворює майстер-файл у легкий **H.264/H.265 MP4 + AAC** для Telegram, Discord, YouTube тощо.
4. **Захищене видалення оригіналів (Trash & Backup)**:
   - Опція `delete_original_after_transcode = true` переміщує оригінальне відео в `.resolve-flow-trash/` з метаданими `.bak.json`.
   - Можливість легко відновити будь-який оригінал однією командою (`resolve-flow restore --query "name"`).
5. **Системні сповіщення**:
   - Надсилає стандартні сповіщення робочого столу про початок, завершення або помилки транскодування.
6. **Захист від неповних файлів**:
   - Очікує повного завершення копіювання чи рендеру файлу перед початком конвертації.

---

## ❄️ NixOS & Nix Flakes (Ідеально для NixOS)

Для **NixOS** проект повністю підтримує **Nix Flakes**. Бінарний файл обгортається (`makeWrapper`) з усіма необхідними бібліотеками (Wayland, OpenGL, FFmpeg, X11):

- **Швидкий запуск GUI без встановлення в систему**:
  ```bash
  nix run github:zoozieuniver/resolve-flow -- gui
  # або локально з папки проекту:
  nix run . -- gui
  ```

- **Встановлення в свій профіль (із появою в wofi)**:
  ```bash
  nix profile install .
  ```

- **Локальна збірка пакету**:
  ```bash
  nix build
  ./result/bin/resolve-flow gui
  ```

---

## 🛠️ Звичайне встановлення (Cargo / Linux)

### Вимоги:
- [Rust & Cargo](https://rustup.rs/) (версія 1.70+)
- [FFmpeg](https://ffmpeg.org/) у вашій системі.

### Кроки для збірки:
```bash
git clone https://github.com/user/resolve-flow.git
cd resolve-flow

# Збірка у вихідній динамічній або релізній версії
cargo build --release

# Виконуваний файл буде у:
./target/release/resolve-flow
```

---

## ⚙️ Конфігурація (`config.toml`)

Згенегруйте початковий конфіг командою:
```bash
./target/release/resolve-flow init-config
```

Приклад конфігурації:
```toml
[general]
ffmpeg_threads = 4
ffmpeg_path = "ffmpeg"
enable_notifications = true
log_level = "info"

[backup]
delete_original_after_transcode = true
trash_dir = "./.resolve-flow-trash"
auto_purge_days = 7

[ingest]
watch_dir = "~/Videos/Resolve/Ingest_Input"
output_dir = "~/Videos/Resolve/Ingest_Ready"
preset = "prores_422"
output_extension = "mov"

[export]
watch_dir = "~/Videos/Resolve/Export_Masters"
output_dir = "~/Videos/Resolve/Export_Web"
preset = "web_h264"
output_extension = "mp4"
```

---

## 💻 Використання (GUI та CLI)

### 🎨 Графічний інтерфейс (GUI):
Запустіть інтерактивний графічний інтерфейс командою:
```bash
./target/release/resolve-flow gui
```
**У GUI доступно 4 вкладки**:
- 📁 **Моніторинг**: Запуск/зупинка пасивного демона в 1 клік, відстеження статусів папок та логів.
- 🎬 **Конвертер**: Зручний вибір файлів через графічний діалог (`rfd`), вибір пресета та ручний запуск транскодування.
- ⚙️ **Налаштування**: Редагування шляхів папок, кількості потоків CPU (FFmpeg threads), вмикання/вимикання сповіщень та бекапів.
- 🗑️ **Смітник / Бекапи**: Список збережених оригіналів з можливістю відновлення в 1 клік або повного очищення.

### 💻 Командний рядок (CLI):
- **Запуск фонового демона (за замовчуванням)**:
  ```bash
  ./target/release/resolve-flow watch
  ```
- **Ручна конвертація одного файлу**:
  ```bash
  ./target/release/resolve-flow convert --input input.mp4 --output output.mov --preset prores_422
  ```
- **Переглянути закіплені оригінали в "смітнику"**:
  ```bash
  ./target/release/resolve-flow list-trash
  ```
- **Відновити оригінальний файл з резервної копії**:
  ```bash
  ./target/release/resolve-flow restore --query "my_video"
  ```
- **Очистити смітник бекапів**:
  ```bash
  ./target/release/resolve-flow purge-trash
  ```

---

## 🐧 Автозапуск у Linux (systemd User Service)

Створіть файл `~/.config/systemd/user/resolve-flow.service`:
```ini
[Unit]
Description=DaVinci Resolve Background Media Watcher & Transcoder
After=network.target

[Service]
ExecStart=/usr/local/bin/resolve-flow watch --config %h/.config/resolve-flow/config.toml
Restart=always
RestartSec=5

[Install]
WantedBy=default.target
```

Увімкніть та запустіть сервіс:
```bash
systemctl --user daemon-reload
systemctl --user enable --now resolve-flow
```

---

## 📜 Ліцензія

MIT License.
