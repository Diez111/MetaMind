//! MetMind application library: state, commands, view construction and headless rendering.

pub mod ai;
pub mod ai_tools;
pub mod anim;
pub mod attach;
pub mod bases;
pub mod baseview;
pub mod calendar;
pub mod calendarview;
pub mod canvasview;
pub mod cli;
pub mod clipboard;
pub mod dashboard;
pub mod dataview;
pub mod datetime;
pub mod editing;
pub mod excalidraw;
pub mod cursor;
pub mod excalidrawview;
pub mod finance;
pub mod gantt;
pub mod graphview;
pub mod icon;
pub mod icons;
pub mod instance;
pub mod kanbanview;
pub mod mcp;
pub mod media;
pub mod mentions;
pub mod menu;
pub mod ospref;
pub mod panes;
pub mod pdf;
pub mod pen;
pub mod plugins;
pub mod popover;
pub mod posters;
pub mod properties;
pub mod recent;
pub mod rich;
pub mod scrollbar;
pub mod session;
pub mod settings;
pub mod shell;
pub mod spell;
pub mod split;
pub mod suggest;
pub mod templates;
pub mod update;
pub mod uri;
pub mod video;
pub mod view;
pub mod welcome;
pub mod workspaces;
pub mod youtube;
pub mod youtube_thumb;

pub use shell::{App, Key};

use metamind_ui::{Dom, Fonts, Pixmap};
use std::time::{Duration, Instant};

/// How long after a press the next one still counts as its second half.
pub const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// The band at the top and bottom of the note where a selection drag scrolls by itself, and how
/// far each frame moves it. A mouse held still against the edge is how a reader crosses a long
/// note without letting go of the text.
pub const AUTOSCROLL_BAND: f32 = 24.0;
pub const AUTOSCROLL_STEP: f32 = 24.0;
/// Limits of the full-screen diagram's zoom, as a multiple of the fit its box gives it.
pub const MIN_DIAGRAM_ZOOM: f32 = 0.4;
pub const MAX_DIAGRAM_ZOOM: f32 = 4.0;

/// The scrollbar colour the theme asks for (`--scrollbar-thumb`), so the bar of the note and
/// the bar of a modal are painted alike and follow the scheme.
pub(crate) fn scrollbar_thumb(dom: &Dom) -> Option<theme_engine::Color> {
    dom.nodes.first()?.computed.var("--scrollbar-thumb").and_then(|v| theme_engine::parse_color(&v))
}

/// One rendered frame and the information needed to map input back onto it.
pub struct Frame {
    pub dom: Dom,
    pub info: view::ViewInfo,
    /// Where the editor caret is, for placing the input method's candidate window.
    pub caret: Option<metamind_ui::Rect>,
    /// What the rasterizer repainted for this frame: empty means the window already showed it.
    pub damage: metamind_ui::Damage,
}

/// One wheel event, as the device and the keyboard handed it over.
#[derive(Clone, Copy, Debug, Default)]
pub struct WheelInput {
    /// Vertical distance, in wheel lines: a notch is three, a trackpad a fraction of one.
    pub lines: f32,
    /// Horizontal distance, same unit. A trackpad's own axis, or a wheel with Shift held.
    pub h_lines: f32,
    /// Pixel-precise input from a trackpad or a smooth-scrolling mouse.
    pub precise: bool,
    pub shift: bool,
    pub alt: bool,
    /// Ctrl (or Cmd): on a board this zooms about the pointer instead of scrolling it.
    pub ctrl: bool,
}

/// Build, style, lay out and paint the window into `pixmap`.
pub fn render(app: &mut App, fonts: &mut Fonts, pixmap: &mut Pixmap, scale: f32) -> Frame {
    render_window(app, fonts, pixmap, scale, None)
}

