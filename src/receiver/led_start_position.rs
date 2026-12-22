use serde::{Deserialize, Serialize};
use strum_macros::{Display, EnumIter};

#[derive(Serialize, Deserialize, Clone, Default, Display, Copy, EnumIter, PartialEq)]
pub enum LedStartPosition {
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

impl LedStartPosition {
    pub fn is_right(self) -> bool {
        matches!(self, Self::TopRight | Self::BottomRight)
    }

    pub fn is_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomRight)
    }

    pub fn map_row(self, row: u32, rows: u32) -> u32 {
        if self.is_bottom() {
            rows.saturating_sub(1).saturating_sub(row)
        } else {
            row
        }
    }

    pub fn map_col(self, col: u32, cols: u32) -> u32 {
        if self.is_right() {
            cols.saturating_sub(1).saturating_sub(col)
        } else {
            col
        }
    }
}
