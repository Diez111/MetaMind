//! Split panes: the editor area as a tree of panes, each with its own tabs.
//!
//! The focused pane's tabs live in `App::tabs` and `App::active`, so code that works on "the
//! current tab" needs no knowledge of panes; the other panes keep theirs in `App::panes`.

use crate::shell::{App, Focus, Tab};
use editor_core::{Change, EditKind};
use serde_json::{json, Value};
use vault_core::fsio;

#[derive(Default)]
pub struct Pane {
    /// Empty for the focused pane, whose tabs are in `App::tabs`.
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// Panes in the same link group follow each other's active note.
    pub link: Option<u32>,
    /// Tabs shown side by side instead of one at a time.
    pub stacked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Layout {
    Leaf(usize),
    /// `row`: children side by side, else stacked. A split always has at least two children,
    /// and their ratios sum to 1.
    Split {
        row: bool,
        kids: Vec<(Layout, f32)>,
    },
}

/// A divider being dragged: the split at `path` (child indices from the root), between its
/// children `k` and `k + 1`, laid out in `rect`.
pub struct PaneDrag {
    pub path: Vec<usize>,
    pub k: usize,
    pub rect: metamind_ui::Rect,
}

fn insert_beside(node: &mut Layout, cur: usize, new: usize, row: bool) -> bool {
    match node {
        Layout::Leaf(i) if *i == cur => {
            *node = Layout::Split { row, kids: vec![(Layout::Leaf(cur), 0.5), (Layout::Leaf(new), 0.5)] };
            true
        }
        Layout::Leaf(_) => false,
        Layout::Split { row: r, kids } => {
            if *r == row {
                if let Some(k) = kids.iter().position(|(c, _)| *c == Layout::Leaf(cur)) {
                    let half = kids[k].1 / 2.0;
                    kids[k].1 = half;
                    kids.insert(k + 1, (Layout::Leaf(new), half));
                    return true;
                }
            }
            kids.iter_mut().any(|(c, _)| insert_beside(c, cur, new, row))
        }
    }
}

fn first_leaf(node: &Layout) -> usize {
    match node {
        Layout::Leaf(i) => *i,
        Layout::Split { kids, .. } => first_leaf(&kids[0].0),
    }
}

/// Remove leaf `i`, giving its space to a neighbour. Returns a leaf of that neighbour.
fn remove_leaf(node: &mut Layout, i: usize) -> Option<usize> {
    let Layout::Split { kids, .. } = node else { return None };
    if let Some(k) = kids.iter().position(|(c, _)| *c == Layout::Leaf(i)) {
        let (_, r) = kids.remove(k);
        let n = k.min(kids.len() - 1);
        kids[n].1 += r;
        let near = first_leaf(&kids[n].0);
        if kids.len() == 1 {
            *node = kids.pop().unwrap().0;
        }
        return Some(near);
    }
    kids.iter_mut().find_map(|(c, _)| remove_leaf(c, i))
}

fn renumber(node: &mut Layout, removed: usize) {
    match node {
        Layout::Leaf(i) if *i > removed => *i -= 1,
        Layout::Leaf(_) => {}
        Layout::Split { kids, .. } => kids.iter_mut().for_each(|(c, _)| renumber(c, removed)),
    }
}

fn node_at_mut<'a>(node: &'a mut Layout, path: &[usize]) -> Option<&'a mut Layout> {
    match (path.split_first(), node) {
        (None, node) => Some(node),
        (Some((&k, rest)), Layout::Split { kids, .. }) => node_at_mut(&mut kids.get_mut(k)?.0, rest),
        (Some(_), Layout::Leaf(_)) => None,
    }
}

fn leaves(node: &Layout, out: &mut Vec<usize>) {
    match node {
        Layout::Leaf(i) => out.push(*i),
        Layout::Split { kids, .. } => kids.iter().for_each(|(c, _)| leaves(c, out)),
    }
}

