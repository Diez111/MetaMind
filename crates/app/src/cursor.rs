//! What the pointer looks like over a spot of the window.
//!
//! The window used to know two icons: an arrow, and a hand when the spot had an action. A divider
//! that resizes, text that takes a caret and a thumb that drags are three different promises, and
//! the shape of the pointer is the cheapest way to make them before the click. This module is the
//! one place that answers it, from the same geometry the press reads: the bar's rail, the divider
//! handle and the note's view, never a guess from the class of a node.

use crate::shell::App;
use crate::Frame;
use metamind_ui::dom::Dom;

/// What a press at a spot would do, said with the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cursor {
    #[default]
    Default,
    /// Text a press puts a caret in.
    Text,
    /// Something a press acts on: a button, a row, a link, a diagram.
    Pointer,
    /// A divider that drags left and right: a column edge or the edge of a sidebar.
    EwResize,
    /// A divider that drags up and down: the edge of a row.
    NsResize,
    /// The thumb of a scrollbar, at rest.
    Grab,
    /// The thumb of a scrollbar, held by the pointer.
    Grabbing,
}

/// Which way a divider drags, read off the handle that was hit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Axis {
    Columns,
    Rows,
}

/// The divider under `(x, y)`, if any. The handle is a node of its own (`.sidebar-resize-handle`,
/// `.workspace-leaf-resize-handle`), so this walks up from the hit and names the drag it starts.
fn divider(dom: &Dom, x: f32, y: f32) -> Option<Axis> {
    let mut cur = dom.hit(x, y);
    while let Some(id) = cur {
        let n = &dom.nodes[id];
        if let Some(a) = n.el.action.as_deref() {
            if a.starts_with("side-resize:") {
                return Some(Axis::Columns);
            }
            if a.starts_with("pane-resize:") {
                // The handle's class names the line it draws: `mod-vertical` divides columns.
                let vertical = n.el.classes.iter().any(|c| c == "mod-vertical");
                return Some(if vertical { Axis::Columns } else { Axis::Rows });
            }
        }
        cur = n.parent;
    }
    None
}

/// Whether `(x, y)` lands on the note's text: the editor node and everything inside it.
fn over_text(frame: &Frame, x: f32, y: f32) -> bool {
    let Some(ed) = frame.info.editor else { return false };
    let mut cur = frame.dom.hit(x, y);
    while let Some(id) = cur {
        if id == ed {
            return true;
        }
        cur = frame.dom.nodes[id].parent;
    }
    false
}

impl App {
    /// The pointer this frame's geometry asks for, with the action the hover found.
    ///
    /// The order is the cascade a press takes: the bar held beats everything, a divider beats the
    /// text under it, the bar beats the note's own caret, and an action beats plain text.
    pub fn cursor_at(&self, frame: &Frame, x: f32, y: f32) -> Cursor {
        self.judge(frame, x, y, self.hover_action.as_deref())
    }

    /// The pointer while a button is held. `hover` does not run during a drag, so whatever action
    /// the pointer was over when it pressed is stale: the text under it is the truth.
    pub fn cursor_while_dragging(&self, frame: &Frame, x: f32, y: f32) -> Cursor {
        self.judge(frame, x, y, None)
    }

    fn judge(&self, frame: &Frame, x: f32, y: f32, action: Option<&str>) -> Cursor {
        if self.scroll_drag.is_some() {
            return Cursor::Grabbing;
        }
        if let Some(axis) = divider(&frame.dom, x, y) {
            return match axis {
                Axis::Columns => Cursor::EwResize,
                Axis::Rows => Cursor::NsResize,
            };
        }
        if frame.dom.scroll_rail_at(x, y).is_some() {
            return Cursor::Grab;
        }
        if action.is_some() {
            return Cursor::Pointer;
        }
        if over_text(frame, x, y) {
            return Cursor::Text;
        }
        Cursor::Default
    }
}
