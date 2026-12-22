use serde::{Deserialize, Serialize};
use strum_macros::{Display, EnumIter};

#[derive(Serialize, Deserialize, Clone, Copy, Display, EnumIter, PartialEq)]
pub enum LayoutMode {
    Row,
    Column,
}
