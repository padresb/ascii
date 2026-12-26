use super::{Action::*, *, grid::{E, W, N, S, INKS, mask}};
use violet::{Canvas, Color, Rect, faceplate::{self as fp, studio as st}};

const BG: Color = 0xfff3f0e8;
const PAPER: Color = 0xfffffef9;
const TILE: Color = 0xffe5e1d6;
const DOWN: Color = 0xffd3cfc2;
const DARK: Color = INKS[0];
const SOFT: Color = 0xff625f57;
const QUIET: Color = 0xff8b877e;
const DOT: Color = 0xffddd9ce;
const LEFT: i32 = 18;
const TOP: i32 = 288;
const CW: i32 = 36;
const CH: i32 = 44;
const TOOLS: [(Tool,&str);5] = [
    (Tool::Box,"Box"), (Tool::Line,"Line"), (Tool::Arrow,"Arrow"),
    (Tool::Type,"Type"), (Tool::Erase,"Erase"),
];
const STEPS: [(char,i32,i32);4] = [('←',-1,0),('↑',0,-1),('→',1,0),('↓',0,1)];

pub fn on_board(x: i32, y: i32) -> bool {
    (LEFT..LEFT + COLS as i32*CW).contains(&x) && (TOP..TOP + ROWS as i32*CH).contains(&y)
}

pub fn point(x: i32, y: i32) -> Point {
    Point(((x-LEFT)/CW).clamp(0, COLS as i32-1) as usize,
          ((y-TOP)/CH).clamp(0, ROWS as i32-1) as usize)
}

pub fn hit(app: &App, x: i32, y: i32) -> Option<Action> {
    let (x,y) = (x/2,y/2);
    if !(8..352).contains(&x) { return None; }
    if (34..82).contains(&y) {
        if app.library && x < 85 { return Some(Back); }
        if !app.library && x < 65 { return Some(Files); }
        if app.library && x >= 275 { return Some(New); }
        if !app.library && (251..310).contains(&x) { return Some(Save); }
    }
    if app.library {
        return match y {
            94..=160 => Some(Example),
            206..=625 => {
                let index = app.page*PAGE_SIZE + (y as usize-206)/70;
                (index < app.files.len()).then_some(Open(index))
            }
            639..=698 if x < 160 && app.page > 0 => Some(Previous),
            639..=698 if x >= 200 && (app.page+1)*PAGE_SIZE < app.files.len() => Some(Next),
            _ => None,
        };
    }
    let column = ((x-8)/69) as usize;
    if (87..138).contains(&y) { return Some(Select(TOOLS[column].0)); }
    if app.tool == Tool::Type {
        if !(501..548).contains(&y) { return None; }
        if column == 4 { return Some(Done); }
        let (_,dx,dy) = STEPS[column];
        return Some(Step(dx,dy));
    }
    let slot = ((x-8)*7/344) as usize;
    match y {
        501..=548 => match (x-8)/86 {
            0 => (!app.undo.is_empty()).then_some(Undo),
            1 => (!app.redo.is_empty()).then_some(Redo),
            2 => Some(New),
            _ => Some(Export),
        },
        554..=647 => Some(Select(Tool::Stamp(PALETTE[slot + if y < 601 {0} else {7}]))),
        651..=706 => Some(Ink(slot as u8)),
        _ => None,
    }
}

fn label(c: &mut Canvas, f: &Typography, text: &str, center: f32, y: f32, color: Color) {
    f.label_mid(c, fp::Style { size: 14., line: 20., ..fp::t().body },
                text, center-80., center+80., y, color);
}

fn tile(app: &App, c: &mut Canvas, action: Action, rect: [f32;4], active: bool) -> Color {
    let [x,y,w,h] = rect;
    let down = app.pressed == Some(action);
    let bg = if active { if down { SOFT } else { DARK } } else if down { DOWN } else { TILE };
    c.round_rect(st::rect(x,y,w,h), 24., bg);
    if active { PAPER } else { DARK }
}

fn button(app: &App, c: &mut Canvas, f: &Typography, action: Action, rect: [f32;4], text: &str) {
    let [x,y,w,h] = rect;
    let disabled = (action == Undo && app.undo.is_empty()) || (action == Redo && app.redo.is_empty());
    let fg = tile(app,c,action,rect,action == Select(app.tool) || action == Done);
    label(c,f,text,x+w/2.,y+(h-20.)/2.,if disabled { QUIET } else { fg });
}