/// Like `render`, for a window: `solo` is the pane a pop-out window shows alone.
pub fn render_window(
    app: &mut App,
    fonts: &mut Fonts,
    pixmap: &mut Pixmap,
    scale: f32,
    solo: Option<usize>,
) -> Frame {
    let t = Instant::now();
    app.pump_plugins();
    app.refresh_derived();
    app.animate_changes();
    app.busy_tick();
    app.video_tick(std::time::Instant::now());
    app.scale = scale;
    app.step_scrolls();
    app.window_w = pixmap.width() as f32 / scale;
    app.window_h = pixmap.height() as f32 / scale;
    // The sidebars follow the window shape: they close when it turns compact and come back when
    // it grows again. A pop-out is its own window, on a shape of its own: its width says nothing
    // about the window that holds the sidebars, so it does not steer the shell.
    if solo.is_none() {
        app.sync_compact();
    }
    // The dashboard reads the vault: refresh it once per frame, before the tree is built, and only
    // when the notes or the day actually changed.
    let rev = crate::dataview::revision(app);
    app.dash.refresh(&app.store, rev);
    // Posters decode off the drawing thread; while one is in flight the loop keeps drawing so the
    // card shows the frame as soon as it lands.
    if app.posters.poll() || app.posters.busy() {
        app.anims.start("poster", 500.0);
    }
    // What the notes are worth is measured before the tree is built: the room the view leaves for
    // the blocks it is not drawing is part of the scroll, and the limit comes from the note.
    view::measure_notes(app, fonts);
    let (mut dom, info) = view::build(app, pixmap.height() as f32 / scale, solo);
    // What the frame asked for is asked now, outside the immutable borrow the tree is built with.
    let wanted: Vec<_> = app.poster_queue.borrow_mut().drain(..).collect();
    for (path, rel, stamp) in wanted {
        app.posters.request(path, rel, stamp);
    }
    let env = app.env();
    dom.style(&app.theme, env);
    dom.scrollbar_thumb = scrollbar_thumb(&dom);
    dom.layout(fonts, pixmap.width() as f32 / scale, pixmap.height() as f32 / scale);
    // The box the over-window overlays live in, once it has been laid out: the workspace, with
    // the status bar already out of it. The video player asks for a frame that fits it.
    if let Some(ws) = info.workspace.and_then(|n| dom.nodes.get(n)) {
        app.video_area = (ws.rect.w, ws.rect.h);
    }
    // How wide the note column really is, for the things sized before layout (a video poster):
    // the editor's own box, which is the room a block has before the note's inner padding.
    if let Some(w) = info.editor.and_then(|n| dom.nodes.get(n)).map(|n| n.rect.w) {
        if w > 0.0 {
            app.editor_w = w;
        }
    }
    // The column each note got, so the measuring pass of the next frame measures the heights of
    // that column and no other: a split gives each pane its own width.
    app.note_widths.clear();
    for &(pane, _, ed) in &info.panes {
        if let Some(w) = ed.and_then(|n| dom.nodes.get(n)).map(|n| n.rect.w).filter(|w| *w > 0.0) {
            let tab = if pane == app.pane { app.active } else { app.panes.get(pane).map_or(0, |p| p.active) };
            app.note_widths.insert((pane, tab), w);
        }
    }
    for &(pane, tab, _, ed) in &info.stack {
        if let Some(w) = ed.and_then(|n| dom.nodes.get(n)).map(|n| n.rect.w).filter(|w| *w > 0.0) {
            app.note_widths.insert((pane, tab), w);
        }
    }
    if let Some(w) = info.editor.and_then(|n| dom.nodes.get(n)).map(|n| n.rect.w).filter(|w| *w > 0.0) {
        app.note_widths.insert((app.pane, app.active), w);
    }
    view::scroll_views(app, &mut dom, &info);
    // The suggestion and the composing text sit at the caret, which is only known after layout.
    let caret = view::caret_rect(app, &dom, &info, fonts);
    let mut preedit = None;
    if let Some(caret) = caret.filter(|_| app.suggest.is_some() || !app.preedit.is_empty()) {
        view::add_suggest(app, &mut dom, caret, pixmap.height() as f32 / scale);
        preedit = view::add_preedit(app, &mut dom, &info, caret);
        dom.style(&app.theme, env);
        dom.layout(fonts, pixmap.width() as f32 / scale, pixmap.height() as f32 / scale);
    }
    // The list of an open dropdown is a layer of the settings panel: it is placed after the first
    // layout, when its control has a rectangle, and laid out again so its own rows have one.
    if app.settings.as_ref().is_some_and(|s| s.menu.is_some()) {
        // The control the list belongs to is brought into sight first: a list anchored to a row
        // that is scrolled out of the panel lands in the middle of nowhere.
        let w = pixmap.width() as f32 / scale;
        let h = pixmap.height() as f32 / scale;
        if let (Some(anchor), Some(view)) = (dom.by_id("sm-anchor"), dom.by_id("settings-content")) {
            let (a, v) = (dom.nodes[anchor].rect, dom.nodes[view].rect);
            if a.y + a.h > v.y + v.h || a.y < v.y {
                let dy = if a.y < v.y { a.y - v.y - 8.0 } else { a.y + a.h - (v.y + v.h) + 8.0 };
                let want = (dom.nodes[view].scroll_y + dy).clamp(0.0, dom.max_scroll(view));
                app.scrolls.insert("settings-content".to_string(), want);
                dom.nodes[view].scroll_y = want;
                dom.layout(fonts, w, h);
            }
        }
        view::settings_menu(app, &mut dom, fonts, w, h);
        dom.style(&app.theme, env);
        dom.layout(fonts, w, h);
    }
    icons::paint(&mut dom);
    // The bar the pointer is on widens once the frame that owns it is laid out: the hover was
    // measured on the previous frame's geometry, and a bar that moved with its content is a
    // different bar.
    dom.scrollbar_hot = app.scroll_hover.filter(|&n| dom.scroll_rail(n).is_some());
    view::add_carets(app, &mut dom, &info, fonts);
    if let Some(id) = preedit {
        view::mark_preedit(app, &mut dom, id, fonts);
    }
    view::add_graph(app, &mut dom, &info);
    canvasview::add_canvas(app, &mut dom, &info);
    kanbanview::add_kanban(app, &mut dom, &info, fonts);
    rich::paint(&mut dom, &info.rich, &info.inline, fonts);
    excalidraw::paint(&mut dom, &info.exc, fonts, app.dark);
    excalidrawview::add_exc(app, &mut dom, &info, fonts);
    let mut scene = dom.paint();
    // The tab indicator is measured from the boxes the tab bar got, so it is the one mark that
    // cannot be built before layout. It goes last: it sits on the line that closes the bar.
    if let Some(cmd) = view::tab_indicator(app, &dom, &info) {
        scene.cmds.push(cmd);
    }
    let clear = dom.nodes[0].style.background;
    let damage = metamind_ui::render_damaged(scene, fonts, pixmap, scale, clear, &mut app.damage);
    app.last_frame_us = t.elapsed().as_micros() as u64;
    Frame { dom, info, caret, damage }
}

