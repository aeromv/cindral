// SPDX-License-Identifier: MIT OR Apache-2.0

//! The mouse look from the desktop cursor, for Raw Input off (Windows).
//!
//! The vanilla client does not read the device: LWJGL 2's `Mouse.getDX()`
//! is the way the Windows cursor went, with the pointer speed and "Enhance
//! pointer precision" of the system in it, and the cursor is put back in the
//! middle of the window. winit only reports the device, so the look reads the
//! cursor here, once a frame.
//!
//! The cursor is put back only once it has left the middle half of the
//! window. Every other read then loses no motion between reading it and
//! moving it.

/// The inside of the window on the desktop, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    /// The left and top edges.
    pub origin: (i32, i32),
    /// The width and height.
    pub size: (i32, i32),
}

impl Area {
    fn centre(self) -> (i32, i32) {
        (
            self.origin.0 + self.size.0 / 2,
            self.origin.1 + self.size.1 / 2,
        )
    }

    /// Whether `at` is in the middle half, on both axes.
    fn holds(self, at: (i32, i32)) -> bool {
        let centre = self.centre();
        (at.0 - centre.0).abs() <= self.size.0 / 4 && (at.1 - centre.1).abs() <= self.size.1 / 4
    }
}

/// The desktop cursor, as the look last saw it.
#[derive(Debug, Default)]
pub struct CursorMotion {
    /// Whether the look comes from the cursor instead of the device.
    active: bool,
    /// Where the cursor was at the last read.
    last: Option<(i32, i32)>,
    /// The area the cursor is kept in, once it is, and what the system made of
    /// it: the part of the window that is on the desktop.
    kept: Option<(Area, Area)>,
}

impl CursorMotion {
    /// The window took the mouse; `raw` is the Raw Input option. Only Windows
    /// has the cursor way.
    pub fn take(&mut self, raw: bool) {
        self.active = cfg!(windows) && !raw;
        self.last = None;
    }

    /// The window let the mouse go: the cursor may go anywhere again.
    pub fn release(&mut self) {
        self.active = false;
        self.last = None;
        if let Some((_, granted)) = self.kept.take() {
            desktop::free(granted);
        }
    }

    /// Whether the look comes from the cursor.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Forgets where the cursor was: the way it goes until the next read
    /// does not turn the look.
    pub fn forget(&mut self) {
        self.last = None;
    }

    /// The way the cursor went since the last read, in pixels to the right
    /// and downwards.
    pub fn read(&mut self, area: Area) -> (i32, i32) {
        if area.size.0 <= 0 || area.size.1 <= 0 {
            self.last = None;
            return (0, 0);
        }
        // Asked only when it is not yet: each `ClipCursor` sends a mouse message.
        let kept = self.kept.filter(|(wanted, _)| *wanted == area);
        if !kept.is_some_and(|(_, granted)| desktop::clip() == Some(granted)) {
            self.kept = desktop::keep(area).map(|granted| (area, granted));
        }
        let Some(at) = desktop::position() else {
            self.last = None;
            return (0, 0);
        };
        let (moved, put_back) = step(self.last, at, area);
        self.last = Some(at);
        if put_back {
            desktop::put(area.centre());
            // Where the cursor really is now, not where it was asked to be.
            self.last = desktop::position();
        }
        moved
    }
}

