//! One Unicode scalar per cell. Light box glyphs are their own connection masks,
//! including the four half-lines, so reopening plain text retains every junction.
use std::fmt::Write;

pub const COLS: usize = 19;
pub const ROWS: usize = 16;
pub const CELLS: usize = COLS * ROWS;
pub const PALETTE: [char; 14] = ['←', '↑', '→', '↓', '○', '●', '◇', '░', '▒', '▓', '█', '⊕', '⊗', '⏚'];
pub const INKS: [u32; 7] = [0xff272622, 0xff137762, 0xff285ca4, 0xff80429a, 0xffb33d32, 0xffa6630a, 0xff17728d];
const ANSI: [u8; 7] = [39, 32, 34, 35, 31, 33, 36];
pub const N: u8 = 1;
pub const E: u8 = 2;
pub const S: u8 = 4;
pub const W: u8 = 8;
pub const LINES: [char; 16] = [' ', '╵', '╶', '└', '╷', '│', '┌', '├', '╴', '┘', '─', '┴', '┐', '┤', '┬', '┼'];

pub fn mask(ch: char) -> u8 {
    LINES.iter().position(|&x| ch == x).unwrap_or(0) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point(pub usize, pub usize);

impl Point {
    pub fn index(self) -> usize { self.1 * COLS + self.0 }
    pub fn at(i: usize) -> Self { Self(i % COLS, i / COLS) }
    pub fn step(self, dx: i32, dy: i32) -> Self {
        Self((self.0 as i32 + dx).clamp(0, COLS as i32 - 1) as usize,
             (self.1 as i32 + dy).clamp(0, ROWS as i32 - 1) as usize)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub ink: u8,
}

const EMPTY: Cell = Cell { glyph: ' ', ink: 0 };

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid(pub [Cell; CELLS]);

impl Default for Grid {
    fn default() -> Self { Self([EMPTY; CELLS]) }
}

/// Interpolate sparse touch samples through adjacent, never diagonal, cells.
pub fn walk(mut from: Point, to: Point, mut visit: impl FnMut(Point, Point)) {
    let (dx, dy) = (to.0 as i32 - from.0 as i32, to.1 as i32 - from.1 as i32);
    let (mut x, mut y) = (0, 0);
    while from != to {
        let next = if (2*x + 1)*dy.abs() <= (2*y + 1)*dx.abs() {
            x += 1;
            from.step(dx.signum(), 0)
        } else {
            y += 1;
            from.step(0, dy.signum())
        };
        visit(from, next);
        from = next;
    }
}

impl Grid {
    pub fn is_empty(&self) -> bool { self.0.iter().all(|&cell| cell == EMPTY) }

    fn link(&mut self, p: Point, direction: u8, ink: u8) {
        let cell = &mut self.0[p.index()];
        cell.glyph = LINES[(mask(cell.glyph) | direction) as usize];
        cell.ink = ink;
    }

    pub fn line(&mut self, start: Point, end: Point, ink: u8) {
        walk(start, end, |a, b| {
            let (out, back) = if a.0 < b.0 { (E, W) } else if b.0 < a.0 { (W, E) }
                else if a.1 < b.1 { (S, N) } else { (N, S) };
            self.link(a, out, ink);
            self.link(b, back, ink);
        });
    }

    pub fn rectangle(&mut self, a: Point, b: Point, ink: u8) {
        let (c, d) = (Point(b.0, a.1), Point(a.0, b.1));
        for (start, end) in [(a,c), (c,b), (b,d), (d,a)] { self.line(start, end, ink); }
    }

    /// Route a single elbow. Keep the destination box or label intact by ending
    /// in the preceding cell when there's room.
    pub fn arrow(&mut self, a: Point, b: Point, ink: u8) {
        if a == b { return; }
        let horizontal = a.0.abs_diff(b.0) >= a.1.abs_diff(b.1);
        let bend = if horizontal { Point(a.0, b.1) } else { Point(b.0, a.1) };
        let (dx, dy, glyph) = if horizontal {
            if b.0 > a.0 { (1,0,'→') } else { (-1,0,'←') }
        } else if b.1 > a.1 { (0,1,'↓') } else { (0,-1,'↑') };
        let mut tip = b;
        if self.0[tip.index()] != EMPTY {
            tip = b.step(-dx, -dy);
            if self.0[tip.index()] != EMPTY || (tip == bend && bend != a) { return; }
        }
        self.line(a, bend, ink);
        self.line(bend, tip, ink);
        self.0[tip.index()] = Cell { glyph, ink };
    }

    pub fn put(&mut self, p: Point, glyph: char, ink: u8) {
        // Remove dangling ends when erasing a wire or replacing it with text.
        if self.0[p.index()] != EMPTY {
            for (dx, dy, bit) in [(1,0,W), (-1,0,E), (0,1,N), (0,-1,S)] {
                let q = p.step(dx, dy);
                if q == p { continue; }
                let neighbor = &mut self.0[q.index()];
                let m = mask(neighbor.glyph);
                if m & bit != 0 {
                    neighbor.glyph = LINES[(m & !bit) as usize];
                    if neighbor.glyph == ' ' { *neighbor = EMPTY; }
                }
            }
        }
        self.0[p.index()] = if glyph == ' ' { EMPTY } else { Cell { glyph, ink } };
    }

    pub fn example() -> Self {
        let mut g = Self::default();
        for (x, y, label, ink) in [(5,1,"START",1),(5,6,"READY",2),(0,12,"EDIT",4),(10,12,"SHIP",1)] {
            g.rectangle(Point(x,y), Point(x+8,y+2), ink);
            for (i, ch) in label.chars().enumerate() { g.put(Point(x+2+i,y+1),ch,ink); }
        }
        g.arrow(Point(9,3),Point(9,6),1);
        g.line(Point(9,8), Point(9,10), 2);
        g.line(Point(4,10), Point(14,10), 2);
        g.arrow(Point(4,10),Point(4,12),4);
        g.arrow(Point(14,10),Point(14,12),1);
        for (x, label, ink) in [(1,"NO",4), (15,"YES",1)] {
            for (i,ch) in label.chars().enumerate() { g.put(Point(x+i,10),ch,ink); }
        }
        g
    }

    pub fn text(&self) -> String {
        let mut text = String::with_capacity(CELLS + ROWS);
        for row in self.0.chunks(COLS) {
            text.extend(row.iter().map(|c| c.glyph));
            text.push('\n');
        }
        text
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut grid = Self::default();
        for (y, row) in text.lines().enumerate() {
            if y >= ROWS { return None; }
            for (x, glyph) in row.chars().enumerate() {
                if x >= COLS || glyph.is_control() { return None; }
                grid.0[y*COLS+x].glyph = glyph;
            }
        }
        Some(grid)
    }

    pub fn ansi(&self) -> String {
        let mut text = String::new();
        for row in self.0.chunks(COLS) {
            let mut ink = None;
            for cell in row {
                if cell.glyph != ' ' && ink != Some(cell.ink) {
                    let _ = write!(text, "\x1b[{}m", ANSI[cell.ink as usize]);
                    ink = Some(cell.ink);
                }
                text.push(cell.glyph);
            }
            text.push_str("\x1b[0m\n");
        }
        text
    }
}