/// The open pane of a drawn frame, without the tab bar and sidebars, at the pixmap's resolution.
pub fn pane_image(frame: &Frame, pixmap: &Pixmap, scale: f32) -> Result<Pixmap, String> {
    let has = |n: &metamind_ui::dom::Node, c: &str| n.el.classes.iter().any(|x| x == c);
    let nodes = &frame.dom.nodes;
    let root = nodes
        .iter()
        .position(|n| has(n, "workspace-leaf") && has(n, "mod-active"))
        .ok_or("no hay ningún panel abierto")?;
    let r = nodes[root..].iter().find(|n| has(n, "view-content")).ok_or("no hay ningún panel abierto")?.rect;
    let (x0, y0) = ((r.x * scale).round().max(0.0), (r.y * scale).round().max(0.0));
    let x1 = ((r.x + r.w) * scale).round().min(pixmap.width() as f32);
    let y1 = ((r.y + r.h) * scale).round().min(pixmap.height() as f32);
    metamind_ui::IntRect::from_ltrb(x0 as i32, y0 as i32, x1 as i32, y1 as i32)
        .and_then(|rect| pixmap.clone_rect(rect))
        .ok_or_else(|| "el panel no está visible".to_string())
}

impl App {
    /// Finish Copy screenshot with the frame just drawn.
    pub fn copy_screenshot(&mut self, frame: &Frame, pixmap: &Pixmap, scale: f32) {
        self.screenshot = false;
        let copied = pane_image(frame, pixmap, scale).and_then(|pm| {
            if self.system_clipboard {
                clipboard::set_image(&pm)
            } else {
                Err("el portapapeles del sistema está desactivado".to_string())
            }
        });
        self.notice = Some(match copied {
            Ok(()) => "Captura de pantalla copiada".to_string(),
            Err(e) => format!("No se pudo copiar la captura de pantalla: {e}"),
        });
    }

