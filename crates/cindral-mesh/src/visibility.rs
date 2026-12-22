// SPDX-License-Identifier: MIT OR Apache-2.0

//! Which faces of a 16³ section see each other (F2-3d, ADR-0062).
//!
//! Two faces are *connected* when a path of non-opaque cells joins a cell on one
//! to a cell on the other. The renderer walks these connections from the camera
//! section to find the sections that can be seen at all (the behaviour of the
//! vanilla 1.8 `VisGraph`/`SetVisibility`; this code is original).
//!
//! Faces are numbered like [`Face`](crate::Face): west, east, down, up, north,
//! south, so the opposite of face `f` is `f ^ 1`.

use cindral_world::ChunkPos;

use crate::{BlockEntityKind, BlockSource};

/// Cells per section side.
const SIDE: usize = 16;
/// Cells in a section.
const CELLS: usize = SIDE * SIDE * SIDE;
/// All six faces.
const ALL_FACES: u8 = 0b11_1111;

/// For each face, the set of faces it is connected to (a bit per face).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Connectivity([u8; 6]);

impl Connectivity {
    /// Every face sees every other: an empty section.
    pub const OPEN: Self = Self([ALL_FACES; 6]);
    /// No face sees any other: a section filled with opaque blocks.
    pub const CLOSED: Self = Self([0; 6]);

    /// Whether `from` and `to` (face numbers `0..6`) are connected.
    #[must_use]
    pub fn connects(self, from: usize, to: usize) -> bool {
        self.0[from] >> to & 1 != 0
    }

    /// The faces connected to face `from` (`0..6`), a bit per face: where a
    /// view entering by `from` can leave.
    #[must_use]
    pub fn exits(self, from: usize) -> u8 {
        self.0[from]
    }

    /// The connectivity whose face `f` is connected to the faces of
    /// `exits[f]` (a bit per face). Meant for tests and benchmarks; meshing
    /// uses [`Connectivity::of_section`].
    #[must_use]
    pub const fn from_exits(exits: [u8; 6]) -> Self {
        Self(exits)
    }

    /// The connectivity of section `section` (`0..16`) of column `pos`.
    ///
    /// Opaque cells are those of [`BlockState::is_opaque`](cindral_world::BlockState::is_opaque):
    /// everything else, including water and glass, lets the view through.
    #[must_use]
    pub fn of_section<S: BlockSource + ?Sized>(source: &S, pos: ChunkPos, section: usize) -> Self {
        if source.section_is_empty(pos, section) {
            return Self::OPEN;
        }
        Self::of_cells(&OpaqueCells::of_section(source, pos, section))
    }

    /// The connectivity of a section whose opaque cells are already read.
    pub(crate) fn of_cells(cells: &OpaqueCells) -> Self {
        if cells.all_opaque() {
            return Self::CLOSED;
        }
        let mut blocked = [false; CELLS];
        for y in 0..SIDE {
            for z in 0..SIDE {
                let row = cells.rows[y + 1][z + 1] >> 1;
                for x in 0..SIDE {
                    blocked[cell(x, y, z)] = row >> x & 1 != 0;
                }
            }
        }
        Self::from_blocked(&mut blocked)
    }

    /// Flood fills the open cells of `blocked` (`true` = opaque; the array is
    /// used as the visited set and left filled).
    fn from_blocked(blocked: &mut [bool; CELLS]) -> Self {
        let mut reach = [0_u8; 6];
        let mut stack = Vec::with_capacity(256);
        for start in 0..CELLS {
            if blocked[start] {
                continue;
            }
            let mut touched = 0_u8;
            blocked[start] = true;
            stack.push(start as u16);
            while let Some(index) = stack.pop() {
                let index = usize::from(index);
                let (x, y, z) = (index & 15, index >> 8, index >> 4 & 15);
                touched |= face_bits(x, y, z);
                for (dx, dy, dz) in NEIGHBOURS {
                    let (nx, ny, nz) = (
                        x.wrapping_add_signed(dx),
                        y.wrapping_add_signed(dy),
                        z.wrapping_add_signed(dz),
                    );
                    if nx < SIDE && ny < SIDE && nz < SIDE && !blocked[cell(nx, ny, nz)] {
                        blocked[cell(nx, ny, nz)] = true;
                        stack.push(cell(nx, ny, nz) as u16);
                    }
                }
            }
            for (face, faces) in reach.iter_mut().enumerate() {
                if touched >> face & 1 != 0 {
                    *faces |= touched;
                }
            }
        }
        Self(reach)
    }
}

