#![cfg_attr(not(debug_assertions), window_subsystem = "windows")]
#![expect(rustdoc::missing_crate_level_docs)]

use eframe::egui::{self, InnerResponse};
use log::info;

#[derive(Default)]
enum Tabs {
    #[default]
    Youtube,
    Twitter,
    Chan,
}

#[derive(Default)]
struct MyApp {
    url: String,
    save_path: Option<String>,
    show_confirmation_dialog: bool,
    allowed_to_close: bool,
    cancel_downloads: bool,
    tab: Tabs,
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

fn create_youtube_tab(app: &mut MyApp, ctx: &egui::Context) -> InnerResponse<()> {
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical(|ui| {
            ui.label("SOURCE URL");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut app.url);
                if ui.button("Paste").clicked() {}
            });
            ui.horizontal(|ui| {
                if ui.button("Download").clicked() {
                    info!("Download video")
                }
            });
        });
    })
}

fn create_twitter_tab(app: &mut MyApp, ctx: &egui::Context) -> InnerResponse<()> {
    egui::CentralPanel::default().show(ctx, |ui| {})
}

fn create_4chan_tab(app: &mut MyApp, ctx: &egui::Context) -> InnerResponse<()> {
    egui::CentralPanel::default().show(ctx, |ui| {})
}

fn get_tab(app: &mut MyApp, ctx: &egui::Context) -> InnerResponse<()> {
    match app.tab {
        Tabs::Youtube => create_youtube_tab(app, ctx),
        Tabs::Twitter => create_twitter_tab(app, ctx),
        Tabs::Chan => create_4chan_tab(app, ctx),
    }
}

impl eframe::App for MyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Youtube").clicked() {
                    self.tab = Tabs::Youtube;
                }

                if ui.button("Twitter").clicked() {
                    self.tab = Tabs::Twitter;
                }

                if ui.button("4Chan").clicked() {
                    self.tab = Tabs::Chan;
                }
            });
        });

        get_tab(self, ctx);

        if ctx.input(|i| i.viewport().close_requested()) {
            if self.allowed_to_close {
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.show_confirmation_dialog = true;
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
