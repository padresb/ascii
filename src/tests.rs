use super::*;
use grid::{mask, LINES, N, E, S, W, INKS};
use std::{fs, path::PathBuf};
use device::{TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP};

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("text-art-{}-{name}",std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn at(grid: &Grid, x: usize, y: usize) -> char { grid.0[y*COLS+x].glyph }

fn center(x: usize, y: usize) -> (i32,i32) { (36+36*x as i32,310+44*y as i32) }

fn stroke(app: &mut App, steps: &[(usize,usize)]) {
    for (i,&(column,row)) in steps.iter().enumerate() {
        let (x,y) = center(column,row);
        let action = if i == 0 { TOUCH_DOWN } else if i+1 == steps.len() { TOUCH_UP } else { TOUCH_MOVE };
        app.touch(action,x,y);
    }
}

fn tap(app: &mut App, x: i32, y: i32) {
    app.touch(TOUCH_DOWN,x*2,y*2);
    app.touch(TOUCH_UP,x*2,y*2);
}

#[test]
fn every_junction_is_reversible_in_any_stroke_order() {
    let p = Point(3,3);
    let arms = [(N,Point(3,2)),(E,Point(4,3)),(S,Point(3,4)),(W,Point(2,3))];
    let expected = " ╵╶└╷│┌├╴┘─┴┐┤┬┼";
    for (bits, glyph) in expected.chars().enumerate() {
        for reverse in [false, true] {
            let mut grid = Grid::default();
            for i in 0..4 {
                let (bit, to) = arms[if reverse { 3-i } else { i }];
                if bits as u8 & bit != 0 { grid.line(to,p,0); }
            }
            assert_eq!(at(&grid,3,3),glyph);
            assert_eq!(mask(glyph),bits as u8);
            assert_eq!(Grid::parse(&grid.text()).unwrap(),grid);
        }
    }
}

#[test]
fn crossing_a_box_builds_tees_and_erasing_detaches_only_incident_edges() {
    let mut grid = Grid::default();
    grid.rectangle(Point(1,1),Point(7,6),1);
    assert_eq!([at(&grid,1,1),at(&grid,7,1),at(&grid,7,6),at(&grid,1,6)], ['┌','┐','┘','└']);
    grid.line(Point(4,1), Point(4,9), 3);
    assert_eq!(at(&grid,4,1),'┬');
    assert_eq!(at(&grid,4,6),'┼');
    grid.put(Point(4,5),' ',0);
    assert_eq!(at(&grid,4,6),'┬');
    assert_eq!(at(&grid,4,4),'╵');
    assert_eq!(at(&grid,3,6),'─');
    assert_eq!(at(&grid,4,5),' ');
}

#[test]
fn sparse_drag_samples_are_connected_even_at_edges() {
    for start in [Point(0,0), Point(COLS-1,0), Point(0,ROWS-1), Point(COLS-1,ROWS-1)] {
        for end in (0..CELLS).map(Point::at) {
            let mut count = 0;
            let mut last = start;
            walk(start,end,|a,b| {
                assert_eq!(a,last);
                assert_eq!(a.0.abs_diff(b.0) + a.1.abs_diff(b.1),1);
                count += 1;
                last = b;
            });
            assert_eq!(last,end);
            assert_eq!(count,start.0.abs_diff(end.0) + start.1.abs_diff(end.1));
        }
    }
}

#[test]
fn drag_preview_retracts_and_a_stroke_undoes_as_one_edit() {
    let tmp = Temp::new("stroke");
    let mut app = App::open(&tmp.0);
    stroke(&mut app,&[(1,1),(15,12),(7,6)]);
    assert_eq!(at(&app.sheet.grid,15,12),' ');
    assert_eq!(at(&app.sheet.grid,7,6),'┘');
    tap(&mut app,110,110);
    stroke(&mut app,&[(4,1),(4,9),(13,9)]);
    assert_eq!(at(&app.sheet.grid,4,1),'┬');
    assert_eq!(at(&app.sheet.grid,4,6),'┼');
    assert_eq!(at(&app.sheet.grid,4,9),'└');
    let drawing = app.sheet.grid.clone();
    tap(&mut app,48,522);
    assert_eq!(at(&app.sheet.grid,4,6),'─');
    tap(&mut app,135,522);
    assert_eq!(app.sheet.grid,drawing);
    tap(&mut app,220,522);
    assert_eq!(app.sheet.grid,Grid::default());
    tap(&mut app,48,522);
    assert_eq!(app.sheet.grid,drawing);
    assert_eq!(App::open(&tmp.0).sheet.grid,drawing);
}

#[test]
fn arrows_finish_outside_a_box_and_point_in_all_four_directions() {
    let mut grid = Grid::default();
    grid.rectangle(Point(6,6),Point(12,9),0);
    for (a,b,p,glyph,edge) in [
        (Point(0,7), Point(6,7), Point(5,7),'→','│'),
        (Point(18,8), Point(12,8), Point(13,8),'←','│'),
        (Point(8,0), Point(8,6), Point(8,5),'↓','─'),
        (Point(9,15), Point(9,9), Point(9,10),'↑','─'),
    ] {
        grid.arrow(a,b,1);
        assert_eq!(at(&grid,p.0,p.1),glyph);
        assert_eq!(at(&grid,b.0,b.1),edge);
    }
    let before = grid.clone();
    grid.arrow(Point(5,7),Point(6,7),4);
    assert_eq!(grid,before);
    grid.arrow(Point(5,8),Point(6,8),3);
    assert_eq!(at(&grid,5,8),'→');
    assert_eq!(at(&grid,6,8),'│');
}

#[test]
fn utf8_rows_and_trailing_spaces_survive_exactly() {
    let mut grid = Grid::default();
    for (i,ch) in LINES.into_iter().chain(PALETTE).chain("éλ★音".chars()).enumerate() {
        grid.0[i].glyph = ch;
    }
    grid.0[CELLS-1].glyph = '☀';
    let text = grid.text();
    assert_eq!(text.lines().count(),ROWS);
    assert!(text.lines().all(|line| line.chars().count() == COLS));
    assert_eq!(Grid::parse(&text),Some(grid.clone()));
    assert_eq!(Grid::parse(&text.replace('\n',"\r\n")),Some(grid));
    assert!(Grid::parse(&"x".repeat(COLS+1)).is_none());
    assert!(Grid::parse(&"\n".repeat(ROWS+1)).is_none());
    assert!(Grid::parse("x\tz").is_none());
    assert!(Grid::parse("\x1b[2J").is_none());
}

#[test]
fn files_are_unique_plain_text_with_separate_color_and_safe_imports() {
    let tmp = Temp::new("files");
    let (store,_) = Store::open(&tmp.0);
    let g = Grid::example();
    let first = store.save(&g,false).unwrap();
    let second = store.save(&g,false).unwrap();
    assert_ne!(first,second);
    assert_eq!(fs::read_to_string(&first).unwrap(),g.text());
    assert_eq!(store.load("0001.txt").unwrap(),g);
    let ansi = fs::read_to_string(store.save(&g,true).unwrap()).unwrap();
    assert!(ansi.contains("\x1b[32m"));
    assert!(ansi.ends_with("\x1b[0m\n"));
    let mut plain = ansi;
    for color in [0,31,32,33,34,35,36,39] {
        plain = plain.replace(&format!("\x1b[{color}m"),"");
    }
    assert_eq!(plain,g.text());
    assert_eq!(store.files().unwrap(),["0002.txt","0001.txt"]);
    fs::write(&first,"external").unwrap();
    assert_eq!(store.load("0001.txt").unwrap(),Grid::parse("external").unwrap());
    fs::write(&first,[255]).unwrap();
    assert!(store.load("0001.txt").is_err());
    assert!(store.load("../0002.txt").is_err());
    assert_eq!(store.load("0002.txt").unwrap(),g);
}

#[test]
fn draft_recovery_survives_an_interrupted_write_and_flat_storage() {
    let tmp = Temp::new("recover");
    fs::write(tmp.0.join("ascii"),"existing").unwrap();
    let (mut store,_) = Store::open(&tmp.0);
    let g = Grid::example();
    store.autosave(&g).unwrap();
    store.autosave(&Grid::default()).unwrap();
    fs::write(tmp.0.join("ascii.a"),"truncated").unwrap();
    assert_eq!(Store::open(&tmp.0).1,g);
    assert!(store.save(&g,false).unwrap().ends_with("ascii.0001.txt"));
    assert_eq!(store.load("0001.txt").unwrap(),g);
    assert_eq!(fs::read_to_string(tmp.0.join("ascii")).unwrap(),"existing");
    let mut full = Grid::default();
    for (i,c) in full.0.iter_mut().enumerate() { c.glyph = '🌿'; c.ink = (i%INKS.len()) as u8; }
    assert!(full.ansi().len() < 4096);
    store.autosave(&full).unwrap();
    assert!(fs::metadata(tmp.0.join("ascii.b")).unwrap().len() < 4096);
}

#[test]
fn typing_supports_native_keyboard_shift_wrap_return_backspace_and_end_stop() {
    let tmp = Temp::new("type");
    let mut app = App::open(&tmp.0);
    tap(&mut app,251,110);
    assert_eq!(app.tool, Tool::Type);
    stroke(&mut app,&[(3,2),(3,2)]);
    app.key(Key::Shift);
    app.key(Key::Char('a'));
    app.key(Key::Space);
    app.key(Key::Typed('é'));
    assert_eq!(at(&app.sheet.grid,3,2),'A');
    assert_eq!(at(&app.sheet.grid,5,2),'é');
    app.key(Key::Go);
    assert_eq!(app.sheet.cursor,3*COLS+3);
    app.key(Key::Back);
    assert_eq!(app.sheet.cursor,3*COLS+2);
    tap(&mut app,180,524);
    assert_eq!(app.sheet.cursor,3*COLS+3);
    stroke(&mut app,&[(18,15),(18,15)]);
    app.key(Key::Typed('Z'));
    app.key(Key::Typed('!'));
    assert_eq!(at(&app.sheet.grid,18,15),'Z');
    tap(&mut app,42,524);
    assert_eq!(app.sheet.cursor,CELLS-1);
    app.key(Key::Typed('Z'));
    app.key(Key::Back);
    assert_eq!(at(&app.sheet.grid,18,15),' ');
    stroke(&mut app,&[(18,1),(18,1)]);
    app.key(Key::Typed('x'));
    assert_eq!(app.sheet.cursor,2*COLS);
    assert!(keyboard::TOP >= 1096);
    let (x,y) = (40,keyboard::TOP + 72);
    assert_eq!(app.keyboard.key_at(x,y), Some(Key::Char('q')));
    app.touch(TOUCH_DOWN,x,y);
    app.touch(TOUCH_UP,x,y);
    assert_eq!(at(&app.sheet.grid,0,2),'q');
}

#[test]
fn cursor_buttons_match_glyphs_and_losing_focus_cancels_repeat() {
    let tmp = Temp::new("cursor");
    let mut app = App::open(&tmp.0);
    app.select(Tool::Type);
    stroke(&mut app,&[(4,3),(4,3)]);
    for (x,expected) in [(42,Point(3,3)),(111,Point(3,2)),(180,Point(4,2)),(249,Point(4,3))] {
        tap(&mut app,x,524);
        assert_eq!(app.sheet.cursor,expected.index());
    }
    let direction = violet::Event { kind:device::KEY_DOWN, code:device::KEY_HID|0x4f, t_us:0,x:0,y:0,value:0 };
    assert!(app.event(&direction));
    assert_eq!(app.sheet.cursor,Point(5,3).index());
    assert!(!app.event(&violet::Event { code:0x4f,..direction }));
    let (x,y) = (670,keyboard::TOP+270);
    assert_eq!(app.keyboard.key_at(x,y),Some(Key::Back));
    app.touch(TOUCH_DOWN,x,y);
    assert!(app.keyboard.next_tick().is_some());
    app.event(&violet::Event { kind:device::LIFECYCLE, value:device::FOCUS_GAINED,..direction });
    assert!(app.keyboard.next_tick().is_none());
}

#[test]
fn switching_preserves_dirty_work_and_bad_imports_leave_the_drawing_untouched() {
    let tmp = Temp::new("switch");
    let mut app = App::open(&tmp.0);
    stroke(&mut app,&[(2,2),(8,4)]);
    let before = app.sheet.grid.clone();
    app.perform(Action::Example);
    assert_eq!(app.store.load("0001.txt").unwrap(),before);
    fs::write(tmp.0.join("ascii/bad.txt"),"x".repeat(COLS+1)).unwrap();
    app.perform(Action::Files);
    assert_eq!(app.files[0],"bad.txt");
    app.perform(Action::Open(0));
    assert!(app.library);
    assert_eq!(app.sheet.grid,Grid::example());
    app.perform(Action::Open(1));
    assert_eq!(app.sheet.grid,before);
    assert_eq!(app.store.load("0002.txt").unwrap(),Grid::example());
    app.perform(Action::New);
    assert_eq!(app.store.files().unwrap().len(),3);
    assert!(App::open(&tmp.0).sheet.grid.is_empty());
}

#[test]
fn storage_failure_blocks_replacing_an_unsaved_diagram() {
    let tmp = Temp::new("storage");
    let mut app = App::open(&tmp.0);
    app.perform(Action::Example);
    fs::rename(tmp.0.join("ascii"),tmp.0.join("offline")).unwrap();
    app.perform(Action::New);
    assert_eq!(app.sheet.grid,Grid::example());
    assert!(app.message.contains("save"));
    fs::rename(tmp.0.join("offline"),tmp.0.join("ascii")).unwrap();
    assert_eq!(App::open(&tmp.0).sheet.grid,Grid::example());
}

#[test]
fn palette_hits_and_saved_drawings_are_reachable() {
    let tmp = Temp::new("palette");
    let mut app = App::open(&tmp.0);
    for (i,ch) in PALETTE.into_iter().enumerate() {
        tap(&mut app,32+49*(i as i32%7),575+47*(i as i32/7));
        assert_eq!(app.tool, Tool::Stamp(ch));
        stroke(&mut app,&[(i,0),(i,0)]);
        assert_eq!(at(&app.sheet.grid,i,0),ch);
    }
    for i in 0..7 { tap(&mut app,32+49*i,677); assert_eq!(app.ink, i as u8); }
    let before = app.sheet.grid.clone();
    for _ in 0..7 { tap(&mut app,280,57); }
    tap(&mut app,220,522);
    tap(&mut app,42,57);
    assert_eq!(app.files.len(),7);
    tap(&mut app,301,665);
    assert_eq!(app.page,1);
    tap(&mut app,180,231);
    assert_eq!(app.sheet.grid,before);
    assert!(!app.library);
}

#[test]
fn render_editor_library_and_keyboard() {
    let tmp = Temp::new("render");
    let mut app = App::open(&tmp.0);
    let (fonts, keys) = (Typography::load(),Fonts::load());
    let mut c = violet::Canvas::new(720,1600);
    for name in ["blank","diagram","typing","palette","files"] {
        match name {
            "diagram" => { app.perform(Action::Example); app.perform(Action::Ink(1)); }
            "typing" => { app.select(Tool::Type); app.sheet.cursor = Point(11,7).index(); }
            "palette" => { app.select(Tool::Stamp('⊕')); }
            "files" => { app.perform(Action::Save); app.perform(Action::Files); }
            _ => {}
        }
        view::draw(&app,&mut c,&fonts,&keys);
        if name == "diagram" {
            let (x,y) = center(5,1);
            assert_eq!(c.get(x+17,y),INKS[1]);
            assert_eq!(c.get(x+18,y),INKS[1]);
        }
        if let Some(output) = std::env::var_os("ASCII_FRAMES") {
            let mut data = vec![0u8;54];
            data[..2].copy_from_slice(b"BM");
            for (offset,v) in [(2,54+720*1600*3u32),(10,54),(14,40),(18,720),(22,1600)] {
                data[offset..offset+4].copy_from_slice(&v.to_le_bytes());
            }
            data[26]=1;
            data[28]=24;
            for row in c.px.chunks(720).rev() {
                for pixel in row { data.extend_from_slice(&pixel.to_le_bytes()[..3]); }
            }
            fs::write(Path::new(&output).join(format!("{name}.bmp")),data).unwrap();
        }
    }
}

#[test]
fn info_target_is_separate_from_save_even_with_keyboard_up() {
    let tmp = Temp::new("guide");
    let mut app = App::open(&tmp.0);
    for tool in [Tool::Box, Tool::Type] {
        app.select(tool);
        assert_eq!(view::hit(&app,668,100), None);
        assert_eq!(view::hit(&app,560,100), Some(Action::Save));
    }
    app.perform(Action::Files);
    assert_eq!(view::hit(&app,640,100), Some(Action::New));
}