/// The opaque cells of a section and of the cells that touch its faces, a bit
/// per cell: read once, then used to find the buried blocks and the
/// [`Connectivity`].
pub(crate) struct OpaqueCells {
    /// `rows[y + 1][z + 1]` holds the cells of a row, cell `x` in bit `x + 1`.
    rows: [[u32; SIDE + 2]; SIDE + 2],
    /// Whether a cell of the section is an opaque block entity (the mob
    /// spawner), which is never buried: the renderer needs to hear of it.
    block_entities: [[u32; SIDE]; SIDE],
}

/// The bits of the 16 cells of a row that belong to the section.
const ROW: u32 = 0xFFFF << 1;

impl OpaqueCells {
    /// Reads section `section` (`0..16`) of column `pos` and its border.
    pub(crate) fn of_section<S: BlockSource + ?Sized>(
        source: &S,
        pos: ChunkPos,
        section: usize,
    ) -> Self {
        let (base_x, base_y, base_z) = (pos.x * 16, section as i32 * 16, pos.z * 16);
        let side = SIDE as i32;
        let mut rows = [[0_u32; SIDE + 2]; SIDE + 2];
        let mut block_entities = [[0_u32; SIDE]; SIDE];
        for (y, layer) in (-1..).zip(&mut rows) {
            for (z, row) in (-1..).zip(layer) {
                let (inside_y, inside_z) = ((0..side).contains(&y), (0..side).contains(&z));
                // The edges and corners of the border touch no cell's face.
                let cells = match (inside_y, inside_z) {
                    (true, true) => -1..side + 1,
                    (false, false) => continue,
                    _ => 0..side,
                };
                for x in cells {
                    let state = source.block(base_x + x, base_y + y, base_z + z);
                    if !state.is_opaque() {
                        continue;
                    }
                    *row |= 1 << (x + 1);
                    if inside_y && inside_z && BlockEntityKind::of(state).is_some() {
                        block_entities[y as usize][z as usize] |= 1 << (x + 1);
                    }
                }
            }
        }
        Self {
            rows,
            block_entities,
        }
    }

    /// The cells of row `(y, z)` (`0..16` each) that are opaque and have an
    /// opaque neighbour on all six sides, cell `x` in bit `x`: none of their
    /// faces can be seen.
    pub(crate) fn buried(&self, y: usize, z: usize) -> u32 {
        let rows = &self.rows;
        let kept = self.block_entities[y][z];
        let (y, z) = (y + 1, z + 1);
        let row = rows[y][z];
        let around = rows[y - 1][z] & rows[y + 1][z] & rows[y][z - 1] & rows[y][z + 1];
        (row & row << 1 & row >> 1 & around & !kept & ROW) >> 1
    }

    /// Whether every cell of the section itself is opaque.
    fn all_opaque(&self) -> bool {
        self.rows[1..=SIDE]
            .iter()
            .all(|layer| layer[1..=SIDE].iter().all(|row| row & ROW == ROW))
    }
}

const NEIGHBOURS: [(isize, isize, isize); 6] = [
    (-1, 0, 0),
    (1, 0, 0),
    (0, -1, 0),
    (0, 1, 0),
    (0, 0, -1),
    (0, 0, 1),
];

/// The index of a cell: `y * 256 + z * 16 + x`.
const fn cell(x: usize, y: usize, z: usize) -> usize {
    y << 8 | z << 4 | x
}