    /// Left click at window coordinates. Two presses in the same spot within [`DOUBLE_CLICK`]
    /// are a double click, which is what swaps a diagram between its drawing and its source.
    pub fn click(&mut self, frame: &Frame, fonts: &mut Fonts, x: f32, y: f32, shift: bool) {
        // A board shown full screen is a modal of its own: a click outside its box leaves it,
        // and a click inside belongs to the board.
        if self.exc_fullscreen && self.exc_active() && !self.exc_rect(frame).is_some_and(|r| r.contains(x, y))
        {
            self.exc_fullscreen = false;
            self.last_click = None;
            return;
        }
        let now = Instant::now();
        // A chain of presses is counted, not just paired: one puts the caret, the second takes a
        // word and the third a paragraph, all inside the same 400 ms and 4 px.
        let near = self.last_click.is_some_and(|(t, (px, py))| {
            !self.clicked_dragged
                && now.saturating_duration_since(t) <= DOUBLE_CLICK
                && (x - px).abs() <= 4.0
                && (y - py).abs() <= 4.0
        });
        let count = if near { self.click_count.saturating_add(1) } else { 1 };
        self.click_count = if count > 3 { 1 } else { count };
        self.last_click = Some((now, (x, y)));
        self.clicked_dragged = false;
        self.autoscroll = None;
        // Held down here: the frame marks the node under it `:active` until the button comes up.
        self.press_at = Some((x, y));
        // A double click opens what it lands on; the third press of a chain belongs to the
        // selection underneath, and does not toggle the thing it opened back. A double click that
        // was consumed ends the chain: the next press starts a new one, which is what the reader
        // doing two pairs in the same spot means.
        if self.click_count == 2 && self.double_click(frame, x, y) {
            self.last_click = None;
            self.click_count = 0;
            return;
        }
        // A click outside the player's box gives the note its video back, the way the diagram
        // overlay closes on a click on its backdrop. The card keeps its own clicks: pressing it
        // plays or pauses, pressing a control does what the control says.
        if self.leave_video_overlay(frame, x, y) {
            return;
        }
        if self.menu_click(frame, x, y) {
            return;
        }
        // The bar of a scroller is a control of its own: it takes the press before the pane does,
        // so grabbing the thumb of an unfocused panel moves that panel and not the caret.
        if crate::scrollbar::press(self, frame, x, y, shift) {
            return;
        }
        if !self.press_pane(frame, x, y) || !self.press_stack(frame, x, y) {
            return;
        }
        if let Some((_, a)) = frame.dom.action_at(x, y).filter(|(_, a)| a.starts_with("suggest:")) {
            let a = a.to_string();
            return self.run(&a);
        }
        self.suggest = None;
        self.hover_preview = None;
        if let Some((node, action)) = frame.dom.action_at(x, y) {
            // A click that lands on the veil only because it grazed the panel -- a row cut in half
            // by the bottom of the page, a value that runs past its field -- is a click meant for
            // the panel: it closes the open list and keeps the window, with everything typed into
            // it. Only a click clearly outside the panel takes the settings window away.
            let veil = frame.dom.nodes[node].el.classes.iter().any(|c| c == "modal-container");
            let action = if veil && action == "settings:close" && grazes_settings_panel(&frame.dom, x, y) {
                "settings:veil".to_string()
            } else {
                action.to_string()
            };
            if action == "mermaid:zoom" {
                // The block's source is kept with the item that paints it; the full-screen view
                // re-renders the same diagram with the width of the window.
                let src = frame.info.rich.iter().find(|it| it.node == node).and_then(|it| match &it.kind {
                    crate::rich::Kind::Mermaid(src) => Some(src.clone()),
                    _ => None,
                });
                if let Some(src) = src {
                    self.open_diagram_zoom(src);
                }
                return;
            }
            if action == "mermaid:zoom-close" {
                self.close_diagram_zoom();
                return;
            }
            if action == "plot:zoom" {
                let src = frame.info.rich.iter().find(|it| it.node == node).and_then(|it| match &it.kind {
                    crate::rich::Kind::Plot(src) => Some(src.clone()),
                    _ => None,
                });
                if let Some(src) = src {
                    self.plot_zoom = Some(src);
                }
                return;
            }
            if action == "plot:zoom-close" {
                self.plot_zoom = None;
                return;
            }
            if action == "mermaid:drag" {
                // A press on the diagram itself grabs it: the overlay is dragged from here, and
                // the click never reaches the backdrop that would close it.
                self.diagram_drag = Some(((x, y), self.diagram_zoom_pan));
                return;
            }
            if action == "video:scrub" {
                self.video.scrub_press(frame.dom.nodes[node].rect, x);
                return;
            }
            if !action.starts_with("prop:") && !action.starts_with("settings:") {
                self.commit_prop_edit();
            }
            if !action.starts_with("graph:edit:") && !action.starts_with("graph:insert:") {
                self.graph_end_edit();
            }
            if action != "backlinks:edit-filter" {
                self.backlinks_editing = false;
            }
            // The filter field of a board keeps the keyboard only for its own controls: clicking
            // anywhere else (the clear button included) gives it back without clearing it.
            if !matches!(action.as_str(), "kanban:filter" | "kanban:filter-clear")
                && !action.starts_with("kanban:filter-set")
            {
                if let Some(v) = &mut self.kanban_view {
                    v.blur_filter();
                }
            }
            if action != "ai:focus-input" {
                self.ai.editing = false;
            }
            if matches!(action.as_str(), "file-explorer:sort-menu" | "ai:profile-menu") {
                let r = frame.dom.nodes[node].rect;
                if action == "file-explorer:sort-menu" {
                    self.sort_menu(r.x, r.y + r.h);
                } else {
                    self.ai_profile_menu(r.x, r.y + r.h);
                }
                return;
            }
            if let Some(side) = action.strip_prefix("side-resize:") {
                let left = side == "left";
                let width = if left { self.left_w } else { self.right_w };
                self.side_drag = Some(shell::SideDrag { left, start_x: x, width });
                return;
            }
            if let Some((k, path)) = action.strip_prefix("pane-resize:").and_then(|a| a.split_once(':')) {
                let path = path.split('.').filter_map(|i| i.parse().ok()).collect();
                let parent = frame.dom.nodes[node].parent;
                if let (Ok(k), Some(p)) = (k.parse(), parent) {
                    let rect = frame.dom.nodes[p].rect;
                    self.pane_drag = Some(split::PaneDrag { path, k, rect });
                }
                return;
            }
            if let Some(key) = action.strip_prefix("graph:slider:") {
                return self.graph_slider_press(key, frame.dom.nodes[node].rect, x);
            }
            let el = &frame.dom.nodes[node].el;
            if el.classes.iter().any(|c| c == "nav-file-title" || c == "nav-folder-title") {
                let source = action.split_once(':').map_or("", |(_, p)| p).to_string();
                let start = (x, y);
                self.explorer_drag =
                    Some(shell::ExplorerDrag { source, action, start, moving: false, target: None });
                return;
            }
            return self.run(&action);
        }
        // The copilot sheet and the ⋮ menu cover the workspace in a compact window, so a press on
        // their blank space is theirs: it is not a caret in the note they hide, nor a pan of a
        // graph behind it, and it does not take the keyboard away from the field being written.
        // The controls inside them answered through their actions above. A sheet still sliding out
        // is drawn and still covers what it hides.
        if over_sheet(frame, x, y) {
            return;
        }
        self.graph_end_edit();
        self.backlinks_editing = false;
        if let Some(v) = &mut self.kanban_view {
            v.blur_filter();
        }
        self.ai.editing = false;
        if self.prompt.is_some() {
            return self.run("prompt:dismiss");
        }
        if let (Some(rect), Some(g)) = (graph_rect(frame), &mut self.graph_view) {
            if rect.contains(x, y) {
                g.press(&rect, x, y);
            }
            return;
        }
        if self.canvas_click(frame, x, y) {
            return;
        }
        if self.kanban_click(frame, fonts, x, y) {
            return;
        }
        if self.exc_click(frame, x, y) {
            return;
        }
        if let Some(off) = view::offset_at(&frame.dom, &frame.info, fonts, x, y) {
            self.focus = shell::Focus::Editor;
            // Two presses take the word under the pointer and three the paragraph: the press that
            // lands inside it is a way of pointing at the whole thing.
            let range = match self.click_count {
                2 if !shift => self.tab().map(|t| t.editor.word_range(off)),
                3 if !shift => self.tab().map(|t| t.editor.para_range(off)),
                _ => None,
            };
            if let Some(t) = self.tab_mut() {
                let sel = match range {
                    Some((a, b)) => editor_core::Sel::new(a, b),
                    None => {
                        let anchor = if shift { t.editor.buf.sels[0].anchor } else { off };
                        editor_core::Sel::new(anchor, off)
                    }
                };
                t.editor.buf.set_sels(vec![sel]);
            }
        }
    }

