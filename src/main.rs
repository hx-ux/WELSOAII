// External crate imports
use nannou::prelude::*;
use std::path::PathBuf;

// Module imports
mod animator;
mod bevy_fx;
mod color;
mod modulator;
mod parameters;
mod receiver;
mod scene;
mod sender;
mod timecode;
mod ui;
mod utils;

use crate::animator::Animator;
use crate::bevy_fx::{BevyFxSettings, BevySwarmShaderPlugin, SwarmShaderModel};
use crate::receiver::{LayoutMode, ReceiverGrid};
use crate::scene::SceneManager;
use crate::ui::performance_view::PerfStats;
use crate::utils::{AppLogger, AppMode, AppSettings, FileManager, Severity};

fn main() {
    nannou::app(model)
        .synchronous_pipeline_compilation(true)
        .add_plugin(BevySwarmShaderPlugin)
        .shader_model::<SwarmShaderModel>()
        .update(update)
        .exit(on_exit)
        .run();
}

struct Model {
    animator: Animator,
    bevy_fx: BevyFxSettings,
    scene_manager: SceneManager,
    window: Entity,
    global_settings: AppSettings,
    device_modal_open: bool,
    settings_modal_open: bool,
    bevy_fx_modal_open: bool,
    scene_modal_open: bool,
    performance_view: PerfStats,
    logger: AppLogger,
    log_modal_open: bool,
}

fn model(app: &App) -> Model {
    let logger = AppLogger::default();
    let mut global_settings = AppSettings::load_or_default(&logger);
    // Always start in Edit mode so the control panels are visible on launch
    global_settings.app_mode = AppMode::Edit;
    let bevy_fx = BevyFxSettings::default();

    app.set_update_rate(global_settings.framerate.value);

    let view_window_id = app
        .new_window()
        .title(AppSettings::APP_NAME)
        .size(
            global_settings.view_window_size.0,
            global_settings.view_window_size.1,
        )
        .view(view)
        .key_pressed(key_pressed)
        .mouse_pressed(mouse_pressed)
        .mouse_released(mouse_released)
        .mouse_moved(mouse_moved)
        .mouse_wheel(mouse_wheel)
        .resized(window_resized)
        .dropped_file(dropped_file)
        .primary()
        .build();

    logger.log(
        "Application started on Bevy 0.19 rendering backend (Nannou 0.20)",
        Severity::Info,
    );

    let win_rect = app.window_rect();

    let receiver_grid = ReceiverGrid::new(
        Rect::from_x_y_w_h(0.0, 0.0, 400.0, 300.0),
        20,
        20,
        LayoutMode::Column,
        logger.clone(),
    );

    let mut animator = Animator::new(&win_rect, receiver_grid, logger.clone());
    animator.init_all_layers(&win_rect);

    global_settings.runtime_dirty = true;

    Model {
        animator,
        bevy_fx,
        scene_manager: SceneManager::default(),
        window: view_window_id,
        global_settings,
        device_modal_open: false,
        settings_modal_open: false,
        bevy_fx_modal_open: false,
        scene_modal_open: false,
        performance_view: PerfStats::new(),
        logger,
        log_modal_open: false,
    }
}

