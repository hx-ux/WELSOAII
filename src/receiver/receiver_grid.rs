use crate::{
    animator::ObjectShape,
    parameters::ConstantParam,
    receiver::cell::GridCell,
    sender::WLEDSender,
    ui::controls::monospace_text_edit,
    utils::{AppLogger, Severity},
};
use nannou::prelude::*;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use strum_macros::{Display, EnumIter};

const MIN_GRID_SIZE: f32 = 20.0;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, EnumIter, Display)]
pub enum LayoutMode {
    Row,
    Column,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, EnumIter, Display)]
pub enum FirstLedPosition {
    #[default]
    #[strum(to_string = "Top Left")]
    TopLeft,
    #[strum(to_string = "Top Right")]
    TopRight,
    #[strum(to_string = "Bottom Left")]
    BottomLeft,
    #[strum(to_string = "Bottom Right")]
    BottomRight,
}

impl FirstLedPosition {
    fn is_right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight)
    }

    fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomRight)
    }

    fn map_row(self, row: u32, rows: u32) -> u32 {
        if self.is_bottom() {
            rows.saturating_sub(1).saturating_sub(row)
        } else {
            row
        }
    }

    fn map_col(self, col: u32, cols: u32) -> u32 {
        if self.is_right() {
            cols.saturating_sub(1).saturating_sub(col)
        } else {
            col
        }
    }
}

fn default_edit_mode() -> ConstantParam<bool> {
    ConstantParam::new(false, false, true, "Show grid", "show_grid")
}

mod rect_serde {
    use super::MIN_GRID_SIZE;
    use nannou::prelude::Rect;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct RectRepr {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    }