    /// What a double click does, wherever it lands: a diagram swaps between its drawing and its
    /// source, and a board edits the text under the pointer. In the note the swap is the block's,
    /// in the full-screen view it is the view's, so the second press of a click that just opened
    /// the view belongs to the block it came from. Returns whether it was a double click of ours.
    pub fn double_click(&mut self, frame: &Frame, x: f32, y: f32) -> bool {
        if self.exc_active() && self.exc_double_click(frame, x, y) {
            return true;
        }
        if self.kanban_active() && self.kanban_double_click(frame, x, y) {
            return true;
        }
        let note = self.tabs.get(self.active).map(|t| t.path.clone()).unwrap_or_default();
        let fresh = self.diagram_zoom_since.is_some_and(|t| t.elapsed() <= DOUBLE_CLICK);
        // A diagram drawn in the note, or the source a previous double click left there.
        let mut note_block = frame
            .info
            .rich
            .iter()
            .find(|it| {
                matches!(it.kind, crate::rich::Kind::Mermaid(_))
                    && frame.dom.nodes[it.node].rect.contains(x, y)
            })
            .and_then(|it| frame.info.blocks.iter().find(|b| b.node == it.node))
            .map(|b| b.src_start);
        if note_block.is_none() {
            note_block = frame
                .info
                .blocks
                .iter()
                .find(|b| b.display.contains("```mermaid") && frame.dom.nodes[b.node].rect.contains(x, y))
                .map(|b| b.src_start);
        }
        // Inside a view that was already open, the double click is the view's own.
        if self.diagram_zoom.is_some() && !fresh {
            self.diagram_zoom_source = !self.diagram_zoom_source;
            return true;
        }
        let Some(start) = note_block else { return false };
        let key = (note, start);
        if !self.mermaid_source.remove(&key) {
            self.mermaid_source.insert(key);
        }
        // The block now shows its own source; the view it opened on the first press goes away.
        if self.diagram_zoom.is_some() {
            self.close_diagram_zoom();
        }
        true
    }

    /// Open the full-screen view of a diagram, from the note block that holds it.
    pub fn open_diagram_zoom(&mut self, src: String) {
        self.diagram_zoom = Some(src);
        self.diagram_zoom_pan = (0.0, 0.0);
        self.diagram_zoom_scale = 1.0;
        self.diagram_zoom_source = false;
        self.diagram_zoom_since = Some(Instant::now());
    }

    /// Close the full-screen diagram and forget how it was left.
    pub fn close_diagram_zoom(&mut self) {
        self.diagram_zoom = None;
        self.diagram_zoom_pan = (0.0, 0.0);
        self.diagram_zoom_scale = 1.0;
        self.diagram_zoom_source = false;
        self.diagram_zoom_since = None;
        self.diagram_drag = None;
    }

    /// Show the player over the window, or back in its note. The decoder is asked for a frame that
    /// fits the workspace, so the picture is as sharp as the box allows.
    pub fn set_video_fullscreen(&mut self, on: bool) {
        if !self.video.is_open() {
            self.video_fullscreen = false;
            return;
        }
        self.video_fullscreen = on;
        self.fit_video_overlay();
    }

    /// Ask the decoder for a frame that fits the box the overlay really has: the workspace of the
    /// last frame (the status bar is already out of it), less the air the card keeps around
    /// itself and its control row. A frame sized to the window instead is what used to push the
    /// controls past the bottom edge of the modal.
    pub fn fit_video_overlay(&mut self) {
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        let cap = if self.video_fullscreen {
            let area = if self.video_area.0 > 0.0 && self.video_area.1 > 0.0 {
                self.video_area
            } else {
                // The first frame of the overlay has no layout of its own yet.
                (self.window_w.max(240.0), self.window_h.max(160.0))
            };
            crate::video::overlay_cap(area, scale)
        } else {
            ((640.0 * scale) as u32, (360.0 * scale) as u32)
        };
        self.video.set_cap(cap);
    }

    /// A press in a pane other than the focused one focuses it first. Returns whether the press
    /// should go on: only tab bar actions do, as the rest of that pane was laid out unfocused.
    pub(crate) fn press_pane(&mut self, frame: &Frame, x: f32, y: f32) -> bool {
        // A sheet covers the workspace: a press on its pixels belongs to the sheet, and taking
        // the focus to the pane that happens to be behind it would swallow the press.
        if over_sheet(frame, x, y) {
            return true;
        }
        let hit = frame.info.panes.iter().find(|(_, leaf, _)| frame.dom.nodes[*leaf].rect.contains(x, y));
        let Some(&(p, ..)) = hit.filter(|(p, ..)| *p != self.pane) else { return true };
        self.focus_pane(p);
        frame.dom.action_at(x, y).is_some_and(|(_, a)| {
            ["tab:", "close-tab:", "toggle-pin:", "pane-close:"].iter().any(|t| a.starts_with(t))
                || a == "file-explorer:new-file"
        })
    }

    /// A press on a stacked tab other than the active one makes it active first. Returns whether
    /// the press should go on, as for `press_pane`.
    pub(crate) fn press_stack(&mut self, frame: &Frame, x: f32, y: f32) -> bool {
        let hit = frame.info.stack.iter().find(|e| frame.dom.nodes[e.2].rect.contains(x, y));
        let Some(&(_, tab, ..)) = hit.filter(|e| e.0 == self.pane && e.1 != self.active) else { return true };
        self.run(&format!("tab:{tab}"));
        frame
            .dom
            .action_at(x, y)
            .is_some_and(|(_, a)| ["close-tab:", "toggle-pin:"].iter().any(|t| a.starts_with(t)))
    }

