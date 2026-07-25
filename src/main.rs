#![cfg_attr(not(debug_assertions), window_subsystem = "windows")]
#![expect(rustdoc::missing_crate_level_docs)]

use eframe::egui;
use log::{error, info};
use std::fmt;
use std::process::Command;

#[derive(Default, PartialEq, Debug)]
enum Tabs {
    #[default]
    Youtube,
    Twitter,
    Chan,
}

impl fmt::Display for Tabs {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

#[derive(Default)]
struct MyApp {
    picked_path: Option<String>,
    url: String,
    show_confirmation_dialog: bool,
    allowed_to_close: bool,
    tab: Tabs,
    download: bool,
}

impl MyApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self::default()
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
                        if let Ok(mut clipboard) = arboard::Clipboard::new() {
                            if let Ok(text) = clipboard.get_text() {
                                self.url = text;
                            }
                        }
                    }
                });

                ui.label("Donwload Directory");
                ui.horizontal(|ui| {
                    ui.label(self.picked_path.as_deref().unwrap_or("No path selected"));
                    if ui.button("Select folder…").clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                    {
                        self.picked_path = Some(path.display().to_string());
                    }
                });
                if ui.button("Download").clicked() {
                    info!("Download");
                    self.download = true;
                }
            });
        });

        if ctx.input(|i| i.viewport().close_requested()) {
            if self.allowed_to_close {
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.show_confirmation_dialog = true;
            }
        }

        if self.download {
            self.download = false;
            let output = Command::new("./dist/img_downloader")
                .arg(self.tab.to_string())
                .arg(&self.url)
                .arg(self.picked_path.clone().unwrap_or(String::from("test")))
                .output()
                .expect("Failed to execute downloader");

            if output.status.success() {
                info!("{}", String::from_utf8_lossy(&output.stdout));
            } else {
                error!("Failed");
            }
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
