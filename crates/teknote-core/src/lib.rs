//! TekNote core. Offline by design: this crate has no network code at all.
pub mod conflict;
pub mod diagnose;
pub mod frontmatter;
pub mod import_md;
pub mod import_plum;
pub mod index;
pub mod markdown;
pub mod model;
pub mod query;
pub mod settings;
pub mod util;
pub mod vault;
pub mod watcher;

pub use vault::{Error, ListScope, Result, Vault};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
