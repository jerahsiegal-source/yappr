//! Platform-independent Yappr logic (ports of the Python modules named in each file's header).
pub mod cleanup;
pub mod calendar;
pub mod config;
pub mod difflib;
pub mod dsp;
pub mod google;
pub mod learn;
pub mod llm;
pub mod meeting_text;
pub mod net;
pub mod pyfmt;
pub mod pyre;
pub mod screen;
pub mod storage;
#[cfg(test)]
mod parity_tests;
#[cfg(test)]
mod migration_tests;
