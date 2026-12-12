// SPDX-License-Identifier: GPL-3.0-or-later
//! Picture tools (Creator edition only).
//!
//! Replaces pictures inside the user's OWN game install with the user's OWN images, cropped or
//! padded to the size of the picture being replaced and converted to PNG. Nothing from the game
//! is copied into this program or its repository: sizes and file names are read from the user's
//! own folder at run time. Without the `pics` feature only a small stub is compiled.

#[cfg(feature = "pics")]
mod catalog;
#[cfg(feature = "pics")]
mod ops;
#[cfg(feature = "pics")]
mod pack;
#[cfg(feature = "pics")]
mod view;
#[cfg(feature = "pics")]
pub use view::{ui, PicsState};

#[cfg(not(feature = "pics"))]
mod stub;
#[cfg(not(feature = "pics"))]
pub use stub::{ui, PicsState};
