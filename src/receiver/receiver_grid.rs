use crate::{
    parameters::ConstantParam,
    receiver::cell::GridCell,
    sender::WLEDSender,
    ui::controls::monospace_text_edit,
    utils::{AppLogger, Severity},
};
use bevy::asset::RenderAssetUsages;
use nannou::prelude::*;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, EnumIter, Display, Default)]
pub enum LayoutMode {
    Row,
    #[default]
    Column,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, EnumIter, Display, Default)]
pub enum GridRenderMode {
    #[default]
    #[strum(to_string = "GPU Texture (Crisp)")]
    GpuTextureNearest,
    #[strum(to_string = "GPU Texture (Diffused LED)")]
    GpuTextureLinear,
    #[strum(to_string = "Discrete Cell Meshes")]
    DiscreteCells,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ReceiverGrid {
    #[serde(skip)]
    #[serde(default = "default_grid_rect")]
    pub main_rect: Rect,
    #[serde(skip)]
    pub cells: Vec<GridCell>,
    pub cols: u32,
    pub rows: u32,
    pub device: WLEDSender,
    #[serde(skip)]
    led_buffer: Vec<u8>,
    #[serde(skip)]
    cell_w: f32,
    #[serde(skip)]
    cell_h: f32,
    pub layout_mode: LayoutMode,
    #[serde(default)]
    pub render_mode: GridRenderMode,
    #[serde(default = "default_show_grid_lines")]
    pub show_grid_lines: bool,
    #[serde(skip)]
    #[serde(default = "default_edit_mode")]
    pub edit_mode: ConstantParam<bool>,
    #[serde(skip)]
    pub logger: AppLogger,
    #[serde(skip)]
    send_error_logged: bool,
    #[serde(skip)]
    gpu_texture: Option<Handle<Image>>,
    #[serde(skip)]
    pub is_dragging: bool,
}

fn default_grid_rect() -> Rect {
    Rect::from_x_y_w_h(0.0, 0.0, 400.0, 300.0)
}

fn default_show_grid_lines() -> bool {
    true
}

fn default_edit_mode() -> ConstantParam<bool> {
    ConstantParam::new(false, false, true, "Show grid", "show_grid")
}

impl ReceiverGrid {
    pub fn new(
        main_rect: Rect,
        cols: u32,
        rows: u32,
        layout_mode: LayoutMode,
        logger: AppLogger,
    ) -> Self {
        let cell_count = (rows * cols) as usize;
        let led_buffer = vec![0u8; cell_count * 3];
        let sender = WLEDSender::default();
        let mut grid = ReceiverGrid {
            main_rect,
            cells: Vec::new(),
            cols,
            rows,
            device: sender,
            led_buffer,
            cell_w: 0.0,
            cell_h: 0.0,
            layout_mode,
            render_mode: GridRenderMode::GpuTextureNearest,
            show_grid_lines: true,
            edit_mode: default_edit_mode(),
            logger,
            send_error_logged: false,
            gpu_texture: None,
            is_dragging: false,
        };

        grid.update_cells();
        grid
    }

    /// Initialize or update the Bevy GPU `Image` asset via `app.asset_server().add` and
    /// `app.modify_image` so the entire LED matrix can render in a single textured draw call.
    pub fn sync_gpu_texture(&mut self, app: &App) {
        if !self.edit_mode.value || self.render_mode == GridRenderMode::DiscreteCells {
            return;
        }

        let width = self.cols.max(1);
        let height = self.rows.max(1);
        let mut rgba = vec![0u8; (width * height * 4) as usize];

        for r in 0..height {
            let tex_y = height - 1 - r;
            for c in 0..width {
                let idx = self.get_cell_index(r, c);
                let [red, green, blue, _] = self
                    .cells
                    .get(idx)
                    .map(|cell| cell.get_send_color().to_u8_array())
                    .unwrap_or([0, 0, 0, 0]);
                let active = self.cells.get(idx).is_some_and(|cell| cell.is_active);
                let dst = ((tex_y * width + c) * 4) as usize;
                rgba[dst] = red;
                rgba[dst + 1] = green;
                rgba[dst + 2] = blue;
                rgba[dst + 3] = if active { 235 } else { 35 };
            }
        }

        let sampler = match self.render_mode {
            GridRenderMode::GpuTextureLinear => ImageSampler::linear(),
            _ => ImageSampler::nearest(),
        };

        if let Some(handle) = &self.gpu_texture {
            app.modify_image(handle, move |image| {
                if image.width() != width || image.height() != height {
                    image.resize(Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    });
                }
                image.sampler = sampler;
                image.data = Some(rgba);
            });
        } else {
            let mut image = Image::new(
                Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                rgba,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            );
            image.sampler = sampler;
            self.gpu_texture = Some(app.asset_server().add(image));
        }
    }