fn update(app: &App, model: &mut Model) {
    let win_rect = app.window_rect();

    let now_secs = app.time() as f64;
    let delta_secs = app.time_delta();
    model
        .performance_view
        .on_new_frame(app, model.window, now_secs, delta_secs);

    let mut capture_screenshot = false;

    if model.global_settings.app_mode == AppMode::Edit {
        let ctx = app.egui_for_window(model.window);
        crate::ui::style_injector::apply_custom_style(
            &ctx,
            model.global_settings.control_windows_opacity.value,
            model.global_settings.fully_transparent,
        );

        let mut viewport_ui = egui::Ui::new(
            ctx.clone(),
            "viewport".into(),
            egui::UiBuilder::new()
                .layer_id(egui::LayerId::background())
                .max_rect(ctx.viewport_rect()),
        );

        egui::Panel::top("MENU").show_inside(&mut viewport_ui, |ui| {
            ui.horizontal(|ui| {
                egui::MenuBar::new().ui(ui, |ui| {
                    ui.menu_button("Settings", |ui| {
                        if ui.button("Device & WLED Grid").clicked() {
                            model.device_modal_open = true;
                            ui.close();
                        }
                        if ui.button("Bevy Engine & Post-FX").clicked() {
                            model.bevy_fx_modal_open = true;
                            ui.close();
                        }
                        if ui.button("Scene Presets").clicked() {
                            model.scene_manager.refresh_presets();
                            model.scene_modal_open = true;
                            ui.close();
                        }
                        if ui.button("Global Settings").clicked() {
                            model.settings_modal_open = true;
                            ui.close();
                        }
                        if ui.button("Log").clicked() {
                            model.log_modal_open = true;
                            ui.close();
                        }
                    });
                    if ui
                        .button("Bevy FX")
                        .on_hover_text("Configure Bevy HDR, Post-Process Bloom, Tonemapping & Trails")
                        .clicked()
                    {
                        model.bevy_fx_modal_open = !model.bevy_fx_modal_open;
                    }
                    if ui
                        .button("Scenes")
                        .on_hover_text("Save or Load Scene Presets")
                        .clicked()
                    {
                        model.scene_manager.refresh_presets();
                        model.scene_modal_open = !model.scene_modal_open;
                    }
                    if ui
                        .button("Screenshot")
                        .on_hover_text("Capture GPU Screenshot via Bevy Screenshot Observer (F12)")
                        .clicked()
                    {
                        capture_screenshot = true;
                    }
                    ui.separator();
                    model.animator.timecode.ui(ui);
                    ui.separator();
                    model.performance_view.ui(ui);
                });
            });
        });

        let window_width = model.global_settings.view_window_size.0 as f32;
        egui::Panel::left("control_panel")
            .resizable(true)
            .min_size(window_width * 0.2)
            .max_size(window_width)
            .default_size(window_width * 0.2)
            .show_animated_inside(&mut viewport_ui, true, |ui| {
                ui.add_space(1.0);
                model.animator.animator_layer_ui(ui, &win_rect);
                model.animator.animator_ui(ui);
            });

        egui::Panel::bottom("Modulators")
            .exact_size(200.0)
            .show_inside(&mut viewport_ui, |ui| {
                ui.add_space(1.0);
                ui.separator();
                ui.horizontal(|ui| {
                    model.animator.modulators_ui(ui);
                });
            });

        egui::Window::new("GLOBAL SETTINGS")
            .resizable(true)
            .default_open(true)
            .open(&mut model.settings_modal_open)
            .show(&ctx, |ui| {
                model.global_settings.ui(ui, &model.logger);
            });

        egui::Window::new("BEVY ENGINE & POST-FX")
            .resizable(true)
            .default_open(true)
            .open(&mut model.bevy_fx_modal_open)
            .show(&ctx, |ui| {
                model.bevy_fx.ui(ui, &model.animator.modulators);
            });

        egui::Window::new("SCENE PRESETS")
            .resizable(true)
            .default_open(true)
            .open(&mut model.scene_modal_open)
            .show(&ctx, |ui| {
                model.scene_manager.ui(
                    ui,
                    &win_rect,
                    &mut model.animator,
                    &mut model.bevy_fx,
                    &model.logger,
                );
            });

        egui::Window::new("DEVICE")
            .resizable(true)
            .default_open(true)
            .open(&mut model.device_modal_open)
            .show(&ctx, |ui| {
                model.animator.grid.ui(ui);
            });

        egui::Window::new("LOG")
            .resizable(true)
            .default_open(true)
            .open(&mut model.log_modal_open)
            .show(&ctx, |ui| {
                model.logger.ui(ui);
            });
    }

    if capture_screenshot {
        trigger_screenshot(app, model);
    }

    model.animator.update(&win_rect, delta_secs);
    model
        .bevy_fx
        .update_modulations(model.animator.timecode.get_beats(), &model.animator.modulators);
    model.bevy_fx.sync_to_ecs(app);
    model.global_settings.sync_to_bevy(app, model.window);
    model.animator.grid.sync_gpu_texture(app);
}

fn trigger_screenshot(app: &App, model: &Model) {
    match FileManager::next_screenshot_path() {
        Ok(path) => {
            app.window(model.window).save_screenshot(path.clone());
            model.logger.log(
                format!("Queued Bevy GPU screenshot: {:?}", path),
                Severity::Info,
            );
        }
        Err(e) => {
            model
                .logger
                .log(format!("Screenshot failed: {e:#}"), Severity::Error);
        }
    }
}

