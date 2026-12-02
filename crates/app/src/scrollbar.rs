//! The bar of a scroller as something the pointer can use.
//!
//! The painter draws the thumb inside `paint_node` and never made it a node, so a press on it fell
//! through to whatever was under it — in the note, the caret. The bar is a control: dragging the
//! thumb moves the content, a press on the track pages, and a shift press jumps to the spot. A
//! note does not scroll in the DOM (its truth is `top_block` + `scroll_px`), so every one of those
//! gestures ends in the same place: the tab, or the element's stored offset.

use crate::shell::{ScrollDrag, ScrollOwner};
use crate::{App, Frame};
use metamind_ui::dom::{Rail, RailPart};
use metamind_ui::NodeId;

/// Share of the box a press on the track pages, the same the wheel uses for a screen.
const PAGE: f32 = 0.9;

/// Who owns the scroll of `node` this frame. The note of a pane is a tab, not a DOM offset: the
/// frame names it by pane and tab, which outlive the rebuild; everything else scrolls by id.
fn owner_of(frame: &Frame, node: NodeId) -> Option<ScrollOwner> {
    if let Some(s) = frame.info.scrolled.iter().find(|s| s.view == node) {
        return Some(ScrollOwner::Note(s.pane, s.tab));
    }
    frame.dom.nodes.get(node).and_then(|n| n.el.id.clone()).map(ScrollOwner::Element)
}

/// Take the scroll of `owner` to `y`, in the note's own pixels or in the element's.
fn scroll_to(app: &mut App, frame: &Frame, owner: &ScrollOwner, y: f32, max: f32) {
    match owner {
        ScrollOwner::Note(pane, tab) => {
            if let Some(t) = app.pane_tab_mut(*pane, *tab) {
                if t.extent.total() > 0.0 {
                    t.scroll_to_offset(y);
                } else {
                    // A note nobody has measured yet has no heights to map a place to. The bar
                    // still has a ratio, so the drag lands on the block that ratio names, and
                    // the next frame — with heights — keeps the place exact.
                    let blocks = t.editor.buf.doc().blocks.len();
                    let f = if max > 0.0 { (y / max).clamp(0.0, 1.0) } else { 0.0 };
                    t.scroll_to_block(((f * blocks as f32) as usize).min(blocks.saturating_sub(1)));
                }
            }
        }
        ScrollOwner::Element(id) => {
            let max = frame.dom.by_id(id).map_or(max, |n| frame.dom.max_scroll(n));
            app.scrolls.insert(id.clone(), y.clamp(0.0, max));
        }
    }
}

/// The pane a bar belongs to, so pressing it also focuses that pane.
fn pane_of(frame: &Frame, node: NodeId) -> Option<usize> {
    frame.info.scrolled.iter().find(|s| s.view == node).map(|s| s.pane)
}

/// A press on a scrollbar, before the caret and before any pane takes it. Returns whether the
/// press was the bar's, so the caller stops.
pub fn press(app: &mut App, frame: &Frame, x: f32, y: f32, shift: bool) -> bool {
    let Some((rail, part)) = frame.dom.scroll_rail_at(x, y) else { return false };
    let Some(owner) = owner_of(frame, rail.node) else { return false };
    // A press on the bar is not the start of a double click of whatever was drawn under it.
    app.last_click = None;
    app.clicked_dragged = false;
    if let Some(p) = pane_of(frame, rail.node) {
        app.focus_pane(p);
    }
    let cur = frame.dom.nodes[rail.node].scroll_y;
    let (grab, target) = match part {
        // The thumb keeps where it was grabbed: grabbing its middle and moving two pixels moves
        // the note two pixels' worth, not half a viewport.
        RailPart::Thumb => {
            let grab = (y - rail.thumb.y).clamp(0.0, rail.thumb.h);
            (grab, frame.dom.scroll_for_thumb_y(&rail, y, grab))
        }
        // Shift jumps the thumb to the spot, which is how a long note is crossed in one press;
        // without it the press pages, and the thumb lands under the pointer so the drag that
        // usually follows keeps going from there.
        part => {
            let grab = rail.thumb.h / 2.0;
            let page = frame.dom.content_rect(rail.node).h * PAGE;
            let target = if shift {
                frame.dom.scroll_for_thumb_y(&rail, y, grab)
            } else if part == RailPart::Below {
                cur + page
            } else {
                cur - page
            };
            (grab, target)
        }
    };
    app.scroll_drag = Some(ScrollDrag { id: owner.clone(), grab });
    scroll_to(app, frame, &owner, target, rail.max);
    true
}

/// The pointer moved with the button held: the content follows the thumb.
pub fn drag(app: &mut App, frame: &Frame, y: f32) {
    let Some(d) = app.scroll_drag.clone() else { return };
    // The rail is measured again from this frame: the content grows as the note gets measured,
    // and a geometry frozen at the press would drift away from the pointer.
    let Some(node) = node_of(frame, &d.id) else { return };
    let Some(rail) = frame.dom.scroll_rail(node) else { return };
    let want = frame.dom.scroll_for_thumb_y(&rail, y, d.grab);
    scroll_to(app, frame, &d.id, want, rail.max);
}

/// The node a drag is moving, if the frame still has it.
fn node_of(frame: &Frame, owner: &ScrollOwner) -> Option<NodeId> {
    match owner {
        ScrollOwner::Note(pane, tab) => {
            frame.info.scrolled.iter().find(|s| s.pane == *pane && s.tab == *tab).map(|s| s.view)
        }
        ScrollOwner::Element(id) => frame.dom.by_id(id),
    }
}

/// The rail under the pointer, if any: what the hover of the window looks at to widen the thumb
/// and to hand out the cursor the bar earns by being a control.
pub fn rail_at(frame: &Frame, x: f32, y: f32) -> Option<Rail> {
    frame.dom.scroll_rail_at(x, y).map(|(rail, _)| rail)
}