    pub fn update_cells(&mut self) {
        self.cells =
            ReceiverGrid::create_grid(&self.main_rect, self.rows, self.cols, self.layout_mode);

        if self.cols == 0 || self.rows == 0 {
            self.cell_w = 0.0;
            self.cell_h = 0.0;
        } else {
            self.cell_w = self.main_rect.w() / self.cols as f32;
            self.cell_h = self.main_rect.h() / self.rows as f32;
        }

        let buffer_len = self.cells.len() * 3;
        if self.led_buffer.len() != buffer_len {
            self.led_buffer.resize(buffer_len, 0);
        }
    }

    /// Returns the range of cells (col_min, col_max, row_min, row_max) that could intersect
    pub fn get_cell_range(
        &self,
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
    ) -> (u32, u32, u32, u32) {
        if self.cols == 0 || self.rows == 0 {
            return (0, 0, 0, 0);
        }

        let cell_w = self.cell_w;
        let cell_h = self.cell_h;
        if cell_w == 0.0 || cell_h == 0.0 {
            return (0, 0, 0, 0);
        }

        let min_col = ((left - self.main_rect.left()) / cell_w).floor().max(0.0) as u32;
        let max_col = ((right - self.main_rect.left()) / cell_w)
            .ceil()
            .min(self.cols as f32) as u32;
        let min_row = ((self.main_rect.top() - top) / cell_h).floor().max(0.0) as u32;
        let max_row = ((self.main_rect.top() - bottom) / cell_h)
            .ceil()
            .min(self.rows as f32) as u32;

        (
            min_col.min(self.cols - 1),
            max_col.min(self.cols - 1),
            min_row.min(self.rows - 1),
            max_row.min(self.rows - 1),
        )
    }

    /// This accounts for the current layout mode
    pub fn get_cell_index(&self, row: u32, col: u32) -> usize {
        match self.layout_mode {
            LayoutMode::Row => (row * self.cols + col) as usize,
            LayoutMode::Column => (col * self.rows + row) as usize,
        }
    }

    fn create_grid(
        dimension: &Rect,
        rows: u32,
        cols: u32,
        layout_mode: LayoutMode,
    ) -> Vec<GridCell> {
        let mut grid: Vec<GridCell> = Vec::with_capacity((rows * cols) as usize);
        if cols == 0 || rows == 0 {
            return grid;
        }

        let cell_w = dimension.w() / cols as f32;
        let cell_h = dimension.h() / rows as f32;
        let start_x = dimension.left() + cell_w / 2.0;
        let start_y = dimension.top() - cell_h / 2.0;

        match layout_mode {
            LayoutMode::Row => {
                let mut pos = 0;
                for r in 0..rows {
                    for c in 0..cols {
                        let x = start_x + c as f32 * cell_w;
                        let y = start_y - r as f32 * cell_h;
                        let cell_rect = Rect::from_x_y_w_h(x, y, cell_w, cell_h);
                        grid.push(GridCell::new_from_rect(cell_rect, pos));
                        pos += 1;
                    }
                }
            }
            LayoutMode::Column => {
                let mut pos = 0;
                for c in 0..cols {
                    for r in 0..rows {
                        let x = start_x + c as f32 * cell_w;
                        let y = start_y - r as f32 * cell_h;
                        let cell_rect = Rect::from_x_y_w_h(x, y, cell_w, cell_h);
                        grid.push(GridCell::new_from_rect(cell_rect, pos));
                        pos += 1;
                    }
                }
            }
        }

        grid
    }

    pub fn draw(&self, draw: &Draw) {
        if !self.edit_mode.value || self.cols == 0 || self.rows == 0 {
            return;
        }

        match (&self.render_mode, &self.gpu_texture) {
            (
                GridRenderMode::GpuTextureNearest | GridRenderMode::GpuTextureLinear,
                Some(texture_handle),
            ) => {
                draw.rect()
                    .xy(self.main_rect.xy())
                    .wh(self.main_rect.wh())
                    .color(WHITE)
                    .texture(texture_handle);
            }
            _ => {
                for cell in &self.cells {
                    if cell.is_active {
                        draw.rect()
                            .xy(cell.rect.xy())
                            .wh(cell.rect.wh())
                            .color(cell.get_display_color());
                    }
                }
            }
        }

        if self.show_grid_lines {
            let last_total_pos = (self.cols * self.rows).saturating_sub(1);
            let last_row_pos = (self.cols * self.rows).saturating_sub(self.rows);
            let last_col_pos = self.cols.saturating_sub(1);

            for cell in &self.cells {
                if cell.pos == 0
                    || cell.pos == last_total_pos
                    || cell.pos == last_row_pos
                    || cell.pos == last_col_pos
                {
                    draw.text(&cell.pos.to_string())
                        .xy(cell.rect.xy())
                        .color(WHITE)
                        .font_size(10);
                }
            }

            let left = self.main_rect.left();
            let right = self.main_rect.right();
            let top = self.main_rect.top();
            let bottom = self.main_rect.bottom();

            for c in 0..=self.cols {
                let x = left + c as f32 * self.cell_w;
                draw.line()
                    .start(pt2(x, top))
                    .end(pt2(x, bottom))
                    .stroke_weight(1.0)
                    .color(Color::srgba(1.0, 1.0, 1.0, 0.55));
            }

            for r in 0..=self.rows {
                let y = top - r as f32 * self.cell_h;
                draw.line()
                    .start(pt2(left, y))
                    .end(pt2(right, y))
                    .stroke_weight(1.0)
                    .color(Color::srgba(1.0, 1.0, 1.0, 0.55));
            }
        } else {
            // Draw outer border when grid lines are hidden
            draw.rect()
                .xy(self.main_rect.xy())
                .wh(self.main_rect.wh())
                .no_fill()
                .stroke_weight(1.5)
                .stroke_color(Color::srgba(1.0, 0.4, 0.0, 0.85));
        }
    }