fn window_resized(_app: &App, model: &mut Model, dim: Vec2) {
    model.global_settings.view_window_size = (dim.x.max(1.0) as u32, dim.y.max(1.0) as u32);
    let win_rect = Rect::from_w_h(dim.x, dim.y);
    model.animator.set_all_dimensions(&win_rect);
}

fn dropped_file(app: &App, model: &mut Model, path: PathBuf) {
    let win_rect = app.window_rect();
    if path.extension().and_then(|s| s.to_str()) == Some("json") {
        if let Err(e) = model.scene_manager.load_preset_from_path(
            &path,
            &win_rect,
            &mut model.animator,
            &mut model.bevy_fx,
            &model.logger,
        ) {
            model
                .logger
                .log(format!("Dropped preset error: {e:#}"), Severity::Error);
        }
    } else {
        model.logger.log(
            format!("Ignored dropped file {:?} (expected .json preset)", path),
            Severity::Info,
        );
    }
}

fn mouse_pressed(app: &App, model: &mut Model, button: MouseButton) {
    if model.global_settings.app_mode == AppMode::Edit
        && app
            .egui_for_window(model.window)
            .is_pointer_over_egui()
    {
        return;
    }

    if button == MouseButton::Left
        && model.animator.grid.edit_mode.value
        && model.animator.grid.contains_point(app.mouse())
    {
        model.animator.grid.is_dragging = true;
    }
}

fn mouse_released(_app: &App, model: &mut Model, button: MouseButton) {
    if button == MouseButton::Left {
        model.animator.grid.is_dragging = false;
    }
}

fn mouse_moved(_app: &App, model: &mut Model, pos: Point2) {
    if model.animator.grid.is_dragging && model.animator.grid.edit_mode.value {
        model.animator.grid.move_to(pos);
    }
}

fn mouse_wheel(app: &App, model: &mut Model, wheel: MouseWheel) {
    if model.global_settings.app_mode == AppMode::Edit
        && app
            .egui_for_window(model.window)
            .is_pointer_over_egui()
    {
        return;
    }

    if model.animator.grid.edit_mode.value {
        let delta = wheel.y * 8.0;
        if delta.abs() > 0.01 {
            model.animator.grid.resize_by(vec2(delta, delta));
        }
    }
}

fn key_pressed(app: &App, model: &mut Model, key: KeyCode) {
    // Don't trigger shortcuts while the user is typing into an egui text field
    if model.global_settings.app_mode == AppMode::Edit
        && app
            .egui_for_window(model.window)
            .egui_wants_keyboard_input()
    {
        return;
    }

    match key {
        KeyCode::ArrowUp => {
            if model.animator.grid.edit_mode.value {
                model.animator.grid.move_by(vec2(0.0, 10.0));
            }
        }
        KeyCode::ArrowDown => {
            if model.animator.grid.edit_mode.value {
                model.animator.grid.move_by(vec2(0.0, -10.0));
            }
        }
        KeyCode::ArrowRight => {
            if model.animator.grid.edit_mode.value {
                model.animator.grid.move_by(vec2(10.0, 0.0));
            }
        }
        KeyCode::ArrowLeft => {
            if model.animator.grid.edit_mode.value {
                model.animator.grid.move_by(vec2(-10.0, 0.0));
            }
        }
        KeyCode::Equal | KeyCode::NumpadAdd => {
            if model.animator.grid.edit_mode.value {
                model.animator.grid.resize_by(vec2(10.0, 10.0));
            }
        }
        KeyCode::Minus | KeyCode::NumpadSubtract => {
            if model.animator.grid.edit_mode.value {
                model.animator.grid.resize_by(vec2(-10.0, -10.0));
            }
        }
        KeyCode::KeyP => model.global_settings.app_mode = AppMode::Presentation,
        KeyCode::KeyE => model.global_settings.app_mode = AppMode::Edit,
        KeyCode::KeyB => model.bevy_fx_modal_open = !model.bevy_fx_modal_open,
        KeyCode::F12 => trigger_screenshot(app, model),
        KeyCode::Space => {
            if model.animator.timecode.is_running {
                model.animator.timecode.stop();
            } else {
                model.animator.timecode.start();
            }
        }
        _ => (),
    }
}

fn view(app: &App, model: &Model) {
    let draw = app.draw();
    let win_rect = app.window_rect();

    model.bevy_fx.apply_background(&draw, &win_rect);

    model.animator.draw_animator(&draw);
    model.animator.draw_grid(&draw);
}

fn on_exit(_app: &App, mut model: Model) {
    model.animator.grid.device.close_connection();
}