    /// Extend the selection while dragging with the button held.
    pub fn drag(&mut self, frame: &Frame, fonts: &mut Fonts, x: f32, y: f32) {
        self.clicked_dragged = true;
        // A bar held by the pointer keeps it until the button comes up: the content follows the
        // thumb, not the caret.
        if self.scroll_drag.is_some() {
            return crate::scrollbar::drag(self, frame, y);
        }
        if let Some(((sx, sy), (px, py))) = self.diagram_drag {
            // The diagram follows the pointer from where it was grabbed.
            self.diagram_zoom_pan = (px + (x - sx), py + (y - sy));
            return;
        }
        if self.pane_drag.is_some() {
            return self.pane_drag_to(x, y);
        }
        if self.side_drag.is_some() {
            return self.side_drag_to(x);
        }
        if self.explorer_drag.is_some() {
            return self.explorer_drag_to(frame, x, y);
        }
        if self.video.scrub_drag(x) {
            return;
        }
        if self.graph_slider_drag(x) {
            return;
        }
        if let (Some(rect), Some(g)) = (graph_rect(frame), &mut self.graph_view) {
            return g.drag(&rect, x, y);
        }
        if self.canvas_drag(frame, x, y) {
            return;
        }
        if self.kanban_drag(frame, x, y) {
            return;
        }
        if self.exc_drag(frame, x, y) {
            return;
        }
        if let Some(off) = view::offset_at(&frame.dom, &frame.info, fonts, x, y) {
            if let Some(t) = self.tab_mut() {
                let anchor = t.editor.buf.sels[0].anchor;
                t.editor.buf.set_sels(vec![editor_core::Sel::new(anchor, off)]);
            }
        }
        // A selection dragged against the edge of the note keeps going on its own: the pointer
        // stays where it is and the note moves under it, a frame at a time, until it lets go.
        self.autoscroll = self.autoscroll_at(frame, x, y);
    }

    /// Where the pointer is parked when a selection drag reached the edge of the note: inside the
    /// editor and within a band of its top or bottom.
    fn autoscroll_at(&self, frame: &Frame, x: f32, y: f32) -> Option<(f32, f32)> {
        let r = frame.dom.nodes[frame.info.editor?].rect;
        if x < r.x || x > r.x + r.w {
            return None;
        }
        let near_top = y >= r.y && y < r.y + AUTOSCROLL_BAND;
        let near_bottom = y > r.y + r.h - AUTOSCROLL_BAND && y <= r.y + r.h;
        (near_top || near_bottom).then_some((x, y))
    }

    /// Move the head of the selection to the parked pointer. Runs before the scroll of each frame,
    /// so the block it lands on is the one the last frame drew there.
    pub fn autoscroll_extend(&mut self, frame: &Frame, fonts: &mut Fonts) {
        let Some((x, y)) = self.autoscroll else { return };
        let Some(off) = view::offset_at(&frame.dom, &frame.info, fonts, x, y) else { return };
        if let Some(t) = self.tab_mut() {
            let anchor = t.editor.buf.sels[0].anchor;
            t.editor.buf.set_sels(vec![editor_core::Sel::new(anchor, off)]);
        }
    }

    /// Scroll the note under a parked selection drag. Returns whether it moved, so the window keeps
    /// drawing while the pointer sits still; at the end of the note the drag ends itself.
    pub fn autoscroll_step(&mut self, frame: &Frame) -> bool {
        let Some((_, y)) = self.autoscroll else { return false };
        let Some(ed) = frame.info.editor else {
            self.autoscroll = None;
            return false;
        };
        // The same numbers the note's bar is drawn from: the whole height of the text, the box it
        // shows in, and where the view is. The extent is behind them while a note is still being
        // measured, and a gesture cannot wait for that.
        let (total, box_h, cur) = {
            let n = &frame.dom.nodes[ed];
            (n.content_h, n.rect.h, n.scroll_y)
        };
        let down = y > frame.dom.nodes[ed].rect.y + box_h - AUTOSCROLL_BAND;
        let limit = (total - box_h).max(0.0);
        if (down && cur >= limit - 0.5) || (!down && cur <= 0.5) {
            self.autoscroll = None;
            return false;
        }
        let lines = if down { AUTOSCROLL_STEP } else { -AUTOSCROLL_STEP } / crate::shell::SCROLL_LINE;
        self.scroll_editor(lines);
        true
    }

    /// Mouse wheel. `lines` is positive when scrolling down.
    pub fn wheel(&mut self, frame: &Frame, x: f32, y: f32, lines: f32) {
        self.wheel_mod(frame, x, y, WheelInput { lines, ..WheelInput::default() });
    }

    /// Mouse wheel with Ctrl (or Cmd) held: on a board this zooms about the pointer instead of
    /// scrolling it.
    pub fn ctrl_wheel(&mut self, frame: &Frame, x: f32, y: f32, lines: f32) {
        self.wheel_mod(frame, x, y, WheelInput { lines, ctrl: true, ..WheelInput::default() });
    }

    /// A wheel event with everything the device and the modifier keys said about it.
    pub fn wheel_input(&mut self, frame: &Frame, x: f32, y: f32, input: WheelInput) {
        self.wheel_mod(frame, x, y, input);
    }

    fn wheel_mod(&mut self, frame: &Frame, x: f32, y: f32, input: WheelInput) {
        let (lines, ctrl) = (input.lines, input.ctrl);
        // A menu or a link preview that is open under the pointer scrolls: the wheel is how a list
        // longer than the window is read, and closing the very thing under the pointer is how it
        // used to answer.
        if self.menu.is_some() {
            if self.wheel_overlay(frame, "menu", lines, x, y) {
                return;
            }
            self.menu = None;
        }
        if self.hover_preview.is_some() {
            if self.wheel_overlay(frame, "hover-popover", lines, x, y) {
                return;
            }
            self.hover_preview = None;
        }
        // A sideways swipe that no surface can use is not a vertical scroll: doing nothing is the
        // honest answer, and it is what stops a two-finger flick from jumping a note.
        if lines == 0.0 {
            return;
        }
        if self.exc_wheel(frame, x, y, lines, ctrl) {
            return;
        }
        if self.kanban_wheel(frame, x, y, lines, input.shift) {
            return;
        }
        if self.diagram_zoom.is_some() {
            // Wheel over the full-screen diagram zooms it, around its centre.
            let step = (-lines / 6.0).exp();
            self.diagram_zoom_scale =
                (self.diagram_zoom_scale * step).clamp(MIN_DIAGRAM_ZOOM, MAX_DIAGRAM_ZOOM);
            return;
        }
        if let (Some(rect), Some(g)) = (graph_rect(frame), &mut self.graph_view) {
            if rect.contains(x, y) && !in_graph_panel(frame, x, y) {
                return g.wheel(&rect, x, y, lines / 3.0);
            }
        }
        if self.canvas_wheel(frame, x, y, lines) {
            return;
        }
        let Some(node) = frame.dom.scroller_at(x, y) else { return };
        if Some(node) == frame.info.editor {
            return self.scroll_editor(lines);
        }
        if let Some(&(p, ..)) = frame.info.panes.iter().find(|e| e.2 == Some(node)) {
            return self.scroll_pane(p, lines);
        }
        if let Some(&(p, tab, ..)) = frame.info.stack.iter().find(|e| e.3 == Some(node)) {
            return self.scroll_tab(p, tab, lines);
        }
        if let Some(id) = frame.dom.nodes[node].el.id.clone() {
            let cur = frame.dom.nodes[node].scroll_y;
            self.scrolls.insert(id, (cur + lines * 40.0).clamp(0.0, frame.dom.max_scroll(node)));
        }
    }