// Draw line cells all the way to their boundaries. Font metrics and glyph
// coverage vary across devices, but adjacent wires must never have a seam.
fn glyph(c: &mut Canvas, f: &Typography, ch: char, x: i32, y: i32, color: Color, swatch: bool) {
    let bits = mask(ch);
    if bits != 0 {
        for (bit,dx,dy) in [(N,0,-CH/2),(E,CW/2,0),(S,0,CH/2),(W,-CW/2,0)] {
            if bits & bit == 0 { continue; }
            let (l,r) = if dx == 0 { (-2,2) } else { (dx.min(-2),dx.max(2)) };
            let (t,b) = if dy == 0 { (-2,2) } else { (dy.min(-2),dy.max(2)) };
            c.fill(Rect::new(x+l,y+t,x+r,y+b),color);
        }
        return;
    }
    let (cx,cy) = (x as f32,y as f32);
    let line = |c: &mut Canvas, a: f32, b: f32, u: f32, v: f32| {
        c.line(cx+a,cy+b,cx+u,cy+v,3.6,color);
    };
    match ch {
        ' ' => {}
        '→' | '←' | '↑' | '↓' => {
            let (dx,dy) = match ch { '→'=>(1.,0.), '←'=>(-1.,0.), '↑'=>(0.,-1.), _=>(0.,1.) };
            let len = if swatch { 14. } else if dx == 0. { 21. } else { 17. };
            line(c,-dx*len,-dy*len,dx*13.,dy*13.);
            for d in [-10.,10.] { line(c,dx*13.,dy*13.,dx*3.+d*dy,dy*3.+d*dx); }
        }
        '░' | '▒' | '▓' | '█' => {
            let tint = match ch { '░'=>0.25, '▒'=>0.50, '▓'=>0.75, _=>1.0 };
            let (w,h) = if swatch { (14,16) } else { (CW/2,CH/2) };
            c.fill(Rect::new(x-w,y-h,x+w,y+h), violet::mix(PAPER,color,tint));
        }
        '○' | '●' | '⊗' | '⊕' => {
            c.circle(cx,cy,14.,color);
            if ch != '●' { c.circle(cx,cy,10., if swatch { TILE } else { PAPER }); }
            if ch == '⊕' { line(c,-11.,0.,11.,0.); line(c,0.,-11.,0.,11.); }
            if ch == '⊗' { line(c,-8.,-8.,8.,8.); line(c,-8.,8.,8.,-8.); }
        }
        '◇' => for dx in [-13.,13.] { for dy in [-16.,16.] { line(c,dx,0.,0.,dy); } }
        '⏚' => {
            line(c,0.,-16.,0.,0.);
            for (w,h) in [(14.,0.),(9.,7.),(4.,14.)] { line(c,-w,h,w,h); }
        }
        _ => {
            let style = fp::Style { mono:true, size:16., line:22., weight:400, uppercase:false, tracking_em:0. };
            f.label_mid(c,style,ch.encode_utf8(&mut [0;4]),(cx-36.)/2.,(cx+36.)/2.,cy/2.-11.,color);
        }
    }
}

fn board(app: &App, c: &mut Canvas, f: &Typography) {
    c.fill(st::rect(9.,144.,342.,352.),PAPER);
    let typing = app.tool == Tool::Type;
    let pointer = typing || app.stroke.is_some();
    let cursor = app.sheet.cursor.min(CELLS-1);
    for (i, cell) in app.sheet.grid.0.iter().enumerate() {
        let x = LEFT + CW * (i % COLS) as i32;
        let y = TOP + CH * (i / COLS) as i32;
        let ink = INKS[app.ink as usize];
        if pointer && cursor == i {
            c.fill(Rect::new(x,y,x+CW,y+CH),violet::mix(PAPER,ink,0.17));
        }
        let (cx,cy) = (x+CW/2,y+CH/2);
        if cell.glyph == ' ' { c.circle(cx as f32,cy as f32,1.6,DOT); }
        else { glyph(c,f,cell.glyph,cx,cy,INKS[cell.ink as usize],false); }
        if typing && cursor == i {
            let xp = if app.sheet.cursor == CELLS { x+CW-4 } else { x+1 };
            c.fill(Rect::new(xp,y+4,xp+3,y+CH-4),ink);
        }
    }
    if !pointer && app.tool == Tool::Box && app.sheet.grid.is_empty() {
        c.fill(st::rect(67.,257.,226.,126.),PAPER);
        diagram_icon(c,280,543,PAPER);
        label(c,f,"Drag to draw a box",180.,304.,DARK);
        f.label_mid(c,fp::t().caption,"Then tap Type to label it.",67.,293.,331.,SOFT);
    }
}

