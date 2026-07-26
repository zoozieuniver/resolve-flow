use crate::backup::{BackupManifest, TrashManager};
use crate::config::Config;
use crate::engine::{FFmpegEngine, Preset};
use crate::watcher::FolderWatcherService;
use eframe::egui;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(PartialEq)]
enum Tab {
    Watcher,
    Transcode,
    Settings,
    Trash,
}

pub struct ResolveFlowApp {
    config: Config,
    config_path: PathBuf,
    current_tab: Tab,

    // Watcher state
    is_watching: bool,
    log_messages: Arc<Mutex<Vec<String>>>,

    // Manual Transcode state
    input_file: String,
    output_file: String,
    selected_preset: String,
    is_converting: bool,
    status_message: String,

    // Trash state
    trash_items: Vec<BackupManifest>,
}

impl ResolveFlowApp {
    pub fn new(config: Config, config_path: PathBuf) -> Self {
        let trash_dir = Config::expand_path(&config.backup.trash_dir);
        let trash_items = TrashManager::new(trash_dir)
            .and_then(|t| t.list_backups())
            .unwrap_or_default();

        let mut app = Self {
            config,
            config_path,
            current_tab: Tab::Watcher,
            is_watching: false,
            log_messages: Arc::new(Mutex::new(vec!["App initialized.".to_string()])),
            input_file: String::new(),
            output_file: String::new(),
            selected_preset: "prores_422".to_string(),
            is_converting: false,
            status_message: String::new(),
            trash_items,
        };

        if app.config.general.autostart_watcher_daemon {
            app.start_watcher();
        }

        app
    }

    pub fn refresh_trash(&mut self) {
        let trash_dir = Config::expand_path(&self.config.backup.trash_dir);
        if let Ok(trash) = TrashManager::new(trash_dir) {
            if let Ok(items) = trash.list_backups() {
                self.trash_items = items;
            }
        }
    }

    pub fn start_watcher(&mut self) {
        if self.is_watching {
            return;
        }
        self.is_watching = true;
        let cfg = self.config.clone();
        let logs = self.log_messages.clone();
        tokio::spawn(async move {
            {
                let mut logs_guard = logs.lock().await;
                logs_guard.push("🟢 Пасивний демон моніторингу запущено в фоні.".to_string());
            }
            if let Ok(service) = FolderWatcherService::new(cfg) {
                let _ = service.run().await;
            }
        });
    }
}

impl eframe::App for ResolveFlowApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("header_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("🎬 resolve-flow");
                ui.separator();
                ui.selectable_value(&mut self.current_tab, Tab::Watcher, "📁 Моніторинг");
                ui.selectable_value(&mut self.current_tab, Tab::Transcode, "🎬 Конвертер");
                ui.selectable_value(&mut self.current_tab, Tab::Settings, "⚙️ Налаштування");
                ui.selectable_value(&mut self.current_tab, Tab::Trash, "🗑️ Смітник / Бекапи");
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            match self.current_tab {
                Tab::Watcher => self.show_watcher_tab(ui),
                Tab::Transcode => self.show_transcode_tab(ui),
                Tab::Settings => self.show_settings_tab(ui),
                Tab::Trash => self.show_trash_tab(ui),
            }
        });
    }
}

