#![cfg_attr(not(debug_assertions), window_subsystem = "windows")]
#![expect(rustdoc::missing_crate_level_docs)]

use eframe::egui;
use log::{error, info};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

#[derive(Default, PartialEq, Debug)]
enum Tabs {
    #[default]
    Youtube,
    Twitter,
    Chan,
}

impl Tabs {
    fn downloader_arg(&self) -> &'static str {
        match self {
            Self::Youtube => "youtube",
            Self::Twitter => "twitter",
            Self::Chan => "4chan",
        }
    }
}

#[derive(Default)]
struct MyApp {
    picked_path: Option<String>,
    url: String,
    show_confirmation_dialog: bool,
    allowed_to_close: bool,
    tab: Tabs,
    download_in_progress: bool,
    download_result_rx: Option<Receiver<Result<String, String>>>,
    status_message: Option<String>,
    status_is_error: bool,
}

impl MyApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self::default()
    }

    fn validate_download(&self) -> Result<(String, String, PathBuf), String> {
        let target = self.url.trim();
        if target.is_empty() {
            return Err(String::from("Target URL cannot be empty."));
        }

        let tab = self.tab.downloader_arg().to_owned();

        let target_dir = self
            .picked_path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| String::from("A download directory must be selected."))?;

        if target_dir.exists() && !target_dir.is_dir() {
            return Err(String::from(
                "The selected download path exists but is not a directory.",
            ));
        }

        Ok((tab, target.to_owned(), target_dir))
    }

    fn resolve_downloader_path() -> Result<PathBuf, String> {
        let executable_name = if cfg!(target_os = "windows") {
            "img_downloader.exe"
        } else {
            "img_downloader"
        };

        let mut candidates = Vec::new();

        if let Ok(current_dir) = std::env::current_dir() {
            candidates.push(current_dir.join("dist").join(executable_name));
        }

        let current_exe = std::env::current_exe()
            .map_err(|err| format!("Failed to determine application path: {err}"))?;

        for ancestor in current_exe.ancestors() {
            candidates.push(ancestor.join("dist").join(executable_name));
        }

        candidates
            .into_iter()
            .find(|candidate| candidate.is_file())
            .ok_or_else(|| {
                format!(
                    "Downloader executable not found. Expected '{executable_name}' inside a nearby dist directory."
                )
            })
    }

    fn paste_url_from_clipboard(&mut self) {
        match arboard::Clipboard::new() {
            Ok(mut clipboard) => match clipboard.get_text() {
                Ok(text) => {
                    self.url = text;
                }
                Err(err) => {
                    self.status_message = Some(format!("Failed to read clipboard text: {err}"));
                    self.status_is_error = true;
                }
            },
            Err(err) => {
                self.status_message = Some(format!("Failed to access clipboard: {err}"));
                self.status_is_error = true;
            }
        }
    }

    fn start_download(&mut self, ctx: &egui::Context) {
        let (tab, url, target_dir) = match self.validate_download() {
            Ok(request) => request,
            Err(message) => {
                self.status_message = Some(message);
                self.status_is_error = true;
                return;
            }
        };

        let downloader_path = match Self::resolve_downloader_path() {
            Ok(path) => path,
            Err(message) => {
                self.status_message = Some(message);
                self.status_is_error = true;
                return;
            }
        };

        let (tx, rx) = mpsc::channel();
        let repaint_ctx = ctx.clone();

        self.download_in_progress = true;
        self.download_result_rx = Some(rx);
        self.status_message = Some(String::from("Download started..."));
        self.status_is_error = false;

        thread::spawn(move || {
            let result = Command::new(&downloader_path)
                .arg(tab)
                .arg(url)
                .arg(&target_dir)
                .output()
                .map_err(|err| format!("Failed to execute downloader: {err}"))
                .and_then(|output| {
                    if output.status.success() {
                        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
                    } else {
                        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
                        if !stderr.is_empty() {
                            Err(format!("Downloader failed: {stderr}"))
                        } else if !stdout.is_empty() {
                            Err(format!("Downloader failed: {stdout}"))
                        } else {
                            Err(format!("Downloader failed with status {}.", output.status))
                        }
                    }
                });

            let _ = tx.send(result);
            repaint_ctx.request_repaint();
        });
    }

    fn poll_download_result(&mut self) {
        let Some(rx) = self.download_result_rx.as_ref() else {
            return;
        };

        match rx.try_recv() {
            Ok(result) => {
                self.download_result_rx = None;
                self.download_in_progress = false;

                match result {
                    Ok(message) => {
                        if message.is_empty() {
                            info!("Download completed successfully.");
                            self.status_message = Some(String::from("Download completed."));
                        } else {
                            info!("{message}");
                            self.status_message = Some(message);
                        }
                        self.status_is_error = false;
                    }
                    Err(message) => {
                        error!("{message}");
                        self.status_message = Some(message);
                        self.status_is_error = true;
                    }
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.download_result_rx = None;
                self.download_in_progress = false;
                self.status_message =
                    Some(String::from("Downloader thread disconnected unexpectedly."));
                self.status_is_error = true;
            }
        }
    }
}

fn main() -> eframe::Result {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([640.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Media Downloader",
        options,
        Box::new(|cc| Ok(Box::new(MyApp::new(cc)))),
    )
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_download_result();

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.label("Select link type");
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.tab, Tabs::Youtube, "Youtube");
                ui.radio_value(&mut self.tab, Tabs::Twitter, "Twitter");
                ui.radio_value(&mut self.tab, Tabs::Chan, "4Chan");
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.label("SOURCE URL");
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.url);
                    if ui.button("Paste").clicked() {
                        self.paste_url_from_clipboard();
                    }
                });

                ui.label("Download Directory");
                ui.horizontal(|ui| {
                    ui.label(self.picked_path.as_deref().unwrap_or("No path selected"));
                    if ui.button("Select folder…").clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                    {
                        self.picked_path = Some(path.display().to_string());
                    }
                });
                if let Some(message) = &self.status_message {
                    let color = if self.status_is_error {
                        egui::Color32::RED
                    } else {
                        egui::Color32::LIGHT_GREEN
                    };
                    ui.colored_label(color, message);
                }

                if ui
                    .add_enabled(!self.download_in_progress, egui::Button::new("Download"))
                    .clicked()
                {
                    info!("Download");
                    self.start_download(ctx);
                }
            });
        });

        if ctx.input(|i| i.viewport().close_requested())
            && !self.allowed_to_close
            && self.download_in_progress
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show_confirmation_dialog = true;
        }

        if self.show_confirmation_dialog {
            egui::Window::new("Do you want to cancel downloads?")
                .collapsible(false)
                .resizable(false)
                .show(&ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("No").clicked() {
                            self.show_confirmation_dialog = false;
                            self.allowed_to_close = false;
                        }

                        if ui.button("Yes").clicked() {
                            self.show_confirmation_dialog = false;
                            self.allowed_to_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
        }
    }
}
