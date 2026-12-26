//! Text Art is a small diagram pad. Draw a box by its corners, route a wire
//! through a junction, label it in place and share the same fixed grid as text.
mod grid;
mod store;
mod view;
mod help;

pub const SUBTITLE: &str = "Draw pictures with text";
pub const GUIDE: &[(&str, &str)] = &[
    ("Draw a diagram",
     "Drag between opposite corners to draw a box. Make another box, choose Line and drag from one edge to the other. The lines join automatically."),
    ("Add a label",
     "Choose Type, tap inside a box and use the keyboard. Each character fills one cell. Use the arrows to move and Done to return to drawing."),
    ("Try a symbol",
     "Choose a color, tap a symbol and drag across cells to repeat it. Use Erase to remove marks."),
    ("Follow the flow",
     "Choose Arrow and drag toward a box. Leave a free cell for the arrowhead."),
    ("Try an example",
     "Tap Files, then Open example. Edit the sample or use New to start fresh."),
    ("Share a drawing",
     "Save creates a plain text copy. Export keeps terminal colors. Use a fixed-width font to keep the columns aligned."),
];

use grid::{walk, Grid, Point, CELLS, COLS, ROWS, PALETTE};
use store::Store;
use std::{collections::VecDeque, io, path::Path, sync::mpsc::RecvTimeoutError, time::{Duration, Instant}};
use violet::{device, faceplate::Typography, keyboard::{self, Keyboard, Key}, Fonts, Screen};