    /// Scroll the overlay element `id` when the pointer is over it. Returns whether the wheel was
    /// its, so the caller leaves it open instead of tearing it down under the pointer.
    fn wheel_overlay(&mut self, frame: &Frame, id: &str, lines: f32, x: f32, y: f32) -> bool {
        let Some(node) = frame.dom.by_id(id) else { return false };
        if !frame.dom.nodes[node].rect.contains(x, y) {
            return false;
        }
        let cur = frame.dom.nodes[node].scroll_y;
        let max = frame.dom.max_scroll(node);
        let to = (cur + lines * crate::shell::SCROLL_LINE).clamp(0.0, max);
        // Nothing to scroll is still the overlay's wheel: it stays open.
        self.scrolls.insert(id.to_string(), to);
        true
    }

    /// Middle click: closes the tab under the pointer, or grabs a board.
    pub fn middle_click(&mut self, frame: &Frame, x: f32, y: f32) {
        self.menu = None;
        if self.exc_active() {
            self.exc_middle_press(frame, x, y);
            return;
        }
        if !self.press_pane(frame, x, y) {
            return;
        }
        let Some((_, action)) = frame.dom.action_at(x, y) else { return };
        // The middle button of an editor opens in a split, the way it does everywhere: a note of
        // the explorer or of a search result, or the note of the tab under the pointer.
        if let Some(rel) = action.strip_prefix("open:") {
            let rel = rel.to_string();
            if self.tab().is_some_and(|t| t.path != rel) {
                self.run("workspace:split-vertical");
                self.open_note(&rel);
                return;
            }
        }
        // The middle button on a *tab* closes it, the way a browser does: a split is what the
        // middle button opens on a link, not on the tab that link is already in.
        if let Some(i) = action.strip_prefix("tab:") {
            if i.parse::<usize>().is_ok() {
                let cmd = format!("close-tab:{i}");
                self.run(&cmd);
                return;
            }
        }
        match action {
            "graph:focus" => self.run("graph:close"),
            "canvas:focus" => self.run("canvas:close"),
            "base:focus" => self.run("base:close"),
            a => {
                if let Some(i) = a.strip_prefix("close-tab:") {
                    let cmd = format!("close-tab:{i}");
                    self.run(&cmd);
                }
            }
        }
    }

    /// The left button was released.
    pub fn release(&mut self) {
        self.autoscroll = None;
        self.press_at = None;
        if self.scroll_drag.take().is_some() {
            return;
        }
        if self.diagram_drag.take().is_some() {
            return;
        }
        if self.video.scrub_release() {
            return;
        }
        if self.pane_drag.take().is_some() {
            return;
        }
        if self.side_drag.take().is_some() {
            return;
        }
        if let Some(d) = self.explorer_drag.take() {
            match (d.moving, d.target) {
                (false, _) => self.run(&d.action),
                (true, Some(folder)) => self.move_into(&d.source, &folder),
                (true, None) => {}
            }
            return;
        }
        if self.graph_slider_release() {
            return;
        }
        if let Some(kind) = self.graph_view.as_mut().and_then(graphview::GraphView::release) {
            self.graph_clicked(kind);
        }
        self.canvas_release();
        self.exc_release();
        self.kanban_release();
    }

    /// Drop every gesture the pointer may be holding.
    ///
    /// A window that loses the focus does not get the button-up: the drag would outlive it and the
    /// next move — in another window — would keep dragging an element nobody is holding. Ending
    /// them here is what makes alt-tab, a lock screen and a lost window harmless. The board drags
    /// commit through their own `*_release`, which is the same place the button-up lands.
    pub fn cancel_gestures(&mut self) {
        self.scroll_drag = None;
        self.diagram_drag = None;
        self.pane_drag = None;
        self.side_drag = None;
        self.explorer_drag = None;
        self.clicked_dragged = false;
        self.last_click = None;
        self.video.scrub_release();
        self.graph_slider_release();
        // The node the pointer was on is not activated: a lost focus is not a click.
        if let Some(g) = self.graph_view.as_mut() {
            g.release();
        }
        self.canvas_release();
        self.exc_release();
        self.kanban_release();
    }

    /// The pointer left the window: what it was hovering is not under it any more, and a bar left
    /// widened would stay widened over a spot nobody is pointing at.
    pub fn pointer_left(&mut self) {
        self.hover_action = None;
        self.hover_at = None;
        self.press_at = None;
        self.scroll_hover = None;
        self.tip = None;
    }

