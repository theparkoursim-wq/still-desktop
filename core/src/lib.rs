//! A small desktop drawn into a slice of pixels.
//!
//! The host sends events and the time, and asks for a frame. [`Desk::frame`] draws what changed and
//! returns those rectangles. If nothing changed there are none, and the host has nothing to do.

#![forbid(unsafe_code)]

mod app;
pub mod calc;
mod chart;
mod cost;
mod desk;
mod font;
mod notes;
mod paint;
mod rect;
mod storms;

pub use app::{Key, Touch};
pub use desk::{Cursor, Desk, Mouse};
pub use paint::Order;
pub use rect::Rect;