pub(crate) fn layout_json(node: &Layout) -> Value {
    match node {
        Layout::Leaf(i) => json!(i),
        Layout::Split { row, kids } => json!({
            "row": row,
            "kids": kids.iter().map(|(c, r)| json!([layout_json(c), r])).collect::<Vec<_>>(),
        }),
    }
}

fn parse_node(v: &Value) -> Option<Layout> {
    if let Some(i) = v.as_u64() {
        return Some(Layout::Leaf(i as usize));
    }
    let row = v.get("row")?.as_bool()?;
    let kids = v
        .get("kids")?
        .as_array()?
        .iter()
        .map(|k| {
            let [c, r] = k.as_array()?.as_slice() else { return None };
            Some((parse_node(c)?, r.as_f64().filter(|r| *r > 0.0)? as f32))
        })
        .collect::<Option<Vec<_>>>()?;
    (kids.len() >= 2).then_some(Layout::Split { row, kids })
}

/// A saved layout over panes `0..n`, if it uses each of them exactly once.
pub(crate) fn parse_layout(v: &Value, n: usize) -> Option<Layout> {
    let layout = parse_node(v)?;
    let mut seen = Vec::new();
    leaves(&layout, &mut seen);
    seen.sort_unstable();
    (seen == (0..n).collect::<Vec<_>>()).then_some(layout)
}

/// Bring `tab` to `text` with one edit covering the part that differs, so its cursor, folds
/// and undo history stay usable.
fn mirror_into(tab: &mut Tab, text: &str, now: u64) {
    let cur = tab.editor.buf.text();
    if cur == text {
        return;
    }
    let (a, b) = (cur.as_bytes(), text.as_bytes());
    let mut pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while !cur.is_char_boundary(pre) || !text.is_char_boundary(pre) {
        pre -= 1;
    }
    let room = a.len().min(b.len()) - pre;
    let mut suf = a.iter().rev().zip(b.iter().rev()).take(room).take_while(|(x, y)| x == y).count();
    while !cur.is_char_boundary(a.len() - suf) || !text.is_char_boundary(b.len() - suf) {
        suf -= 1;
    }
    let change = Change { start: pre, end: a.len() - suf, text: text[pre..b.len() - suf].to_string() };
    tab.editor.buf.apply(vec![change], None, EditKind::Typing, now);
    tab.refresh_folds();
}

impl App {
    /// The tabs and active tab index of pane `i`.
    pub fn pane_tabs(&self, i: usize) -> (&[Tab], usize) {
        if i == self.pane {
            (&self.tabs, self.active)
        } else {
            (&self.panes[i].tabs, self.panes[i].active)
        }
    }

    pub fn all_tabs(&self) -> impl Iterator<Item = &Tab> {
        self.tabs.iter().chain(self.panes.iter().flat_map(|p| p.tabs.iter()))
    }

    pub fn all_tabs_mut(&mut self) -> impl Iterator<Item = &mut Tab> {
        self.tabs.iter_mut().chain(self.panes.iter_mut().flat_map(|p| p.tabs.iter_mut()))
    }

    /// Set the note font size, scaling what every note already measured by the same factor. Called
    /// when the font size changes: the text grows at once and the scroll stays where it was,
    /// instead of the note jumping until the next measuring pass walks it.
    pub fn set_font_px(&mut self, px: f32) {
        let k = if self.font_px > 0.0 { px / self.font_px } else { 1.0 };
        if !k.is_finite() || k <= 0.0 { return; }
        self.font_px = px;
        for t in self.all_tabs_mut() {
            t.extent.rescale(k);
        }
    }

    /// Keep only the tabs, in every pane, for which `keep` holds.
    pub fn retain_tabs(&mut self, keep: impl Fn(&Tab) -> bool) {
        self.tabs.retain(&keep);
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        for p in &mut self.panes {
            p.tabs.retain(&keep);
            p.active = p.active.min(p.tabs.len().saturating_sub(1));
        }
    }

    fn swap_pane(&mut self, i: usize) {
        let old = self.pane;
        self.panes[old].tabs = std::mem::take(&mut self.tabs);
        self.panes[old].active = self.active;
        self.tabs = std::mem::take(&mut self.panes[i].tabs);
        self.active = self.panes[i].active;
        self.pane = i;
    }