    pub fn serialize<S>(rect: &Rect, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let repr = RectRepr {
            x: rect.x(),
            y: rect.y(),
            w: rect.w(),
            h: rect.h(),
        };
        repr.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Rect, D::Error>
    where
        D: Deserializer<'de>,
    {
        let repr = RectRepr::deserialize(deserializer)?;
        Ok(Rect::from_x_y_w_h(
            repr.x,
            repr.y,
            repr.w.max(MIN_GRID_SIZE),
            repr.h.max(MIN_GRID_SIZE),
        ))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct ReceiverGrid {
    #[serde(rename = "rect", with = "rect_serde")]
    main_rect: Rect,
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
    pub first_led: FirstLedPosition,
    #[serde(skip)]
    pub edit_mode: bool,
    #[serde(skip)]
    pub grid_visible: bool,
    #[serde(skip)]
    pub logger: AppLogger,
    #[serde(skip)]
    send_error_logged: bool,
}

impl ReceiverGrid {
    pub fn new(
        main_rect: Rect,
        cols: u32,
        rows: u32,
        layout_mode: LayoutMode,
        first_led: FirstLedPosition,
        logger: AppLogger,
    ) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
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
            first_led,
            edit_mode: false,
            grid_visible: false,
            logger,
            send_error_logged: false,
        };

        grid.update_cells();
        grid
    }

    /// Rebuilds runtime-only state after deserializing from disk.
    pub fn initialize(&mut self, logger: AppLogger) {
        self.logger = logger;
        self.cols = self.cols.clamp(1, 256);
        self.rows = self.rows.clamp(1, 256);
        self.main_rect = Rect::from_x_y_w_h(
            self.main_rect.x(),
            self.main_rect.y(),
            self.main_rect.w().max(MIN_GRID_SIZE),
            self.main_rect.h().max(MIN_GRID_SIZE),
        );
        self.edit_mode = false;
        self.send_error_logged = false;
        self.update_cells();
    }

    pub fn rect(&self) -> Rect {
        self.main_rect
    }

    pub fn display_name(&self, fallback_index: usize) -> String {
        let trimmed = self.device.name.trim();
        if trimmed.is_empty() {
            format!("Device {}", fallback_index + 1)
        } else {
            trimmed.to_string()
        }
    }

    pub fn update_cells(&mut self) {
        self.cells = ReceiverGrid::create_grid(
            &self.main_rect,
            self.rows,
            self.cols,
            self.layout_mode,
            self.first_led,
        );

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

    pub fn reset_cells(&mut self) {
        for cell in self.cells.iter_mut() {
            cell.reset();
        }
    }

    pub fn apply_object(&mut self, obj_shape: &ObjectShape, obj_color: Srgba) {
        if self.cols == 0 || self.rows == 0 || self.cells.is_empty() {
            return;
        }

        let (left, right, bottom, top) = shape_bounds(obj_shape);

        if right < self.main_rect.left()
            || left > self.main_rect.right()
            || top < self.main_rect.bottom()
            || bottom > self.main_rect.top()
        {
            return;
        }

        let (min_col, max_col, min_row, max_row) = self.get_cell_range(left, right, bottom, top);

        for row in min_row..=max_row {
            for col in min_col..=max_col {
                let idx = self.get_cell_index(row, col);
                if idx >= self.cells.len() {
                    continue;
                }

                let cell = &mut self.cells[idx];
                if cell.is_active {
                    continue;
                }

                if shape_intersects_rect(obj_shape, &cell.rect) {
                    cell.is_active = true;
                    cell.display_color = obj_color;
                }
            }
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

    /// Returns the LED/cell index for a spatial `(row, col)` where
    /// `row = 0` is the top row and `col = 0` is the left column.
    pub fn get_cell_index(&self, row: u32, col: u32) -> usize {
        if self.cols == 0 || self.rows == 0 {
            return 0;
        }
        let logical_row = self.first_led.map_row(row, self.rows);
        let logical_col = self.first_led.map_col(col, self.cols);
        match self.layout_mode {
            LayoutMode::Row => (logical_row * self.cols + logical_col) as usize,
            LayoutMode::Column => (logical_col * self.rows + logical_row) as usize,
        }
    }

    fn create_grid(
        dimension: &Rect,
        rows: u32,
        cols: u32,
        layout_mode: LayoutMode,
        first_led: FirstLedPosition,
    ) -> Vec<GridCell> {
        let mut grid: Vec<GridCell> = Vec::with_capacity((rows * cols) as usize);
        if cols == 0 || rows == 0 {
            return grid;
        }

        let cell_w = dimension.w() / cols as f32;
        let cell_h = dimension.h() / rows as f32;
        let start_x = dimension.left() + cell_w / 2.0;
        let start_y = dimension.top() - cell_h / 2.0;

        let mut push_cell = |logical_row: u32, logical_col: u32, pos: u32| {
            let spatial_row = first_led.map_row(logical_row, rows);
            let spatial_col = first_led.map_col(logical_col, cols);
            let x = start_x + spatial_col as f32 * cell_w;
            let y = start_y - spatial_row as f32 * cell_h;
            let cell_rect = Rect::from_x_y_w_h(x, y, cell_w, cell_h);
            grid.push(GridCell::new_from_rect(cell_rect, pos));
        };

        let mut pos = 0;
        match layout_mode {
            LayoutMode::Row => {
                for logical_row in 0..rows {
                    for logical_col in 0..cols {
                        push_cell(logical_row, logical_col, pos);
                        pos += 1;
                    }
                }
            }
            LayoutMode::Column => {
                for logical_col in 0..cols {
                    for logical_row in 0..rows {
                        push_cell(logical_row, logical_col, pos);
                        pos += 1;
                    }
                }
            }
        }

        grid
    }

    pub fn draw(&self, draw: &Draw, is_selected: bool) {
        if !self.edit_mode || self.cols == 0 || self.rows == 0 || !self.grid_visible {
            return;
        }

        let corner_indices = [
            self.get_cell_index(0, 0),
            self.get_cell_index(0, self.cols - 1),
            self.get_cell_index(self.rows - 1, 0),
            self.get_cell_index(self.rows - 1, self.cols - 1),
        ];

        for cell in &self.cells {
            if cell.is_active {
                draw.rect()
                    .xy(cell.rect.xy())
                    .wh(cell.rect.wh())
                    .color(cell.get_display_color());
            }

            if corner_indices.contains(&(cell.pos as usize)) {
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

        let line_color = if is_selected {
            Srgba::rgba_u8(255, 255, 255, 230)
        } else {
            Srgba::rgba_u8(255, 255, 255, 100)
        };

        for c in 0..=self.cols {
            let x = left + c as f32 * self.cell_w;
            draw.line()
                .start(pt2(x, top))
                .end(pt2(x, bottom))
                .stroke_weight(1.0)
                .color(line_color);
        }

        for r in 0..=self.rows {
            let y = top - r as f32 * self.cell_h;
            draw.line()
                .start(pt2(left, y))
                .end(pt2(right, y))
                .stroke_weight(1.0)
                .color(line_color);
        }

        if is_selected {
            let accent = Srgba::rgba_u8(255, 102, 0, 255);
            draw.rect()
                .xy(self.main_rect.xy())
                .wh(self.main_rect.wh())
                .no_fill()
                .stroke(accent)
                .stroke_weight(2.0);
        }

        if !self.device.name.trim().is_empty() {
            let label_color = if is_selected {
                Srgba::rgba_u8(255, 102, 0, 255)
            } else {
                Srgba::rgba_u8(200, 200, 200, 255)
            };
            draw.text(self.device.name.trim())
                .x_y(left + self.main_rect.w() * 0.5, top + 12.0)
                .color(label_color)
                .font_size(12);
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
                        self.logger.log(
                            format!("Error sending DDP data to '{}': {e}", self.device.name),
                            Severity::Error,
                        );
                        self.send_error_logged = true;
                    }
                }
            }
        }
    }

    pub fn connect(&mut self) {
        self.send_error_logged = false;
        match self.device.open_connection() {
            Ok(()) => self.logger.log(
                format!(
                    "Connected to WLED device '{}' at {}",
                    self.device.name, self.device.ip
                ),
                Severity::Info,
            ),
            Err(e) => self.logger.log(format!("{e:#}"), Severity::Error),
        }
    }

    pub fn disconnect(&mut self) {
        self.send_error_logged = false;
        if self.device.establish_conn {
            self.device.close_connection();
            self.logger.log(
                format!("Disconnected from WLED device '{}'", self.device.name),
                Severity::Info,
            );
        }
    }

    pub fn move_by(&mut self, offset: Vec2) -> bool {
        if self.edit_mode {
            let new_center = self.main_rect.xy() + offset;
            self.main_rect = Rect::from_x_y_w_h(
                new_center.x,
                new_center.y,
                self.main_rect.w(),
                self.main_rect.h(),
            );
            self.update_cells();
            true
        } else {
            false
        }
    }

    pub fn resize_by(&mut self, amount: Vec2) -> bool {
        if self.edit_mode {
            let new_size = (self.main_rect.wh() + amount).max(vec2(MIN_GRID_SIZE, MIN_GRID_SIZE));
            self.main_rect = Rect::from_x_y_w_h(
                self.main_rect.x(),
                self.main_rect.y(),
                new_size.x,
                new_size.y,
            );
            self.update_cells();
            true
        } else {
            false
        }
    }

    /// Renders controls for this grid. Returns `true` if any persisted setting changed.
    pub fn ui(&mut self, ui: &mut egui::Ui, id_salt: usize) -> bool {
        let mut config_changed = false;

        ui.horizontal(|ui| {
            ui.label("Name");
            if ui
                .add(monospace_text_edit(&mut self.device.name, "Device Name"))
                .changed()
            {
                config_changed = true;
            }
        });

        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label("IP");
            if ui
                .add(monospace_text_edit(&mut self.device.ip, "IP Address"))
                .changed()
            {
                config_changed = true;
            }
        });

        ui.add_space(4.0);

        if ui
            .button(if self.device.establish_conn {
                "Disconnect"
            } else {
                "Connect"
            })
            .clicked()
        {
            if self.device.establish_conn {
                self.disconnect();
            } else {
                self.connect();
            }
        }

        ui.add_space(4.0);

        ui.checkbox(&mut self.edit_mode, "Edit mode");

        if self.edit_mode {
            ui.label(
                egui::RichText::new("Arrows: move  |  +/-: resize")
                    .small()
                    .color(egui::Color32::from_gray(130)),
            );

            ui.add_space(6.0);

            let mut grid_changed = false;
            ui.horizontal(|ui| {
                ui.label("Cols");
                grid_changed |= ui
                    .add(egui::DragValue::new(&mut self.cols).range(1..=256))
                    .changed();
                ui.add_space(8.0);
                ui.label("Rows");
                grid_changed |= ui
                    .add(egui::DragValue::new(&mut self.rows).range(1..=256))
                    .changed();
            });

            ui.add_space(4.0);

            let mut x = self.main_rect.x();
            let mut y = self.main_rect.y();
            let mut w = self.main_rect.w();
            let mut h = self.main_rect.h();
            let mut rect_changed = false;

            ui.horizontal(|ui| {
                ui.label("X");
                rect_changed |= ui.add(egui::DragValue::new(&mut x).speed(1.0)).changed();
                ui.label("Y");
                rect_changed |= ui.add(egui::DragValue::new(&mut y).speed(1.0)).changed();
            });

            ui.horizontal(|ui| {
                ui.label("W");
                rect_changed |= ui
                    .add(
                        egui::DragValue::new(&mut w)
                            .speed(1.0)
                            .range(MIN_GRID_SIZE..=4000.0),
                    )
                    .changed();
                ui.label("H");
                rect_changed |= ui
                    .add(
                        egui::DragValue::new(&mut h)
                            .speed(1.0)
                            .range(MIN_GRID_SIZE..=4000.0),
                    )
                    .changed();
            });

            if rect_changed {
                self.main_rect =
                    Rect::from_x_y_w_h(x, y, w.max(MIN_GRID_SIZE), h.max(MIN_GRID_SIZE));
                grid_changed = true;
            }

            ui.add_space(4.0);

            let mut layout_changed = false;
            ui.horizontal(|ui| {
                ui.label("Layout");
                egui::ComboBox::from_id_salt(("layout_mode", id_salt))
                    .selected_text(self.layout_mode.to_string())
                    .show_ui(ui, |ui| {
                        for option in LayoutMode::iter() {
                            layout_changed |= ui
                                .selectable_value(&mut self.layout_mode, option, option.to_string())
                                .changed();
                        }
                    });
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label("First LED");
                egui::ComboBox::from_id_salt(("first_led", id_salt))
                    .selected_text(self.first_led.to_string())
                    .show_ui(ui, |ui| {
                        for option in FirstLedPosition::iter() {
                            layout_changed |= ui
                                .selectable_value(&mut self.first_led, option, option.to_string())
                                .changed();
                        }
                    });
            });

            if grid_changed || layout_changed {
                self.update_cells();
                config_changed = true;
            }
        }

        config_changed
    }
}

fn shape_bounds(shape: &ObjectShape) -> (f32, f32, f32, f32) {
    match shape {
        ObjectShape::Circle(pos, radius) => (
            pos.x - radius,
            pos.x + radius,
            pos.y - radius,
            pos.y + radius,
        ),
        ObjectShape::Rect(r) => (r.left(), r.right(), r.bottom(), r.top()),
        ObjectShape::RotatedRect {
            center,
            size,
            angle_rad,
        } => {
            let (sin_a, cos_a) = angle_rad.sin_cos();
            let hw = size.x * 0.5;
            let hh = size.y * 0.5;
            let aabb_hw = hw * cos_a.abs() + hh * sin_a.abs();
            let aabb_hh = hw * sin_a.abs() + hh * cos_a.abs();
            (
                center.x - aabb_hw,
                center.x + aabb_hw,
                center.y - aabb_hh,
                center.y + aabb_hh,
            )
        }
    }
}

fn shape_intersects_rect(shape: &ObjectShape, cell_rect: &Rect) -> bool {
    match shape {
        ObjectShape::Circle(pos, radius) => {
            let closest_x = pos.x.clamp(cell_rect.left(), cell_rect.right());
            let closest_y = pos.y.clamp(cell_rect.bottom(), cell_rect.top());
            ((pos.x - closest_x).powi(2) + (pos.y - closest_y).powi(2)) < (radius * radius)
        }
        ObjectShape::Rect(r) => {
            r.left() < cell_rect.right()
                && r.right() > cell_rect.left()
                && r.top() > cell_rect.bottom()
                && r.bottom() < cell_rect.top()
        }
        ObjectShape::RotatedRect {
            center,
            size,
            angle_rad,
        } => {
            let eu = size.x * 0.5;
            let ev = size.y * 0.5;
            if eu <= 0.0 || ev <= 0.0 {
                return false;
            }
            let ex = cell_rect.w() * 0.5;
            let ey = cell_rect.h() * 0.5;
            let (sin_a, cos_a) = angle_rad.sin_cos();
            let abs_c = cos_a.abs();
            let abs_s = sin_a.abs();
            let dx = center.x - cell_rect.x();
            let dy = center.y - cell_rect.y();

            dx.abs() < ex + eu * abs_c + ev * abs_s
                && dy.abs() < ey + eu * abs_s + ev * abs_c
                && (dx * cos_a + dy * sin_a).abs() < eu + ex * abs_c + ey * abs_s
                && (-dx * sin_a + dy * cos_a).abs() < ev + ex * abs_s + ey * abs_c
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_rect() -> Rect {
        // left = -200, right = 200 (w = 400), bottom = -150, top = 150 (h = 300)
        Rect::from_x_y_w_h(0.0, 0.0, 400.0, 300.0)
    }

    #[test]
    fn cell_index_matches_spatial_positions_for_all_corners_and_layouts() {
        let rows = 3;
        let cols = 4;
        let rect = test_rect();
        let cell_w = rect.w() / cols as f32;
        let cell_h = rect.h() / rows as f32;
        let start_x = rect.left() + cell_w / 2.0;
        let start_y = rect.top() - cell_h / 2.0;

        for layout in LayoutMode::iter() {
            for first_led in FirstLedPosition::iter() {
                let grid =
                    ReceiverGrid::new(rect, cols, rows, layout, first_led, AppLogger::default());
                assert_eq!(grid.cells.len(), (rows * cols) as usize);

                // Verify every spatial (row, col) maps to the exact cell at that position.
                for row in 0..rows {
                    for col in 0..cols {
                        let idx = grid.get_cell_index(row, col);
                        let cell = &grid.cells[idx];
                        assert_eq!(cell.pos, idx as u32);

                        let expected_x = start_x + col as f32 * cell_w;
                        let expected_y = start_y - row as f32 * cell_h;
                        assert!(
                            (cell.rect.x() - expected_x).abs() < 1e-4,
                            "layout={layout:?} first_led={first_led:?} row={row} col={col}: x mismatch"
                        );
                        assert!(
                            (cell.rect.y() - expected_y).abs() < 1e-4,
                            "layout={layout:?} first_led={first_led:?} row={row} col={col}: y mismatch"
                        );
                    }
                }

                // Verify LED 0 is at the requested corner.
                let (expected_row0, expected_col0) = match first_led {
                    FirstLedPosition::TopLeft => (0, 0),
                    FirstLedPosition::TopRight => (0, cols - 1),
                    FirstLedPosition::BottomLeft => (rows - 1, 0),
                    FirstLedPosition::BottomRight => (rows - 1, cols - 1),
                };
                assert_eq!(grid.get_cell_index(expected_row0, expected_col0), 0);

                // Verify LED 1 moves along the primary axis away from the starting corner.
                let (expected_row1, expected_col1) = match (layout, first_led) {
                    (LayoutMode::Row, FirstLedPosition::TopLeft) => (0, 1),
                    (LayoutMode::Row, FirstLedPosition::TopRight) => (0, cols - 2),
                    (LayoutMode::Row, FirstLedPosition::BottomLeft) => (rows - 1, 1),
                    (LayoutMode::Row, FirstLedPosition::BottomRight) => (rows - 1, cols - 2),
                    (LayoutMode::Column, FirstLedPosition::TopLeft) => (1, 0),
                    (LayoutMode::Column, FirstLedPosition::TopRight) => (1, cols - 1),
                    (LayoutMode::Column, FirstLedPosition::BottomLeft) => (rows - 2, 0),
                    (LayoutMode::Column, FirstLedPosition::BottomRight) => (rows - 2, cols - 1),
                };
                assert_eq!(grid.get_cell_index(expected_row1, expected_col1), 1);
            }
        }
    }

    #[test]
    fn apply_object_hits_expected_led_index_for_corner() {
        let rect = test_rect();
        let color = Srgba::rgba_u8(255, 0, 0, 255);
        // Center of bottom-right cell in a 4x3 grid (cell_w = 100, cell_h = 100): (150, -100)
        let bottom_right_circle = ObjectShape::Circle(pt2(150.0, -100.0), 10.0);

        let mut br_grid = ReceiverGrid::new(
            rect,
            4,
            3,
            LayoutMode::Row,
            FirstLedPosition::BottomRight,
            AppLogger::default(),
        );
        br_grid.apply_object(&bottom_right_circle, color);
        assert!(br_grid.cells[0].is_active);
        assert_eq!(br_grid.cells.iter().filter(|c| c.is_active).count(), 1);

        let mut tl_grid = ReceiverGrid::new(
            rect,
            4,
            3,
            LayoutMode::Row,
            FirstLedPosition::TopLeft,
            AppLogger::default(),
        );
        tl_grid.apply_object(&bottom_right_circle, color);
        assert!(tl_grid.cells[11].is_active);
        assert_eq!(tl_grid.cells.iter().filter(|c| c.is_active).count(), 1);
    }

    #[test]
    fn deserialization_defaults_first_led_to_top_left_and_roundtrips() {
        let legacy_json = r#"{
            "rect": { "x": 0.0, "y": 0.0, "w": 400.0, "h": 300.0 },
            "cols": 4,
            "rows": 3,
            "device": { "ip": "127.0.0.1", "name": "Legacy" },
            "layout_mode": "Row"
        }"#;

        let mut legacy: ReceiverGrid = serde_json::from_str(legacy_json).unwrap();
        legacy.initialize(AppLogger::default());
        assert_eq!(legacy.first_led, FirstLedPosition::TopLeft);
        assert_eq!(legacy.get_cell_index(0, 0), 0);

        legacy.first_led = FirstLedPosition::BottomLeft;
        let serialized = serde_json::to_string(&legacy).unwrap();
        let mut roundtripped: ReceiverGrid = serde_json::from_str(&serialized).unwrap();
        roundtripped.initialize(AppLogger::default());
        assert_eq!(roundtripped.first_led, FirstLedPosition::BottomLeft);
        assert_eq!(roundtripped.get_cell_index(2, 0), 0);
    }
}