/// The faces of the section a cell lies on.
fn face_bits(x: usize, y: usize, z: usize) -> u8 {
    let edge = |value: usize, low: u8, high: u8| {
        (if value == 0 { low } else { 0 }) | (if value == SIDE - 1 { high } else { 0 })
    };
    edge(x, 1 << 0, 1 << 1) | edge(y, 1 << 2, 1 << 3) | edge(z, 1 << 4, 1 << 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_grid() -> Box<[bool; CELLS]> {
        Box::new([false; CELLS])
    }

    fn wall_x(blocked: &mut [bool; CELLS], x: usize) {
        for y in 0..SIDE {
            for z in 0..SIDE {
                blocked[cell(x, y, z)] = true;
            }
        }
    }

    #[test]
    fn an_empty_section_connects_every_pair() {
        assert_eq!(
            Connectivity::from_blocked(&mut open_grid()),
            Connectivity::OPEN
        );
    }

    #[test]
    fn a_full_section_connects_nothing() {
        assert_eq!(
            Connectivity::from_blocked(&mut Box::new([true; CELLS])),
            Connectivity::CLOSED
        );
    }

    #[test]
    fn only_a_block_shut_in_on_all_sides_is_buried() {
        use cindral_world::{BlockState, ChunkColumn};
        use std::sync::Arc;

        let stone = BlockState::new(1, 0);
        let pos = ChunkPos::new(0, 0);
        let mut column = ChunkColumn::new(pos);
        for y in 0..20 {
            for z in 0..16 {
                for x in 0..16 {
                    column.set_block(x, y, z, stone);
                }
            }
        }
        column.set_block(5, 5, 5, BlockState::AIR);
        let source = crate::ChunkSnapshot::from_columns(pos, [Arc::new(column)]);
        let cells = OpaqueCells::of_section(&source, pos, 0);
        let buried = |x: usize, y: usize, z: usize| cells.buried(y, z) >> x & 1 != 0;
        assert!(buried(8, 8, 8) && buried(1, 1, 1));
        assert!(buried(8, 15, 8), "the section above covers it");
        assert!(!buried(5, 5, 5), "air");
        for (x, y, z) in [
            (4, 5, 5),
            (6, 5, 5),
            (5, 4, 5),
            (5, 6, 5),
            (5, 5, 4),
            (5, 5, 6),
        ] {
            assert!(!buried(x, y, z), "faces the hole");
        }
        // No column stands next to this one, and nothing lies under it.
        assert!(!buried(0, 8, 8) && !buried(15, 8, 8));
        assert!(!buried(8, 8, 0) && !buried(8, 8, 15) && !buried(8, 0, 8));
        let above = OpaqueCells::of_section(&source, pos, 1);
        assert!(
            above.buried(0, 8) >> 8 & 1 != 0,
            "the section below holds it"
        );
        assert_eq!(above.buried(3, 8), 0, "the top is open");
    }

    #[test]
    fn a_mob_spawner_is_never_buried() {
        use cindral_world::{BlockState, ChunkColumn};

        let pos = ChunkPos::new(0, 0);
        let mut column = ChunkColumn::new(pos);
        for index in 0..CELLS {
            column.set_block(
                index & 15,
                index >> 8,
                index >> 4 & 15,
                BlockState::new(1, 0),
            );
        }
        column.set_block(8, 8, 8, BlockState::new(52, 0));
        let source = crate::ChunkSnapshot::from_columns(pos, [std::sync::Arc::new(column)]);
        let row = OpaqueCells::of_section(&source, pos, 0).buried(8, 8);
        assert_eq!(row, 0b0111_1110_1111_1110);
    }

    #[test]
    fn a_wall_splits_west_from_east_but_keeps_the_rest() {
        let mut blocked = open_grid();
        wall_x(&mut blocked, 8);
        let split = Connectivity::from_blocked(&mut blocked);
        assert!(!split.connects(0, 1), "west and east are cut");
        assert!(split.connects(0, 3), "west still sees up");
        assert!(split.connects(1, 3), "east still sees up");
        assert!(split.connects(2, 4), "down sees north");
    }

    #[test]
    fn a_tunnel_joins_only_its_two_ends() {
        // Solid except a one-cell tunnel along x at y = z = 5.
        let mut blocked = Box::new([true; CELLS]);
        for x in 0..SIDE {
            blocked[cell(x, 5, 5)] = false;
        }
        let tunnel = Connectivity::from_blocked(&mut blocked);
        assert!(tunnel.connects(0, 1) && tunnel.connects(1, 0));
        assert!(!tunnel.connects(0, 3));
        assert!(!tunnel.connects(2, 3));
    }

    #[test]
    fn a_sealed_pocket_touches_no_face() {
        let mut blocked = Box::new([true; CELLS]);
        blocked[cell(8, 8, 8)] = false;
        assert_eq!(
            Connectivity::from_blocked(&mut blocked),
            Connectivity::CLOSED
        );
    }
}