    pub fn update_led_buffer_and_send(&mut self) {
        if self.device.establish_conn {
            let buffer_len = self.cells.len() * 3;
            if self.led_buffer.len() != buffer_len {
                self.led_buffer.resize(buffer_len, 0);
            }

            for (idx, cell) in self.cells.iter().enumerate() {
                let [r, g, b, _] = cell.get_send_color().to_u8_array();
                let base_idx = idx * 3;
                self.led_buffer[base_idx] = r;
                self.led_buffer[base_idx + 1] = g;
                self.led_buffer[base_idx + 2] = b;
            }

            match self.device.send_data(&self.led_buffer) {
                Ok(()) => self.send_error_logged = false,
                Err(e) => {
                    if !self.send_error_logged {
                        self.logger
                            .log(format!("Error sending DDP data: {e}"), Severity::Error);
                        self.send_error_logged = true;
                    }
                }
            }
        }
    }

    pub fn contains_point(&self, pt: Vec2) -> bool {
        self.main_rect.contains(pt)
    }

    pub fn move_to(&mut self, center: Vec2) {
        if self.edit_mode.value {
            self.main_rect = Rect::from_x_y_w_h(
                center.x,
                center.y,
                self.main_rect.w(),
                self.main_rect.h(),
            );
            self.update_cells();
        }
    }

    pub fn move_by(&mut self, offset: Vec2) {
        if self.edit_mode.value {
            let new_center = self.main_rect.xy() + offset;
            self.move_to(new_center);
        }
    }

    pub fn resize_by(&mut self, amount: Vec2) {
        if self.edit_mode.value {
            let new_size = (self.main_rect.wh() + amount).max(vec2(20.0, 20.0));
            self.main_rect = Rect::from_x_y_w_h(
                self.main_rect.x(),
                self.main_rect.y(),
                new_size.x,
                new_size.y,
            );
            self.update_cells();
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;

        if ui
            .add(monospace_text_edit(&mut self.device.name, "Device Name"))
            .changed()
        {
            changed = true;
        }

        ui.add_space(5.0);

        if ui
            .add(monospace_text_edit(&mut self.device.ip, "IP Address"))
            .changed()
        {
            changed = true;
        }

        ui.add_space(5.0);

        if ui
            .button(if self.device.establish_conn {
                "Disconnect"
            } else {
                "Connect"
            })
            .clicked()
        {
            self.send_error_logged = false;
            if self.device.establish_conn {
                self.device.close_connection();
                self.logger
                    .log("Disconnected from WLED device", Severity::Info);
            } else {
                match self.device.open_connection() {
                    Ok(()) => self.logger.log(
                        format!("Connected to WLED device at {}", self.device.ip),
                        Severity::Info,
                    ),
                    Err(e) => self.logger.log(format!("{e:#}"), Severity::Error),
                }
            }
            changed = true;
        }

        ui.separator();
        self.edit_mode.checkbox_ui(ui);
        ui.checkbox(&mut self.show_grid_lines, "Show Grid Lines & Indices");

        let mut dims_changed = false;
        ui.horizontal(|ui| {
            ui.label("Columns:");
            dims_changed |= ui.add(egui::Slider::new(&mut self.cols, 2..=128)).changed();
        });
        ui.horizontal(|ui| {
            ui.label("Rows:");
            dims_changed |= ui.add(egui::Slider::new(&mut self.rows, 2..=128)).changed();
        });

        ui.label("Bevy Grid Renderer:");
        egui::ComboBox::from_id_salt("grid_render_mode")
            .selected_text(self.render_mode.to_string())
            .show_ui(ui, |ui| {
                for mode in GridRenderMode::iter() {
                    changed |= ui
                        .selectable_value(&mut self.render_mode, mode, mode.to_string())
                        .changed();
                }
            });

        let mut layout_changed = false;
        ui.label("Layout Mode:");
        egui::ComboBox::from_id_salt("layout_mode")
            .selected_text(self.layout_mode.to_string())
            .show_ui(ui, |ui| {
                for option in LayoutMode::iter() {
                    layout_changed |= ui
                        .selectable_value(&mut self.layout_mode, option, option.to_string())
                        .changed();
                }
            });

        if layout_changed || dims_changed {
            self.update_cells();
            changed = true;
        }

        if self.edit_mode.value {
            ui.add_space(4.0);
            ui.small("Tip: Drag grid with mouse or use Arrow keys; scroll wheel or +/- to resize.");
        }

        changed
    }
}