impl ResolveFlowApp {
    fn show_watcher_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Пасивний фоновий моніторинг");
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if self.is_watching {
                ui.label("Статус: 🟢 АКТИВНИЙ (стежить за папками)");
                if ui.button("⏹️ Зупинити моніторинг").clicked() {
                    self.is_watching = false;
                }
            } else {
                ui.label("Статус: 🔴 ЗУПИНЕНИЙ");
                if ui.button("▶️ Запустити фоновий демон").clicked() {
                    self.start_watcher();
                }
            }
        });

        ui.separator();
        ui.label(egui::RichText::new("Папки під моніторингом:").strong());
        ui.label(format!("• Ingest (Raw footage): {}", self.config.ingest.watch_dir));
        ui.label(format!("• Ingest Ready (DaVinci): {}", self.config.ingest.output_dir));
        ui.label(format!("• Export Masters (DaVinci): {}", self.config.export.watch_dir));
        ui.label(format!("• Export Web (Social): {}", self.config.export.output_dir));

        ui.add_space(10.0);
        ui.label(egui::RichText::new("Журнал подій:").strong());
        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Ok(logs) = self.log_messages.try_lock() {
                for msg in logs.iter().rev() {
                    ui.monospace(msg);
                }
            }
        });
    }

    fn show_transcode_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Ручна конвертація відео");
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            ui.label("Вхідний файл:");
            ui.text_edit_singleline(&mut self.input_file);
            if ui.button("📁 Огляд...").clicked() {
                if let Some(path) = rfd::FileDialog::new().pick_file() {
                    self.input_file = path.to_string_lossy().to_string();
                    if self.output_file.is_empty() {
                        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                        let parent = path.parent().unwrap_or_else(|| std::path::Path::new(""));
                        self.output_file = parent
                            .join(format!("{}_converted.mov", stem))
                            .to_string_lossy()
                            .to_string();
                    }
                }
            }
        });

        ui.horizontal(|ui| {
            ui.label("Вихідний файл:");
            ui.text_edit_singleline(&mut self.output_file);
            if ui.button("📁 Зберегти як...").clicked() {
                if let Some(path) = rfd::FileDialog::new().save_file() {
                    self.output_file = path.to_string_lossy().to_string();
                }
            }
        });

        ui.horizontal(|ui| {
            ui.label("Пресет конвертації:");
            egui::ComboBox::from_label("")
                .selected_text(&self.selected_preset)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.selected_preset, "prores_422".to_string(), "prores_422 (Apple ProRes 422)");
                    ui.selectable_value(&mut self.selected_preset, "dnxhr_hq".to_string(), "dnxhr_hq (Avid DNxHR HQ)");
                    ui.selectable_value(&mut self.selected_preset, "h264_pcm".to_string(), "h264_pcm (H.264 + PCM Audio)");
                    ui.selectable_value(&mut self.selected_preset, "web_h264".to_string(), "web_h264 (H.264 Web MP4)");
                    ui.selectable_value(&mut self.selected_preset, "web_h265".to_string(), "web_h265 (H.265 Web MP4)");
                });
        });

        ui.add_space(15.0);

        if self.is_converting {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Триває конвертація...");
            });
        } else {
            if ui.button("⚡ Конвертувати зараз").clicked() {
                if self.input_file.is_empty() || self.output_file.is_empty() {
                    self.status_message = "Помилка: оберіть вхідний та вихідний файл!".to_string();
                } else {
                    self.is_converting = true;
                    self.status_message = "Конвертацію розпочато...".to_string();

                    let input = PathBuf::from(&self.input_file);
                    let output = PathBuf::from(&self.output_file);
                    let preset_str = self.selected_preset.clone();
                    let ffmpeg_path = self.config.general.ffmpeg_path.clone();
                    let threads = self.config.general.ffmpeg_threads;

                    tokio::spawn(async move {
                        if let Ok(preset) = Preset::parse(&preset_str) {
                            let engine = FFmpegEngine::new(ffmpeg_path, threads);
                            let _ = engine.run_transcode(&input, &output, preset).await;
                        }
                    });
                }
            }
        }

        if !self.status_message.is_empty() {
            ui.label(&self.status_message);
        }
    }

    fn show_settings_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("Налаштування resolve-flow");
        ui.add_space(10.0);

        ui.group(|ui| {
            ui.label("📁 Папки Ingest (Вхідне медіа):");
            ui.horizontal(|ui| {
                ui.label("Вхідна папка:");
                ui.text_edit_singleline(&mut self.config.ingest.watch_dir);
            });
            ui.horizontal(|ui| {
                ui.label("Папка DaVinci:");
                ui.text_edit_singleline(&mut self.config.ingest.output_dir);
            });
        });

        ui.add_space(5.0);

        ui.group(|ui| {
            ui.label("📁 Папки Export (Рендери DaVinci):");
            ui.horizontal(|ui| {
                ui.label("Папка рендерів:");
                ui.text_edit_singleline(&mut self.config.export.watch_dir);
            });
            ui.horizontal(|ui| {
                ui.label("Папка для Web:");
                ui.text_edit_singleline(&mut self.config.export.output_dir);
            });
        });

        ui.add_space(5.0);

        ui.group(|ui| {
            ui.label("⚙️ Загальні налаштування:");
            ui.add(egui::Slider::new(&mut self.config.general.ffmpeg_threads, 1..=32).text("Потоки CPU FFmpeg"));
            ui.checkbox(&mut self.config.backup.delete_original_after_transcode, "Видаляти оригінали в Safe Trash");
            ui.checkbox(&mut self.config.general.enable_notifications, "Увімкнути системні сповіщення");
        });

        ui.add_space(15.0);

        if ui.button("💾 Зберегти конфігурацію").clicked() {
            if let Ok(toml_str) = toml::to_string_pretty(&self.config) {
                if let Ok(_) = std::fs::write(&self.config_path, toml_str) {
                    self.status_message = "✅ Конфігурацію збережено!".to_string();
                }
            }
        }
    }

    fn show_trash_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("🗑️ Safe Trash (Резервні копії оригіналів)");
        ui.add_space(5.0);

        ui.horizontal(|ui| {
            if ui.button("🔄 Оновити список").clicked() {
                self.refresh_trash();
            }
            if ui.button("🧹 Очистити весь смітник").clicked() {
                let trash_dir = Config::expand_path(&self.config.backup.trash_dir);
                if let Ok(trash) = TrashManager::new(trash_dir) {
                    let _ = trash.purge_trash();
                    self.refresh_trash();
                }
            }
        });

        ui.separator();

        if self.trash_items.is_empty() {
            ui.label("Смітник порожній.");
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut restore_id: Option<String> = None;
                for item in &self.trash_items {
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(format!("📄 {}", item.id));
                            ui.label(format!("({} MB)", item.file_size_bytes / (1024 * 1024)));
                            if ui.button("↩️ Відновити").clicked() {
                                restore_id = Some(item.id.clone());
                            }
                        });
                        ui.label(format!("Оригінальний шлях: {}", item.original_path.display()));
                    });
                }

                if let Some(id) = restore_id {
                    let trash_dir = Config::expand_path(&self.config.backup.trash_dir);
                    if let Ok(trash) = TrashManager::new(trash_dir) {
                        let _ = trash.restore_backup(&id);
                        self.refresh_trash();
                    }
                }
            });
        }
    }
}

pub fn run_gui(config: Config, config_path: PathBuf) -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 520.0])
            .with_title("resolve-flow — DaVinci Resolve Companion"),
        ..Default::default()
    };

    eframe::run_native(
        "resolve-flow",
        options,
        Box::new(|_cc| Box::new(ResolveFlowApp::new(config, config_path))),
    )
}