/// The motion from `last` to `at`, and whether the cursor goes back to the
/// middle. The first read of a grab only puts it there.
fn step(last: Option<(i32, i32)>, at: (i32, i32), area: Area) -> ((i32, i32), bool) {
    match last {
        None => ((0, 0), true),
        Some(last) => ((at.0 - last.0, at.1 - last.1), !area.holds(at)),
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod desktop {
    //! The cursor calls of Windows.

    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ClipCursor, GetClipCursor, GetCursorPos, SetCursorPos,
    };

    use super::Area;

    /// The part of the desktop the cursor may go to.
    pub(super) fn clip() -> Option<Area> {
        let mut now = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `now` is a valid RECT that outlives the call, which only
        // writes to it.
        (unsafe { GetClipCursor(&raw mut now) } != 0).then_some(Area {
            origin: (now.left, now.top),
            size: (now.right - now.left, now.bottom - now.top),
        })
    }

    pub(super) fn position() -> Option<(i32, i32)> {
        let mut at = POINT { x: 0, y: 0 };
        // SAFETY: `at` is a valid POINT that outlives the call, which only
        // writes to it.
        (unsafe { GetCursorPos(&raw mut at) } != 0).then_some((at.x, at.y))
    }

    pub(super) fn put(at: (i32, i32)) {
        // SAFETY: plain integers; a failure leaves the cursor where it is.
        let _ = unsafe { SetCursorPos(at.0, at.1) };
    }

    /// Keeps the cursor inside `area` and returns what the system made of it.
    pub(super) fn keep(area: Area) -> Option<Area> {
        let wanted = RECT {
            left: area.origin.0,
            top: area.origin.1,
            right: area.origin.0 + area.size.0,
            bottom: area.origin.1 + area.size.1,
        };
        // SAFETY: `wanted` is a valid RECT that outlives the call, which only
        // reads it.
        let _ = unsafe { ClipCursor(&raw const wanted) };
        clip()
    }

    /// Frees the cursor, unless another program keeps it somewhere else.
    pub(super) fn free(area: Area) {
        if clip() == Some(area) {
            // SAFETY: a null pointer is the documented way to free the cursor.
            let _ = unsafe { ClipCursor(std::ptr::null()) };
        }
    }
}

#[cfg(not(windows))]
mod desktop {
    //! No desktop cursor to read: [`super::CursorMotion::take`] never turns
    //! the cursor way on here.

    use super::Area;

    pub(super) fn position() -> Option<(i32, i32)> {
        None
    }

    pub(super) fn put(_at: (i32, i32)) {}

    pub(super) fn clip() -> Option<Area> {
        None
    }

    pub(super) fn keep(_area: Area) -> Option<Area> {
        None
    }

    pub(super) fn free(_area: Area) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area {
        origin: (100, 50),
        size: (800, 400),
    };

    #[test]
    fn the_first_read_only_puts_the_cursor_in_the_middle() {
        assert_eq!(step(None, (130, 60), AREA), ((0, 0), true));
        assert_eq!(AREA.centre(), (500, 250));
    }

    #[test]
    fn the_cursor_goes_back_only_from_outside_the_middle_half() {
        assert_eq!(step(Some((500, 250)), (507, 246), AREA), ((7, -4), false));
        assert_eq!(
            step(Some((690, 250)), (701, 250), AREA),
            ((11, 0), true),
            "the motion that leaves the middle still turns the look"
        );
        assert_eq!(step(Some((500, 150)), (500, 149), AREA), ((0, -1), true));
    }

    #[test]
    fn raw_input_leaves_the_cursor_alone() {
        let mut cursor = CursorMotion::default();
        cursor.take(true);
        assert!(!cursor.is_active());
        cursor.take(false);
        assert_eq!(cursor.is_active(), cfg!(windows));
        cursor.release();
        assert!(!cursor.is_active());
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "moves the real cursor for a moment"]
    fn the_real_cursor_turns_the_look_and_is_freed_again() {
        let mut cursor = CursorMotion::default();
        cursor.take(false);
        assert_eq!(cursor.read(AREA), (0, 0));
        assert_eq!(desktop::position(), Some((500, 250)));
        desktop::put((507, 246));
        assert_eq!(cursor.read(AREA), (7, -4));
        desktop::put((800, 246));
        assert_eq!(cursor.read(AREA), (293, 0));
        assert_eq!(desktop::position(), Some((500, 250)), "put back");
        assert_eq!(cursor.read(AREA), (0, 0), "putting it back is no motion");
        // Kept inside while the game has it, free afterwards.
        desktop::put((2, 2));
        assert_eq!(desktop::position(), Some((100, 50)));
        cursor.release();
        desktop::put((2, 2));
        assert_eq!(desktop::position(), Some((2, 2)));
        desktop::put((500, 250));
    }
}
