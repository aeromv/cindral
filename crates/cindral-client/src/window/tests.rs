// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests of the window glue.

use super::redraw::*;
use crate::options::{self};

#[test]
fn the_frame_rate_stays_the_same_when_the_window_loses_the_focus() {
    assert_eq!(
        frame_cap(options::UNLIMITED_FPS, true),
        options::UNLIMITED_FPS
    );
    assert_eq!(frame_cap(144, true), 144);
    assert_eq!(
        frame_cap(options::UNLIMITED_FPS, false),
        options::UNLIMITED_FPS
    );
    assert_eq!(frame_cap(20, false), 20);
}
