//! The logic of the Pleasure Horizons Pack Creator, with no window in it: what a project is, where a pack's files go, what the game says it accepts, and the checks
//! that find what is wrong with a pack. The application (`src-tauri`) only carries these to the screen.

pub mod anim_split;
pub mod arm_fix;
pub mod armour;
pub mod model_fixes;
pub mod check;
pub mod convert;
pub mod diagnostics;
pub mod error;
pub mod explain;
pub mod fixes;
pub mod export;
pub mod fapcraft;
pub mod fs_ops;
pub mod gamelog;
pub mod history;
pub mod ignore;
pub mod import;
pub mod journal;
pub mod json_ast;
pub mod migrate;
pub mod modview;
pub mod layers;
pub mod layout;
pub mod marketplace;
pub mod oldpack;
pub mod pack_split;
pub mod paths;
pub mod pose;
pub mod project;
pub mod scene_settings;
pub mod scene_split;
pub mod recent;
pub mod reference;
pub mod scope;
pub mod review;
pub mod schema;
pub mod schema_pack;
pub mod skeleton_ids;
pub mod social;
#[cfg(test)]
mod test_pack;
pub mod strut_anim;
pub mod strut_model;
pub mod templates;

pub use error::{Error, Result};