fn tools(app: &App, c: &mut Canvas, f: &Typography) {
    for (i, (t,name)) in TOOLS.into_iter().enumerate() {
        button(app,c,f,Select(t),[9.+i as f32*69.,89.,66.,46.],name);
    }
    if app.tool == Tool::Type {
        for (i,(arrow,dx,dy)) in STEPS.into_iter().enumerate() {
            let x = 9.+i as f32*69.;
            let fg = tile(app,c,Step(dx,dy),[x,502.,66.,45.],false);
            glyph(c,f,arrow,(2.*x) as i32+66,1049,fg,true);
        }
        button(app,c,f,Done,[285.,502.,66.,45.],"Done");
        return;
    }
    for (i, (a,name)) in [(Undo,"Undo"),(Redo,"Redo"),(New,"New"),(Export,"Export")].into_iter().enumerate() {
        button(app,c,f,a,[9.+86.*i as f32,502.,84.,45.],name);
    }
    for (i,ch) in PALETTE.into_iter().enumerate() {
        let x = 9. + (i%7) as f32*49.;
        let y = 554. + (i/7) as f32*47.;
        let pressed = app.pressed == Some(Select(Tool::Stamp(ch)));
        let r = st::rect(x,y,47.,45.);
        c.round_rect(r,21.,if pressed { DOWN } else { TILE });
        if Tool::Stamp(ch) == app.tool {
            c.round_rect(r,21.,DARK);
            c.round_rect(st::rect(x+2.,y+2.,43.,41.),17.,TILE);
        }
        glyph(c,f,ch,(2.*x) as i32+47,(2.*y) as i32+45,DARK,true);
    }
    for (i, ink) in INKS.into_iter().enumerate() {
        let x = 65. + i as f32*98.;
        let selected = app.ink as usize == i;
        let pressed = app.pressed == Some(Ink(i as u8));
        if selected {
            c.circle(x,1358.,41.,DARK);
            c.circle(x,1358.,37.,BG);
        }
        c.circle(x,1358.,if pressed { 26. } else { 31. },ink);
    }
}

fn diagram_icon(c: &mut Canvas, left: i32, top: i32, bg: Color) {
    for (x,col) in [(left,1),(left+97,2)] {
        c.round_rect(Rect::new(x,top,x+62,top+38),8.,INKS[col]);
        c.round_rect(Rect::new(x+4,top+4,x+58,top+34),5.,bg);
    }
    c.fill(Rect::new(left+62,top+17,left+97,top+21),DARK);
}

fn library(app: &App, c: &mut Canvas, f: &Typography) {
    tile(app,c,Example,[9.,94.,342.,66.],false);
    st::words(c,f,"Open example",27.,117.,205.,DARK);
    diagram_icon(c,506,235,TILE);
    st::words(c,f,"Saved drawings",14.,177.,300.,SOFT);
    for (i,name) in app.files.iter().enumerate().skip(app.page*PAGE_SIZE).take(PAGE_SIZE) {
        let y = 206.+(i % PAGE_SIZE) as f32*70.;
        tile(app,c,Open(i),[9.,y,342.,66.],false);
        st::words(c,f,&f.fit(fp::t().body,name,250.),27.,y+23.,258.,DARK);
        let middle = 2.*y+66.;
        for offset in [-11.,11.] { c.line(625.,middle+offset,636.,middle,3.6,SOFT); }
    }
    if app.files.is_empty() {
        label(c,f,"Tap Save to keep your first drawing",180.,284.,SOFT);
    }
    if app.page > 0 { button(app,c,f,Previous,[9.,639.,117.,59.],"Previous"); }
    if (app.page+1)*PAGE_SIZE < app.files.len() { button(app,c,f,Next,[234.,639.,117.,59.],"Next"); }
    if app.files.len() > PAGE_SIZE {
        label(c,f,&format!("{} / {}", app.page+1,app.files.len().div_ceil(PAGE_SIZE)),180.,658.,SOFT);
    }
}

pub fn draw(app: &App, c: &mut Canvas, f: &Typography, keys: &Fonts) {
    c.fill(c.bounds(),BG);
    if app.library {
        st::name(c,f,"Drawings",st::NAME_TOP);
        button(app,c,f,Back,[9.,37.,72.,44.],"Back");
        button(app,c,f,New,[279.,37.,72.,44.],"New");
        library(app,c,f);
    } else {
        crate::help::header_ink(c,f,"Text Art",crate::SUBTITLE,DARK,SOFT);
        for (act, name, x) in [(Files, "Files", 36.), (Save, "Save", 280.)] {
            label(c,f,name,x,35.,if app.pressed == Some(act) { SOFT } else { DARK });
        }
        tools(app,c,f);
        board(app,c,f);
    }
    let typing = !app.library && app.tool == Tool::Type;
    if typing { app.keyboard.draw(c,keys); }
    let hint = if !app.message.is_empty() { app.message.clone() }
        else if app.library { "Open a file to edit a copy".to_string() }
        else if typing {
            let p = Point::at(app.sheet.cursor.min(CELLS-1));
            format!("Row {} of {}    ·    Column {} of {}",p.1+1,ROWS,p.0+1,COLS)
        } else {
            match app.tool {
                Tool::Box if app.sheet.grid.is_empty() => "Tap Files to open a sample diagram.",
                Tool::Box => "Drag between opposite corners",
                Tool::Line => "Drag a line through boxes and wires",
                Tool::Arrow => "Drag from the tail to the arrowhead",
                Tool::Erase => "Drag across cells to erase",
                Tool::Stamp(_) => "Tap or drag to place the selected symbol",
                Tool::Type => unreachable!(),
            }.to_owned()
        };
    f.label_mid(c,fp::t().caption,&f.fit(fp::t().caption,&hint,334.),8.,352.,if typing { 550. } else { 717. },SOFT);
    fp::home_indicator(c);
}
