use crate::canvas::{Canvas, Rect};
use crate::color::Rgba;
use crate::select::Selection;

enum Change {
    None,
    Region(Rect, Vec<Rgba>),
    Whole(Canvas),
}

struct Entry {
    label: String,
    change: Change,
    sel: Option<Option<Selection>>,
}

impl Entry {
    fn bytes(&self) -> usize {
        let c = match &self.change {
            Change::None => 0,
            Change::Region(_, v) => v.len() * 4,
            Change::Whole(c) => c.pixels().len() * 4,
        };
        let s = match &self.sel {
            Some(Some(s)) => s.img.pixels().len() * 5,
            _ => 0,
        };
        c + s + 64
    }
}

pub const UNDO_LIMIT_STEPS: usize = 200;
pub const UNDO_LIMIT_BYTES: usize = 768 * 1024 * 1024;

pub struct Doc {
    pub canvas: Canvas,
    base: Canvas,
    sel: Option<Selection>,
    sel_base: Option<Selection>,
    sel_changed: bool,
    whole: bool,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    bytes: usize,
    pub revision: u64,
}

impl Doc {
    pub fn new(w: i32, h: i32, bg: Rgba) -> Doc {
        Doc::from_canvas(Canvas::new(w, h, bg))
    }

    pub fn from_canvas(mut canvas: Canvas) -> Doc {
        canvas.take_touched();
        canvas.mark_display(canvas.bounds());
        let base = canvas.clean_clone();
        Doc { canvas, base, sel: None, sel_base: None, sel_changed: false, whole: false, undo: Vec::new(), redo: Vec::new(), bytes: 0, revision: 0 }
    }

    pub fn sel(&self) -> Option<&Selection> {
        self.sel.as_ref()
    }

    pub fn sel_mut(&mut self) -> Option<&mut Selection> {
        self.sel_changed = true;
        self.sel.as_mut()
    }

    pub fn set_sel(&mut self, s: Option<Selection>) {
        self.sel_changed = true;
        self.sel = s;
    }

    pub fn take_sel(&mut self) -> Option<Selection> {
        self.sel_changed = true;
        self.sel.take()
    }

    pub fn settle_selection(&mut self) {
        self.sel_base = self.sel.clone();
        self.sel_changed = false;
    }

    pub fn replace_canvas(&mut self, c: Canvas) {
        self.canvas = c;
        self.canvas.take_touched();
        self.canvas.mark_display(self.canvas.bounds());
        self.whole = true;
    }

    pub fn has_pending(&self) -> bool {
        self.whole || self.sel_changed || self.canvas.touched().is_some()
    }

    pub fn revert(&mut self) {
        if self.whole {
            self.canvas = self.base.clean_clone();
            self.canvas.mark_display(self.canvas.bounds());
            self.whole = false;
        } else if let Some(r) = self.canvas.take_touched() {
            let data = self.base.read_rect(r);
            self.canvas.write_rect(r, &data);
            self.canvas.take_touched();
        }
        if self.sel_changed {
            self.sel = self.sel_base.clone();
            self.sel_changed = false;
        }
    }

    pub fn commit(&mut self, label: &str) -> bool {
        let change = if self.whole {
            self.whole = false;
            self.canvas.take_touched();
            let before = std::mem::replace(&mut self.base, self.canvas.clean_clone());
            Change::Whole(before)
        } else if let Some(r) = self.canvas.take_touched() {
            let before = self.base.read_rect(r);
            let after = self.canvas.read_rect(r);
            if before == after {
                Change::None
            } else {
                self.base.write_rect(r, &after);
                self.base.take_touched();
                self.base.take_dirty();
                Change::Region(r, before)
            }
        } else {
            Change::None
        };
        let sel = if self.sel_changed {
            self.sel_changed = false;
            if self.sel == self.sel_base {
                None
            } else {
                let old = std::mem::replace(&mut self.sel_base, self.sel.clone());
                Some(old)
            }
        } else {
            None
        };
        if matches!(change, Change::None) && sel.is_none() {
            return false;
        }
        let e = Entry { label: label.to_string(), change, sel };
        self.bytes += e.bytes();
        self.undo.push(e);
        for r in self.redo.drain(..) {
            self.bytes = self.bytes.saturating_sub(r.bytes());
        }
        while self.undo.len() > UNDO_LIMIT_STEPS || (self.bytes > UNDO_LIMIT_BYTES && self.undo.len() > 1) {
            let old = self.undo.remove(0);
            self.bytes = self.bytes.saturating_sub(old.bytes());
        }
        self.revision += 1;
        true
    }

    fn swap_entry(&mut self, e: &mut Entry) {
        match &mut e.change {
            Change::None => {}
            Change::Region(r, data) => {
                self.canvas.swap_rect(*r, data);
                let now = self.canvas.read_rect(*r);
                self.base.write_rect(*r, &now);
                self.base.take_touched();
                self.base.take_dirty();
            }
            Change::Whole(c) => {
                std::mem::swap(&mut self.canvas, c);
                self.canvas.mark_display(self.canvas.bounds());
                self.base = self.canvas.clean_clone();
            }
        }
        self.canvas.take_touched();
        if let Some(s) = &mut e.sel {
            std::mem::swap(&mut self.sel, s);
            self.sel_base = self.sel.clone();
        }
        self.revision += 1;
    }

    pub fn undo(&mut self) -> Option<String> {
        self.revert();
        let mut e = self.undo.pop()?;
        self.swap_entry(&mut e);
        let label = e.label.clone();
        self.redo.push(e);
        Some(label)
    }

    pub fn redo(&mut self) -> Option<String> {
        self.revert();
        let mut e = self.redo.pop()?;
        self.swap_entry(&mut e);
        let label = e.label.clone();
        self.undo.push(e);
        Some(label)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }

    pub fn clear_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.bytes = 0;
    }

    pub fn flattened(&self, key: Option<Rgba>) -> Canvas {
        let mut c = self.canvas.clean_clone();
        if let Some(s) = &self.sel {
            if s.floating {
                s.stamp(&mut c, key);
            }
        }
        c.take_touched();
        c.take_dirty();
        c
    }
}
