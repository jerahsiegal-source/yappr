pub mod speech_text;
pub use speech_text::*;
#[cfg(test)]
mod text_tests;
mod voice;
pub use voice::*;
pub const SR: usize = 24000;
pub const SPEED_MIN: f32 = 0.8;
pub const SPEED_MAX: f32 = 2.;
pub fn clamp_speed(v: f32) -> f32 {
    (v.clamp(SPEED_MIN, SPEED_MAX) * 100.).round() / 100.
}
mod output;
mod reader;
pub use reader::*;
#[cfg(test)]
mod reader_tests;
mod wasapi;
