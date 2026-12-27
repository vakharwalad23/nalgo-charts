use super::*;
use crate::chart::Modifiers;
use crate::plugin::{Hooks, Plugin};

macro_rules! counter {
    ($name:ident, $id:expr) => {
        // Counts up with each change and down with each undo
        #[derive(Debug, Default)]
        struct $name {
            count: usize,
            undone: usize,
        }

        impl $name {
            fn change(&mut self, chart: &mut Chart) {
                self.count += 1;
                self.undone = 0;
                chart.note_change($id);
            }
        }

        impl Plugin for $name {
            fn id(&self) -> &'static str {
                $id
            }

            fn hooks(&self) -> Hooks {
                Hooks::default()
            }

            fn undo(&mut self, _: &mut Chart) -> Response {
                if self.count == 0 {
                    return Response::default();
                }
                self.count -= 1;
                self.undone += 1;
                Response::redraw()
            }

            fn redo(&mut self, _: &mut Chart) -> Response {
                if self.undone == 0 {
                    return Response::default();
                }
                self.count += 1;
                self.undone -= 1;
                Response::redraw()
            }
        }
    };
}
counter!(Lines, "lines");
counter!(Notes, "notes");

fn chart() -> Chart {
    Chart::new("1m", 60_000)
        .with(Lines::default())
        .with(Notes::default())
}

fn counts(c: &Chart) -> (usize, usize) {
    let lines = c.plugin::<Lines>().map_or(0, |p| p.count);
    (lines, c.plugin::<Notes>().map_or(0, |p| p.count))
}

fn line(c: &mut Chart) {
    c.with_plugin(Lines::change);
}

fn note(c: &mut Chart) {
    c.with_plugin(Notes::change);
}

#[test]
fn changes_of_two_plugins_undo_in_the_order_they_came() {
    let mut c = chart();
    line(&mut c);
    note(&mut c);
    line(&mut c);
    assert_eq!((counts(&c), c.history_depth()), ((2, 1), (3, 0)));
    let after = |c: &mut Chart| {
        assert!(c.undo().redraw);
        counts(c)
    };
    assert_eq!(
        [after(&mut c), after(&mut c), after(&mut c)],
        [(1, 1), (1, 0), (0, 0)]
    );
    assert!(!c.undo().redraw);
    assert!(c.redo().redraw && c.redo().redraw);
    assert_eq!((counts(&c), c.history_depth()), ((1, 1), (2, 1)));
    note(&mut c);
    assert!(!c.redo().redraw, "a new change ends what could be redone");
    assert_eq!(counts(&c), (1, 2));
}

#[test]
fn a_plugin_that_forgets_its_changes_leaves_those_of_the_others() {
    let mut c = chart();
    line(&mut c);
    note(&mut c);
    line(&mut c);
    c.forget_changes("lines");
    assert_eq!(c.history_depth(), (1, 0));
    assert!(c.undo().redraw);
    assert_eq!(counts(&c), (2, 0));
    assert!(!c.undo().redraw);
}

#[test]
fn only_the_newest_changes_are_kept() {
    let mut c = chart();
    for _ in 0..MAX_UNDO + 5 {
        line(&mut c);
    }
    assert_eq!(c.history_depth(), (MAX_UNDO, 0));
    while c.undo().redraw {}
    assert_eq!(counts(&c), (5, 0));
}

#[test]
fn the_usual_keys_undo_and_redo() {
    let mut c = chart();
    line(&mut c);
    let mut press = |code: &str, shift, meta| {
        c.key(&Key {
            code: code.into(),
            modifiers: Modifiers {
                shift,
                meta,
                ..Modifiers::default()
            },
            repeat: false,
        });
        counts(&c).0
    };
    assert_eq!(press("KeyZ", false, false), 1, "not without Ctrl or Cmd");
    assert_eq!(press("KeyZ", false, true), 0);
    assert_eq!(press("KeyZ", true, true), 1);
    assert_eq!(press("KeyZ", false, true), 0);
    assert_eq!(press("KeyY", false, true), 1);
}