    /// The pointer moved with no button held. Returns true when the frame must be redrawn.
    pub fn hover(&mut self, frame: &Frame, x: f32, y: f32) -> bool {
        // The bar is not a node: it is drawn by the painter, so the pointer has to find it by
        // geometry. While it is on the bar it widens, and the hint under the window says what it
        // does — otherwise the only affordance the bar has is that it exists.
        let rail = crate::scrollbar::rail_at(frame, x, y).map(|r| r.node);
        let rail_changed = rail != self.scroll_hover;
        self.scroll_hover = rail;
        self.hover_at = Some((x, y));
        let action = if rail.is_some() {
            Some("scroll:drag".to_string())
        } else {
            frame.dom.action_at(x, y).map(|(_, a)| a.to_string())
        };
        let changed = action != self.hover_action;
        self.hover_action = action;
        // A menu row under the pointer is the row the arrows would be on: one highlight, not two.
        if let Some(i) = self.hover_action.as_deref().and_then(|a| a.strip_prefix("menu:")) {
            if let (Ok(i), Some(m)) = (i.parse::<usize>(), &mut self.menu) {
                m.selected = Some(i);
            }
        }
        let graph = match (graph_rect(frame), &mut self.graph_view) {
            (Some(rect), Some(g)) => {
                // Over the settings panel no node is hovered.
                let x = if in_graph_panel(frame, x, y) { f32::NEG_INFINITY } else { x };
                g.hover_at(&rect, x, y)
            }
            _ => false,
        };
        let kanban = self.kanban_hover(x, y);
        graph || kanban || changed || rail_changed
    }
}

impl App {
    /// Track a sidebar edge drag: the sidebar grows or shrinks by how far the pointer moved from
    /// where it was grabbed, within the limits a sidebar has.
    pub(crate) fn side_drag_to(&mut self, x: f32) {
        let Some(d) = self.side_drag else { return };
        let delta = x - d.start_x;
        let w = if d.left { d.width + delta } else { d.width - delta };
        let w = w.clamp(shell::SIDE_W_MIN, shell::SIDE_W_MAX);
        if d.left {
            self.left_w = w;
        } else {
            self.right_w = w;
        }
    }

    /// Close the over-window player when a press fell outside its card, the way a press on the
    /// diagram overlay's backdrop closes that one. Returns whether it closed.
    fn leave_video_overlay(&mut self, frame: &Frame, x: f32, y: f32) -> bool {
        if !self.video_fullscreen || player_at(frame, x, y) {
            return false;
        }
        self.set_video_fullscreen(false);
        true
    }

    /// Track an explorer drag: past a few pixels it becomes a move, aimed at the folder
    /// under the pointer, the folder of the file under it, or the root on empty space.
    fn explorer_drag_to(&mut self, frame: &Frame, x: f32, y: f32) {
        let Some(d) = &mut self.explorer_drag else { return };
        if !d.moving && (x - d.start.0).abs().max((y - d.start.1).abs()) < 4.0 {
            return;
        }
        d.moving = true;
        let inside = frame.dom.by_id("files").is_some_and(|n| frame.dom.nodes[n].rect.contains(x, y));
        let folder = inside.then(|| match frame.dom.action_at(x, y) {
            Some((_, a)) if a.starts_with("toggle-folder:") => a["toggle-folder:".len()..].to_string(),
            Some((_, a)) if a.starts_with("open:") => {
                vault_core::path::parent(&a["open:".len()..]).to_string()
            }
            _ => String::new(),
        });
        let src = d.source.as_str();
        let nested = |f: &str| f == src || f.starts_with(&format!("{src}/"));
        d.target = folder.filter(|f| !nested(f) && f != vault_core::path::parent(src));
    }
}

fn in_graph_panel(frame: &Frame, x: f32, y: f32) -> bool {
    frame.info.graph_panel.is_some_and(|n| frame.dom.nodes[n].rect.contains(x, y))
}

/// Whether the point is inside one of the sheets that cover the workspace (the copilot and the
/// ⋮ menu). What they paint is theirs: the pane behind those pixels is not the target.
fn over_sheet(frame: &Frame, x: f32, y: f32) -> bool {
    frame
        .dom
        .nodes
        .iter()
        .any(|n| n.el.classes.iter().any(|c| c == "ai-sheet" || c == "more-sheet") && n.rect.contains(x, y))
}

/// Whether a point is on the veil but within a few pixels of the settings panel. The panel is a
/// window of its own over a dim backdrop, and a click that only grazes it -- the half of a row
/// the bottom of the page cut, the field whose value runs past it -- was meant for the panel:
/// losing the whole window, with everything typed into it, is not what the reader asked for.
fn grazes_settings_panel(dom: &metamind_ui::Dom, x: f32, y: f32) -> bool {
    const SLOP: f32 = 24.0;
    dom.nodes.iter().any(|n| {
        n.el.classes.iter().any(|c| c == "mod-settings")
            && x >= n.rect.x - SLOP
            && x <= n.rect.x + n.rect.w + SLOP
            && y >= n.rect.y - SLOP
            && y <= n.rect.y + n.rect.h + SLOP
    })
}

/// Whether the point is inside the player card of the frame. While the overlay is up the note
/// draws no player of its own, so the card found here is always the one over the window.
fn player_at(frame: &Frame, x: f32, y: f32) -> bool {
    frame.dom.nodes.iter().any(|n| n.el.classes.iter().any(|c| c == "video-player") && n.rect.contains(x, y))
}

/// The graph pane of a frame, when the graph is showing.
fn graph_rect(frame: &Frame) -> Option<metamind_ui::Rect> {
    frame.info.graph.map(|n| frame.dom.nodes[n].rect)
}