    pub fn focus_pane(&mut self, i: usize) {
        if i == self.pane || i >= self.panes.len() {
            return;
        }
        self.swap_pane(i);
        self.show_graph = false;
        self.show_canvas = false;
        self.show_base = false;
        self.focus = Focus::Editor;
    }

    /// Run `f` with pane `i` holding `App::tabs`, then put the focused pane back.
    pub(crate) fn in_pane<R>(&mut self, i: usize, f: impl FnOnce(&mut App) -> R) -> R {
        let back = self.pane;
        self.swap_pane(i);
        let r = f(self);
        self.swap_pane(back);
        r
    }

    /// Why the focused pane cannot be split right now, in the words the menus show. `None`
    /// means it can: a split copies the note in front into a pane of its own, so one tab is
    /// enough — what is missing is a note to copy, or a window that can hold a second pane.
    pub fn split_blocked(&self) -> Option<&'static str> {
        if self.is_popped(self.pane) {
            return Some("Solo en la ventana principal");
        }
        self.tab().is_none().then_some("Abrí una nota primero")
    }

    /// Why there is no pane to close: a single pane fills the window and there is nothing to
    /// hand its space to.
    pub fn close_pane_blocked(&self) -> Option<&'static str> {
        (self.panes.len() < 2).then_some("Ya hay un solo panel")
    }

    /// Why `command` cannot run in the state the app is in. Separate from `disabled_by`, which
    /// answers for a core plugin that is off: this is a command with nothing to act on.
    pub fn blocked(&self, command: &str) -> Option<&'static str> {
        match command {
            "workspace:split-vertical" | "workspace:split-horizontal" => self.split_blocked(),
            "workspace:close-pane" => self.close_pane_blocked(),
            _ => None,
        }
    }

    /// Open the active note in a new pane to the right of (`row`) or below the focused one.
    pub fn split(&mut self, row: bool) {
        if let Some(why) = self.split_blocked() {
            self.notice = Some(why.to_string());
            return;
        }
        let Some(t) = self.tab() else { return };
        let mut tab = Tab::new(t.path.clone(), &t.editor.buf.text(), t.stamp, t.vim.is_some());
        tab.mode = t.mode;
        tab.top_block = t.top_block;
        tab.scroll_px = t.scroll_px;
        let sels = t.editor.buf.sels.clone();
        let new = self.panes.len();
        self.panes.push(Pane::default());
        insert_beside(&mut self.layout, self.pane, new, row);
        self.focus_pane(new);
        self.tabs.push(tab);
        self.active = 0;
        self.init_new_tab();
        if let Some(t) = self.tabs.last_mut() {
            t.editor.buf.set_sels(sels);
        }
    }

    /// Close the focused pane, its tabs going with it. Saving comes first, tab by tab, and the
    /// pane stays open when one of them cannot be saved or is pinned: a close that loses what
    /// was written is not a close. The space goes to a neighbour, as when its last tab closes.
    pub fn close_pane(&mut self) {
        if let Some(why) = self.close_pane_blocked() {
            self.notice = Some(why.to_string());
            return;
        }
        for i in (0..self.tabs.len()).rev() {
            self.close_tab(i);
        }
        if !self.tabs.is_empty() {
            self.notice = Some(
                "El panel sigue abierto: tiene pestañas ancladas o cambios que no se pudieron guardar"
                    .to_string(),
            );
            return;
        }
        self.sync_panes();
    }

    /// Close pane `i` from its own tab bar: the pane takes the focus before it goes, so the
    /// window never keeps the keyboard in a pane that is no longer there.
    pub fn close_pane_at(&mut self, i: usize) {
        if i >= self.panes.len() {
            return;
        }
        self.focus_pane(i);
        self.close_pane();
    }

    /// Close panes left without tabs: a pane in its own window always, a pane of the main
    /// window while another remains there.
    fn prune_panes(&mut self) {
        loop {
            let mut main = Vec::new();
            leaves(&self.layout, &mut main);
            let empty = |i: usize| self.pane_tabs(i).0.is_empty() && (self.is_popped(i) || main.len() > 1);
            let Some(i) = (0..self.panes.len()).find(|&i| empty(i)) else { break };
            let near = if self.is_popped(i) {
                self.popouts.retain(|p| p.1 != i);
                None
            } else {
                remove_leaf(&mut self.layout, i)
            };
            if self.pane == i {
                let to = near.unwrap_or_else(|| self.main_pane());
                self.focus_pane(to);
            }
            self.panes.remove(i);
            renumber(&mut self.layout, i);
            let popped = self.popouts.iter_mut().map(|p| &mut p.1);
            for p in [&mut self.pane, &mut self.last_main].into_iter().chain(popped) {
                if *p > i {
                    *p -= 1;
                }
            }
        }
    }

    pub fn is_popped(&self, pane: usize) -> bool {
        self.popouts.iter().any(|p| p.1 == pane)
    }

    /// The pane shown in window `id`.
    pub fn window_pane(&self, id: u32) -> Option<usize> {
        self.popouts.iter().find(|p| p.0 == id).map(|p| p.1)
    }

    /// The main window's pane to focus when that window is.
    fn main_pane(&self) -> usize {
        let mut main = Vec::new();
        leaves(&self.layout, &mut main);
        if main.contains(&self.last_main) {
            self.last_main
        } else {
            first_leaf(&self.layout)
        }
    }

    /// A window got the keyboard: focus its pane (`None` is the main window).
    pub fn focus_window(&mut self, id: Option<u32>) {
        let to = match id {
            Some(id) => match self.window_pane(id) {
                Some(p) => p,
                None => return,
            },
            None if self.is_popped(self.pane) => self.main_pane(),
            None => return,
        };
        if !self.is_popped(self.pane) {
            self.last_main = self.pane;
        }
        self.focus_pane(to);
    }

    /// Move the active tab into a pane of its own, shown in a new window.
    pub fn move_to_window(&mut self) {
        if self.tab().is_none() {
            self.notice = Some("Abre una nota para moverla a una ventana nueva".to_string());
            return;
        }
        let tab = self.tabs.remove(self.active);
        self.active = self.active.min(self.tabs.len().saturating_sub(1));
        let new = self.panes.len();
        self.panes.push(Pane::default());
        self.popouts.push((self.next_popout, new));
        self.next_popout += 1;
        if !self.is_popped(self.pane) {
            self.last_main = self.pane;
        }
        self.focus_pane(new);
        self.tabs.push(tab);
        self.active = 0;
    }

    /// Window `id` was closed: its pane goes back into the main window, beside the pane focused
    /// there last, so no tab is lost.
    pub fn dock_window(&mut self, id: u32) {
        let Some(k) = self.popouts.iter().position(|p| p.0 == id) else { return };
        let (_, p) = self.popouts.remove(k);
        let at = self.main_pane();
        insert_beside(&mut self.layout, at, p, true);
    }

    /// The layout with every window's pane docked, as the next start shows it.
    pub(crate) fn docked_layout(&self) -> Layout {
        let mut layout = self.layout.clone();
        let at = self.main_pane();
        for &(_, p) in &self.popouts {
            insert_beside(&mut layout, at, p, true);
        }
        layout
    }

    /// Link the focused pane with pane `j`: from then on each follows the other's active note.
    pub fn link_pane(&mut self, j: usize) {
        if j >= self.panes.len() || j == self.pane {
            return;
        }
        let next = self.panes.iter().filter_map(|p| p.link).max().map_or(0, |m| m + 1);
        let group = self.panes[j].link.or(self.panes[self.pane].link).unwrap_or(next);
        self.panes[j].link = Some(group);
        self.panes[self.pane].link = Some(group);
        self.followed = None;
    }

    pub fn unlink_pane(&mut self) {
        let p = self.pane;
        self.panes[p].link = None;
    }

    /// Show `rel` in the active tab of the focused pane, replacing the note there unless pinned.
    fn show_in_tab(&mut self, rel: &str) {
        let old = self.active;
        let replace = self.tabs.get(old).is_some_and(|t| !t.pinned);
        let before = self.tabs.len();
        self.open_note_inner(rel, false);
        if replace && self.tabs.len() > before {
            self.close_tab(old);
        }
    }

    fn follow_links(&mut self) {
        let cur = self.tab().map(|t| t.path.clone());
        if cur == self.followed {
            return;
        }
        self.followed = cur.clone();
        let (Some(path), Some(group)) = (cur, self.panes[self.pane].link) else { return };
        for j in 0..self.panes.len() {
            if j == self.pane || self.panes[j].link != Some(group) {
                continue;
            }
            let shown = self.panes[j].tabs.get(self.panes[j].active).map(|t| t.path.as_str());
            if shown.is_some_and(|p| !p.eq_ignore_ascii_case(&path)) {
                self.in_pane(j, |a| a.show_in_tab(&path));
            }
        }
    }

    /// Copy edits of the focused note into the same note open in other panes.
    fn mirror_edits(&mut self) {
        let Some(t) = self.tabs.get(self.active) else { return };
        let key = (t.path.clone(), t.editor.buf.version);
        if self.mirrored.as_ref() == Some(&key) {
            return;
        }
        let others = self.panes.iter().flat_map(|p| &p.tabs).any(|o| o.path.eq_ignore_ascii_case(&t.path));
        let (text, stamp, saved, edited) =
            (t.editor.buf.text(), t.stamp, !t.editor.buf.is_modified(), t.last_edit_ms);
        self.mirrored = Some(key);
        if !others {
            return;
        }
        let now = fsio::now_ms();
        let path = &self.mirrored.as_ref().unwrap().0;
        for o in self.panes.iter_mut().flat_map(|p| &mut p.tabs).filter(|o| o.path.eq_ignore_ascii_case(path))
        {
            mirror_into(o, &text, now);
            o.last_edit_ms = edited;
            if saved {
                o.stamp = stamp;
                o.editor.buf.mark_saved();
            }
        }
    }

    /// After `path` was saved as `text`: copies of it in other panes are saved too.
    pub(crate) fn saved_elsewhere(&mut self, path: &str, text: &str, stamp: vault_core::fsio::Stamp) {
        for o in self.panes.iter_mut().flat_map(|p| &mut p.tabs).filter(|o| o.path.eq_ignore_ascii_case(path))
        {
            if o.editor.buf.text() == text {
                o.stamp = stamp;
                o.editor.buf.mark_saved();
            }
        }
    }

    /// Once a frame: drop empty panes, follow links, and mirror edits.
    pub(crate) fn sync_panes(&mut self) {
        self.prune_panes();
        self.follow_links();
        self.mirror_edits();
    }

    pub fn toggle_stacked(&mut self) {
        let p = self.pane;
        self.panes[p].stacked = !self.panes[p].stacked;
    }

    /// Scroll the active tab of an unfocused pane.
    pub(crate) fn scroll_pane(&mut self, i: usize, lines: f32) {
        let active = self.panes.get(i).map_or(0, |p| p.active);
        self.scroll_tab(i, active, lines);
    }

    /// Scroll tab `tab` of pane `i` by `lines` wheel lines.
    pub(crate) fn scroll_tab(&mut self, i: usize, tab: usize, lines: f32) {
        // Touchpads send many small deltas, which already move smoothly; a wheel notch is
        // eased in.
        let smooth = lines.abs() >= 1.5 && !self.reduced_motion;
        if let Some(t) = self.pane_tab_mut(i, tab) {
            t.scroll_by(lines * crate::shell::SCROLL_LINE, smooth);
        }
    }

    /// Tab `tab` of pane `i`, if both still exist: a frame can outlive the pane a note was in.
    pub(crate) fn pane_tab(&self, i: usize, tab: usize) -> Option<&Tab> {
        let tabs = if i == self.pane { &self.tabs } else { &self.panes.get(i)?.tabs };
        tabs.get(tab)
    }

    pub(crate) fn pane_tab_mut(&mut self, i: usize, tab: usize) -> Option<&mut Tab> {
        let tabs = if i == self.pane { &mut self.tabs } else { &mut self.panes.get_mut(i)?.tabs };
        tabs.get_mut(tab)
    }

    pub(crate) fn pane_drag_to(&mut self, x: f32, y: f32) {
        let (Some(d), layout) = (&self.pane_drag, &mut self.layout) else { return };
        let Some(Layout::Split { row, kids }) = node_at_mut(layout, &d.path) else { return };
        if d.k + 1 >= kids.len() {
            return;
        }
        let f = if *row { (x - d.rect.x) / d.rect.w.max(1.0) } else { (y - d.rect.y) / d.rect.h.max(1.0) };
        let before: f32 = kids[..d.k].iter().map(|k| k.1).sum();
        let pair = kids[d.k].1 + kids[d.k + 1].1;
        let min = 0.05f32.min(pair / 2.0);
        let a = (f - before).clamp(min, pair - min);
        kids[d.k].1 = a;
        kids[d.k + 1].1 = pair - a;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(row: bool, kids: Vec<Layout>) -> Layout {
        let r = 1.0 / kids.len() as f32;
        Layout::Split { row, kids: kids.into_iter().map(|k| (k, r)).collect() }
    }

    #[test]
    fn splitting_the_same_way_adds_a_sibling() {
        let mut l = Layout::Leaf(0);
        insert_beside(&mut l, 0, 1, true);
        insert_beside(&mut l, 1, 2, true);
        let Layout::Split { row: true, kids } = &l else { panic!("{l:?}") };
        assert_eq!(kids.iter().map(|k| k.0.clone()).collect::<Vec<_>>(), [0, 1, 2].map(Layout::Leaf));
        assert_eq!(kids.iter().map(|k| k.1).collect::<Vec<_>>(), [0.5, 0.25, 0.25]);
    }

    #[test]
    fn splitting_the_other_way_nests() {
        let mut l = Layout::Leaf(0);
        insert_beside(&mut l, 0, 1, true);
        insert_beside(&mut l, 1, 2, false);
        let want = split(true, vec![Layout::Leaf(0), split(false, vec![Layout::Leaf(1), Layout::Leaf(2)])]);
        assert_eq!(l, want);
    }

    #[test]
    fn removing_a_leaf_collapses_its_split_and_keeps_ratios_whole() {
        let mut l = split(true, vec![Layout::Leaf(0), split(false, vec![Layout::Leaf(1), Layout::Leaf(2)])]);
        assert_eq!(remove_leaf(&mut l, 1), Some(2));
        renumber(&mut l, 1);
        assert_eq!(l, split(true, vec![Layout::Leaf(0), Layout::Leaf(1)]));
        assert_eq!(remove_leaf(&mut l, 0), Some(1));
        assert_eq!(l, Layout::Leaf(1));
    }

    #[test]
    fn layout_round_trips_and_rejects_bad_leaves() {
        let l = split(true, vec![Layout::Leaf(1), split(false, vec![Layout::Leaf(0), Layout::Leaf(2)])]);
        let v = layout_json(&l);
        assert_eq!(parse_layout(&v, 3), Some(l));
        assert_eq!(parse_layout(&v, 4), None);
        assert_eq!(parse_layout(&json!({"row": true, "kids": [[0, 1.0]]}), 1), None);
    }

    #[test]
    fn mirroring_replaces_only_the_changed_middle() {
        let mut t = Tab::new("a.md".into(), "héllo wörld", Default::default(), false);
        t.editor.buf.set_sels(vec![editor_core::Sel::cursor(13)]);
        mirror_into(&mut t, "héllo, wörld", 0);
        assert_eq!(t.editor.buf.text(), "héllo, wörld");
        assert_eq!(t.editor.buf.sels[0].head, 14);
        assert!(t.editor.buf.is_modified());
    }
}
