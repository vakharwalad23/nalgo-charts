use super::*;
use crate::DrawingTool;
use crate::support::edit;
use crate::{Drawings, DrawingsChart, ID};
use nalgo_charts_core::bars::Bar;
use nalgo_charts_core::chart::{Key, Modifiers, Pointer, PointerKind, PointerType};
use nalgo_charts_core::paint::Point;

const MIN: i64 = 60_000;
// 2026-10-16 03:45 UTC
const OPEN: i64 = 1_792_122_300_000;

fn chart() -> Chart {
    let bars = (0..300)
        .map(|i| Bar {
            time: OPEN + i * MIN,
            open: 24_500.0,
            high: 24_540.0,
            low: 24_460.0,
            close: 24_510.0,
            volume: 1_000.0,
        })
        .collect();
    let mut c = Chart::new("1m", MIN).with(Drawings::default());
    c.resize(800.0, 500.0);
    c.load(bars, true);
    c
}

fn press(c: &mut Chart, kind: PointerKind, x: f64, y: f64) -> Response {
    c.pointer(Pointer {
        kind,
        id: 1,
        device: PointerType::Mouse,
        at: Point::new(x, y),
    })
}

fn segment(c: &mut Chart, from: (f64, f64), to: (f64, f64)) {
    c.set_tool(Some(DrawingTool::Segment));
    for (x, y) in [from, to] {
        press(c, PointerKind::Down, x, y);
        press(c, PointerKind::Up, x, y);
    }
}

fn key(code: &str, modifiers: Modifiers) -> Key {
    Key {
        code: code.into(),
        modifiers,
        repeat: false,
    }
}

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        ..Modifiers::default()
    }
}

#[test]
fn place_move_and_delete_undo_and_redo_in_order() {
    let mut c = chart();
    segment(&mut c, (200.0, 200.0), (400.0, 150.0));
    let placed = c.drawings().to_vec();
    for (kind, x, y) in [
        (PointerKind::Down, 300.0, 175.0),
        (PointerKind::Move, 330.0, 195.0),
        (PointerKind::Up, 330.0, 195.0),
    ] {
        press(&mut c, kind, x, y);
    }
    let moved = c.drawings().to_vec();
    assert_ne!(moved, placed);
    c.key(&key("Delete", Modifiers::default()));
    assert!(c.drawings().is_empty());
    assert_eq!(c.history_depth(), (3, 0));
    assert!(c.undo().redraw);
    assert_eq!(c.drawings(), moved.as_slice());
    assert!(c.undo().redraw);
    assert_eq!(c.drawings(), placed.as_slice());
    assert!(c.undo().redraw);
    assert!(c.drawings().is_empty());
    assert!(!c.undo().redraw);
    assert!(c.redo().redraw);
    assert!(c.redo().redraw);
    assert_eq!(c.drawings(), moved.as_slice());
    assert_eq!(c.history_depth(), (2, 1));
    segment(&mut c, (100.0, 100.0), (150.0, 120.0));
    assert_eq!(c.history_depth(), (3, 0));
    assert!(!c.redo().redraw);
}

#[test]
fn a_cancelled_move_records_nothing_and_a_load_clears_history() {
    let mut c = chart();
    segment(&mut c, (200.0, 200.0), (400.0, 150.0));
    press(&mut c, PointerKind::Down, 300.0, 175.0);
    press(&mut c, PointerKind::Move, 330.0, 195.0);
    press(&mut c, PointerKind::Cancel, 330.0, 195.0);
    assert_eq!(c.history_depth(), (1, 0));
    let drawings = c.drawings().to_vec();
    c.set_drawings(drawings);
    assert_eq!(c.history_depth(), (0, 0));
}

#[test]
fn note_text_changes_undo() {
    let mut c = chart();
    c.set_tool(Some(DrawingTool::Text));
    press(&mut c, PointerKind::Down, 300.0, 200.0);
    press(&mut c, PointerKind::Up, 300.0, 200.0);
    let id = c.drawings()[0].id.clone();
    assert!(c.set_drawing_text(&id, "Breakout"));
    assert!(
        !c.set_drawing_text(&id, "Breakout"),
        "nothing to save again"
    );
    assert_eq!(c.history_depth(), (2, 0));
    c.undo();
    assert_eq!(c.drawings()[0].text.as_deref(), Some("Note"));
}

#[test]
fn the_oldest_change_drops_past_the_cap() {
    let mut c = chart();
    for k in 0..(MAX_UNDO + 5) {
        let x = 100.0 + (k % 50) as f64 * 5.0;
        segment(&mut c, (x, 200.0), (x + 20.0, 180.0));
    }
    assert_eq!(c.history_depth(), (MAX_UNDO, 0));
    while c.undo().redraw {}
    assert_eq!(c.drawings().len(), 5);
}

#[test]
fn paste_adds_a_selected_copy_five_bars_later_and_steps_on() {
    let mut c = chart();
    assert!(!c.copy_drawing());
    assert!(!c.paste_drawing());
    segment(&mut c, (200.0, 200.0), (400.0, 150.0));
    assert!(c.copy_drawing());
    assert!(c.paste_drawing());
    assert!(c.paste_drawing());
    let d = c.drawings();
    assert_eq!(d.len(), 3);
    assert_eq!(d[1].points[0].timestamp - d[0].points[0].timestamp, 5 * MIN);
    assert_eq!(d[2].points[0].timestamp - d[1].points[0].timestamp, 5 * MIN);
    assert_eq!(d[2].points[1].value, d[0].points[1].value);
    assert_eq!(c.selected_drawing(), Some(d[2].id.as_str()));
    assert_ne!(d[1].id, d[2].id);
    c.undo();
    assert_eq!(c.drawings().len(), 2);
    assert_eq!(c.selected_drawing(), None);
}

#[test]
fn keys_undo_redo_copy_and_paste_on_ctrl_and_cmd() {
    let mut c = chart();
    segment(&mut c, (200.0, 200.0), (400.0, 150.0));
    let r = c.key(&key("KeyZ", ctrl()));
    assert!(r.events.contains(&ChartEvent::Changed(ID)));
    assert!(c.drawings().is_empty());
    let cmd_shift = Modifiers {
        meta: true,
        shift: true,
        ..Modifiers::default()
    };
    c.key(&key("KeyZ", cmd_shift));
    assert_eq!(c.drawings().len(), 1);
    c.key(&key("KeyZ", ctrl()));
    c.key(&key("KeyY", ctrl()));
    assert_eq!(c.drawings().len(), 1);
    edit(&mut c, |d| d.selected = Some(d.list[0].id.clone()));
    c.key(&key("KeyC", ctrl()));
    let r = c.key(&key("KeyV", ctrl()));
    assert!(r.events.contains(&ChartEvent::Changed(ID)));
    assert_eq!(c.drawings().len(), 2);
    assert!(c.key(&key("KeyZ", Modifiers::default())).events.is_empty());
}