const PAGE_SIZE: usize = 6;
const HISTORY: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool { Box, Line, Arrow, Type, Erase, Stamp(char) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Files, Save, Export, New, Example, Open(usize), Back, Previous, Next,
    Undo, Redo, Select(Tool), Ink(u8), Step(i32, i32), Done,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Sheet {
    grid: Grid,
    cursor: usize,
    margin: usize,
}

struct Stroke {
    before: Sheet,
    first: Point,
    last: Point,
}

struct App {
    sheet: Sheet,
    saved: Option<Grid>,
    tool: Tool,
    ink: u8,
    stroke: Option<Stroke>,
    pressed: Option<Action>,
    undo: VecDeque<Sheet>,
    redo: Vec<Sheet>,
    library: bool,
    files: Vec<String>,
    page: usize,
    message: String,
    until: Option<Instant>,
    keyboard: Keyboard,
    on_keys: bool,
    store: Store,
}

impl App {
    fn open(path: &Path) -> Self {
        let (store, grid) = Store::open(path);
        Self {
            sheet: Sheet { grid, ..Sheet::default() },
            saved: None,
            tool: Tool::Box, ink: 0, stroke: None, pressed: None,
            undo: VecDeque::new(), redo: Vec::new(), library: false,
            files: Vec::new(), page: 0, message: String::new(), until: None,
            keyboard: Keyboard::with_action("return"), on_keys: false, store,
        }
    }

    fn notice(&mut self, text: impl Into<String>) {
        self.message = text.into();
        self.until = Some(Instant::now() + Duration::from_secs(4));
    }

    fn clear_notice(&mut self) { self.until = None; self.message.clear(); }

    fn persist(&mut self) {
        if self.store.autosave(&self.sheet.grid).is_err() {
            self.notice("Draft not saved. Check storage.");
        }
    }

    fn commit(&mut self, before: Sheet) {
        if self.sheet.grid != before.grid {
            if self.undo.len() >= HISTORY { self.undo.pop_front(); }
            self.undo.push_back(before);
            self.redo.clear();
            self.persist();
        }
    }

    fn select(&mut self, tool: Tool) {
        self.tool = tool;
        self.on_keys = false;
        if tool == Tool::Type {
            // A focus change can interrupt the key-up that ends Back repeat.
            self.keyboard = Keyboard::with_action("return");
            self.keyboard.exact = true;
            self.keyboard.stand();
        }
    }

    fn replace(&mut self, grid: Grid, from_file: bool) {
        // Switching drawings must be reversible after a restart too.
        if self.sheet.grid != grid && !self.sheet.grid.is_empty()
            && self.saved.as_ref() != Some(&self.sheet.grid) {
            match self.store.save(&self.sheet.grid, false) {
                Ok(path) => self.notice(format!("Previous drawing saved to {path}")),
                Err(_) => {
                    self.notice("Couldn’t save the current drawing");
                    return;
                }
            }
        }
        self.saved = from_file.then(|| grid.clone());
        let before = std::mem::replace(&mut self.sheet, Sheet { grid, ..Sheet::default() });
        self.library = false;
        self.select(Tool::Box);
        self.commit(before);
    }

    fn perform(&mut self, action: Action) {
        use Action::*;
        self.clear_notice();
        match action {
            Files => {
                if self.tool == Tool::Type { self.select(Tool::Type); }
                self.library = true;
                self.page = 0;
                self.files.clear();
                match self.store.files() {
                    Ok(files) => self.files = files,
                    Err(_) => self.notice("Couldn’t read saved drawings"),
                }
            }
            Open(i) => {
                if let Some(name) = self.files.get(i) {
                    match self.store.load(name) {
                        Ok(grid) => self.replace(grid, true),
                        Err(_) => self.notice("Check the file and grid size"),
                    }
                }
            }
            Back => self.library = false,
            Previous => self.page = self.page.saturating_sub(1),
            Next if (self.page + 1)*PAGE_SIZE < self.files.len() => self.page += 1,
            Next => {}
            Save | Export => {
                let export = action == Export;
                let text = match self.store.save(&self.sheet.grid, export) {
                    Ok(path) => {
                        if !export { self.saved = Some(self.sheet.grid.clone()); }
                        format!("Saved {path}")
                    }
                    Err(_) => "Save failed. Check storage.".to_string(),
                };
                self.notice(text);
            }
            New => self.replace(Grid::default(), false),
            Example => self.replace(Grid::example(), false),
            Undo => if let Some(sheet) = self.undo.pop_back() {
                self.redo.push(std::mem::replace(&mut self.sheet, sheet));
                self.persist();
            },
            Redo => if let Some(sheet) = self.redo.pop() {
                self.undo.push_back(std::mem::replace(&mut self.sheet, sheet));
                self.persist();
            },
            Select(t) => self.select(t),
            Done => self.select(Tool::Box),
            Ink(color) => self.ink = color,
            Step(dx, dy) => {
                let end = self.sheet.cursor == CELLS;
                let p = Point::at(self.sheet.cursor.min(CELLS-1));
                let p = if end && dx < 0 { p } else { p.step(dx,dy) };
                self.move_to(p.index());
                self.sheet.margin = p.0;
            }
        }
    }

    fn move_to(&mut self, cursor: usize) {
        if self.sheet.cursor != cursor {
            self.sheet.cursor = cursor;
            violet::haptic("tick");
        }
    }

    fn key(&mut self, key: Key) {
        self.clear_notice();
        let before = self.sheet.clone();
        let i = self.sheet.cursor;
        match key {
            Key::Go => {
                if i / COLS + 1 < ROWS {
                    self.move_to((i / COLS + 1)*COLS + self.sheet.margin);
                } else { self.notice("Last row"); }
            }
            Key::Back => if i > 0 {
                self.move_to(i-1);
                self.sheet.grid.put(Point::at(i-1), ' ', 0);
            }
            Key::Page(_) | Key::Shift => { self.keyboard.press(key, &mut String::new(), 4); }
            _ if i == CELLS => self.notice("End of grid. Tap another cell."),
            _ => {
                let mut value = String::new();
                self.keyboard.press(key, &mut value, 4);
                if let Some(ch) = value.chars().next().filter(|c| !c.is_control()) {
                    self.sheet.grid.put(Point::at(i), ch, self.ink);
                    self.move_to(i+1);
                }
            }
        }
        self.commit(before);
    }

    fn begin(&mut self, point: Point) {
        self.clear_notice();
        let before = self.sheet.clone();
        self.sheet.cursor = point.index();
        self.sheet.margin = point.0;
        self.stroke = Some(Stroke { first: point, last: point, before });
        match self.tool {
            Tool::Erase => self.sheet.grid.put(point, ' ', 0),
            Tool::Stamp(ch) => self.sheet.grid.put(point, ch, self.ink),
            _ => {}
        }
    }

    fn drag(&mut self, to: Point) -> bool {
        let Some(stroke) = self.stroke.as_mut() else { return false };
        if stroke.last == to { return false; }
        let grid = &mut self.sheet.grid;
        match self.tool {
            Tool::Box | Tool::Arrow => {
                // Live rubber-band preview, restored from one snapshot for this drag.
                grid.clone_from(&stroke.before.grid);
                if self.tool == Tool::Box { grid.rectangle(stroke.first, to, self.ink); }
                else if stroke.first != to { grid.arrow(stroke.first, to, self.ink); }
            }
            Tool::Line => grid.line(stroke.last, to, self.ink),
            Tool::Stamp(_) | Tool::Erase => {
                let (ch, ink) = if let Tool::Stamp(ch) = self.tool { (ch, self.ink) } else { (' ', 0) };
                walk(stroke.last, to, |_, q| grid.put(q, ch, ink));
            }
            Tool::Type => {}
        }
        stroke.last = to;
        self.sheet.margin = to.0;
        self.move_to(to.index());
        true
    }

    fn finish(&mut self) {
        if let Some(stroke) = self.stroke.take() {
            self.commit(stroke.before);
        }
        self.pressed = None;
        self.on_keys = false;
    }

    fn touch(&mut self, kind: u16, x: i32, y: i32) -> bool {
        use device::{TOUCH_DOWN, TOUCH_UP};
        let typing = !self.library && self.tool == Tool::Type;
        if typing && (self.on_keys || (kind == TOUCH_DOWN && y >= keyboard::TOP)) {
            self.on_keys = kind != TOUCH_UP;
            for key in self.keyboard.touch(kind, x, y, "") { self.key(key); }
            return true;
        }
        if kind == TOUCH_DOWN {
            self.finish();
            if !self.library && view::on_board(x,y) { self.begin(view::point(x,y)); }
            else { self.pressed = view::hit(self,x,y); }
            return true;
        }
        if self.stroke.is_some() {
            let changed = self.drag(view::point(x,y));
            if kind == TOUCH_UP { self.finish(); return true; }
            return changed;
        }
        if kind == TOUCH_UP {
            if let Some(action) = self.pressed.take() {
                if Some(action) == view::hit(self,x,y) { self.perform(action); }
            }
            return true;
        }
        false
    }

    fn event(&mut self, e: &violet::Event) -> bool {
        if e.kind == device::LIFECYCLE {
            self.finish();
            if self.tool == Tool::Type { self.select(Tool::Type); }
            return e.focus_gained();
        }
        if matches!(e.kind, device::TOUCH_DOWN | device::TOUCH_MOVE | device::TOUCH_UP) {
            return self.touch(e.kind,e.x,e.y);
        }
        if !self.library && self.tool == Tool::Type {
            if let Some(key) = keyboard::from_event(e) {
                self.key(key);
                return true;
            }
            if e.kind == device::KEY_DOWN && e.code & device::KEY_HID != 0 {
                let action = match e.code & !device::KEY_HID {
                    0x4f => Action::Step(1,0), 0x50 => Action::Step(-1,0),
                    0x51 => Action::Step(0,1), 0x52 => Action::Step(0,-1),
                    0x29 => Action::Done, _ => return false,
                };
                self.perform(action);
                return true;
            }
        }
        false
    }

    fn wake(&self) -> Duration {
        let keyboard = if !self.library && self.tool == Tool::Type { self.keyboard.next_tick() } else { None };
        [self.until,keyboard].into_iter().flatten().min()
            .map_or(Duration::from_secs(3600), |time| time.saturating_duration_since(Instant::now()))
    }

    fn tick(&mut self) {
        if self.until.is_some_and(|time| time <= Instant::now()) { self.clear_notice(); }
        if self.tool == Tool::Type && !self.library {
            let (keys, _) = self.keyboard.tick();
            for key in keys { self.key(key); }
        }
    }
}

fn main() -> io::Result<()> {
    let mut screen = Screen::open()?;
    let mut canvas = screen.canvas();
    let events = violet::events()?;
    let mut app = App::open(Path::new("/data"));
    let (fonts, keys) = (Typography::load(), Fonts::load());
    let mut guide = help::Guide::default();
    let mut draw = true;
    loop {
        draw |= guide.tick();
        if draw {
            if !guide.open() {
                view::draw(&app, &mut canvas, &fonts, &keys);
            }
            guide.draw(&mut canvas, &fonts);
            screen.show_all(&canvas);
        }
        draw = match events.recv_timeout(guide.wait(app.wake())) {
            Ok(e) if e.kind == device::LIFECYCLE && e.value == device::QUIT => {
                app.finish();
                return Ok(());
            }
            Ok(e) if e.kind == device::LIFECYCLE => {
                guide.cancel_touch();
                app.event(&e)
            }
            Ok(e) if guide.handle(&e, !app.library && app.stroke.is_none() && app.pressed.is_none() && !app.on_keys) => true,
            Ok(e) => app.event(&e),
            Err(RecvTimeoutError::Timeout) => { app.tick(); true }
            Err(RecvTimeoutError::Disconnected) => { app.finish(); return Ok(()); }
        }
    }
}

#[cfg(test)] mod tests;
