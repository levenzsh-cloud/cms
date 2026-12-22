mod app;
pub mod cms;
pub mod ai;
pub mod full;
pub mod genplugin;
pub mod storage;
pub mod theme;
pub mod infra;
pub mod config;
mod console;
pub mod events;
pub mod http;
pub mod listeners;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod testing;

pub use app::{configure, create};
