macro_rules! re {
    ($p:expr) => {{
        static R: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($p).unwrap());
        &*R
    }};
}
pub mod config;
pub mod storage;
pub mod vault;
pub use config::{Entry, Settings, Store};
pub use vault::Vault;
pub mod cleanup;
pub mod learn;
pub mod llm;
mod patterns;
pub mod screen;
