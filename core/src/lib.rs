//! A small desktop drawn into a slice of pixels.
//!
//! The host sends events and the time, and asks for a frame. [`Desk::frame`] draws what changed and
//! returns those rectangles. If nothing changed there are none, and the host has nothing to do.

#![forbid(unsafe_code)]

mod app;
mod board;
pub mod calc;
mod chart;
mod cost;
mod desk;
mod font;
mod notes;
mod paint;
mod rect;
pub mod shell;
mod storms;

pub use app::{Key, Touch};
pub use board::{Board, Other, Picture};
pub use desk::{Cursor, Desk, Mouse};
pub use font::Mask;
pub use paint::Order;
pub use rect::Rect;
