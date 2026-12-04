use super::*;
use std::collections::BTreeSet;
pub(super) struct Pages {
    pub home: Id,
    pub active: Id,
    pub scroll: Id,
    pub selected: isize,
    pub root: Id,
    pub nav: Vec<(isize, Id)>,
    pub highlight: Id,
    pub name_input: Id,
    pub dirty: bool,
}
impl Default for Pages {
    fn default() -> Self {
        Self {
            home: ptr::null_mut(),
            active: ptr::null_mut(),
            scroll: ptr::null_mut(),
            selected: 0,
            root: ptr::null_mut(),
            nav: vec![],
            highlight: ptr::null_mut(),
            name_input: ptr::null_mut(),
            dirty: false,
        }
    }
}
pub(super) unsafe fn initialize(s: &mut State) {
    let root: Id = msg(s.window, "contentView");
    s.pages.root = root;
    let children = array(msg(root, "subviews"));
    for v in &children {
        let supports: bool = msg1(*v, "respondsToSelector:", sel("identifier"));
        if supports {
            let id = string(msg(*v, "identifier"));
            if id.starts_with("navigation-") {
                s.pages.nav.push((msg(*v, "tag"), *v));
            }
        }
        let r: NSRect = msg(*v, "frame");
        if r.origin.x == 18. && r.origin.y == 606. && r.size.w == 184. {
            s.pages.highlight = *v;
        }
    }
    let home: Id = msg(cls("NSView"), "alloc");
    let home: Id = msg1(home, "initWithFrame:", frame(220., 170., 780., 590.));
    let _: () = msg1(home, "setAutoresizingMask:", 18usize);
    let _: () = msg1(root, "addSubview:", home);
    s.pages.home = home;
    for v in children {
        let mut r: NSRect = msg(v, "frame");
        if r.origin.x >= 220. && r.origin.y >= 170. && v != s.status {
            let _: Id = CFRetain(v);
            let _: () = msg(v, "removeFromSuperview");
            r.origin.x -= 220.;
            r.origin.y -= 170.;
            let _: () = msg1(v, "setFrame:", r);
            let _: () = msg1(home, "addSubview:", v);
            CFRelease(v);
        }
    }
}
unsafe fn label_(parent: Id, text: &str, r: NSRect, size: f64, bold: bool, muted: bool) -> Id {
    ui_label(parent, text, r, size, bold, muted)
}
unsafe fn action(
    parent: Id,
    delegate: Id,
    title: &str,
    command: &str,
    r: NSRect,
    check: Option<bool>,
) {
    let b: Id = msg(cls("NSButton"), "alloc");
    let b: Id = msg1(b, "initWithFrame:", r);
    let _: () = msg1(b, "setTitle:", ns(title));
    if let Some(value) = check {
        let _: () = msg1(b, "setButtonType:", 3usize);
        let _: () = msg1(b, "setState:", if value { 1isize } else { 0isize });
    } else {
        let _: () = msg1(b, "setBezelStyle:", 1usize);
    }
    let _: () = msg1(
        b,
        "setFont:",
        msg1::<f64, Id>(cls("NSFont"), "systemFontOfSize:", 13.),
    );
    let _: () = msg1(b, "setTarget:", delegate);
    let _: () = msg1(b, "setAction:", sel("pageAction:"));
    let _: () = msg1(b, "setIdentifier:", ns(command));
    let _: () = msg1(parent, "addSubview:", b);
    let _: () = msg(b, "release");
}
unsafe fn row(parent: Id, y: f64) {
    card(
        parent,
        frame(0., y, 710., 64.),
        color(0.10, 0.115, 0.12),
        9.,
    );
}
unsafe fn scroll(parent: Id, height: f64) -> (Id, Id) {
    let sc: Id = msg(cls("NSScrollView"), "alloc");
    let sc: Id = msg1(sc, "initWithFrame:", frame(30., 0., 710., 450.));
    let _: () = msg1(sc, "setHasVerticalScroller:", true);
    let _: () = msg1(sc, "setAutohidesScrollers:", true);
    let _: () = msg1(sc, "setDrawsBackground:", false);
    let _: () = msg1(sc, "setAutoresizingMask:", 18usize);
    let doc: Id = msg(cls("NSView"), "alloc");
    let doc: Id = msg1(doc, "initWithFrame:", frame(0., 0., 710., height.max(450.)));
    let _: () = msg1(sc, "setDocumentView:", doc);
    let _: () = msg1(parent, "addSubview:", sc);
    let clip: Id = msg(sc, "contentView");
    let _: () = msg1(
        clip,
        "scrollToPoint:",
        Point {
            x: 0.,
            y: (height - 450.).max(0.),
        },
    );
    let _: () = msg1(sc, "reflectScrolledClipView:", clip);
    let _: () = msg(doc, "release");
    let _: () = msg(sc, "release");
    (sc, doc)
}
unsafe fn selection(s: &mut State, tag: isize) {
    for (t, b) in &s.pages.nav {
        let _: () = msg1(
            *b,
            "setContentTintColor:",
            if *t == tag {
                color(0.98, 0.12, 0.30)
            } else {
                color(0.91, 0.92, 0.92)
            },
        );
        if *t == tag {
            let r: NSRect = msg(*b, "frame");
            let _: () = msg1(
                s.pages.highlight,
                "setFrame:",
                frame(18., r.origin.y - 1., 184., 34.),
            );
        }
    }
}
pub(super) unsafe fn show(s: &mut State, tag: isize) {
    let previous = s.pages.selected;
    let offset = if !s.pages.scroll.is_null() && previous == tag {
        let clip: Id = msg(s.pages.scroll, "contentView");
        Some(msg::<NSRect>(clip, "bounds").origin)
    } else {
        None
    };
    if !s.pages.active.is_null() {
        let _: () = msg(s.pages.active, "removeFromSuperview");
        let _: () = msg(s.pages.active, "release");
        s.pages.active = ptr::null_mut();
    }
    s.pages.scroll = ptr::null_mut();
    s.pages.name_input = ptr::null_mut();
    s.pages.selected = tag;
    s.pages.dirty = false;
    selection(s, tag);
    let home = tag == 0 || tag == 1;
    let _: () = msg1(s.pages.home, "setHidden:", !home);
    if home {
        if tag == 1 {
            let _: bool = msg1(s.window, "makeFirstResponder:", s.input);
        }
        return;
    }
    let page: Id = msg(cls("NSView"), "alloc");
    let page: Id = msg1(page, "initWithFrame:", frame(220., 170., 780., 560.));
    let _: () = msg1(page, "setAutoresizingMask:", 18usize);
    let _: () = msg1(s.pages.root, "addSubview:", page);
    s.pages.active = page;
    let (title, subtitle) = match tag {
        2 => (
            "Layouts",
            "Save a workspace, then bring it back whenever you need it.",
        ),
        3 => (
            "Protected apps",
            "Choose apps that PanePilot should leave exactly where they are.",
        ),
        4 => (
            "Saved spots",
            "Remember where each app belongs on this display setup.",
        ),
        5 => (
            "Usage today",
            "Active time and input counts. Screen contents and typed text are never recorded.",
        ),
        6 => (
            "Behaviour",
            "Choose how PanePilot responds when your workspace changes.",
        ),
        7 => (
            "Permissions",
            "Allow PanePilot to move and resize your app windows.",
        ),
        8 => (
            "Activity log",
            "Recent window-management activity, stored only on this Mac.",
        ),
        _ => ("Workspace", ""),
    };
    label_(page, title, frame(30., 507., 710., 43.), 30., true, false);
    label_(
        page,
        subtitle,
        frame(30., 466., 710., 35.),
        13.,
        false,
        true,
    );
    let d = s.features.delegate;
    match tag {
        2 => {
            let layouts = s.features.store.layouts.clone();
            let h = (layouts.len() as f64 * 76. + 94.).max(450.);
            let (sc, doc) = scroll(page, h);
            s.pages.scroll = sc;
            let input: Id = msg(cls("NSTextField"), "alloc");
            let input: Id = msg1(input, "initWithFrame:", frame(0., h - 44., 514., 32.));
            let _: () = msg1(
                input,
                "setPlaceholderString:",
                ns("Layout name, for example Deep work"),
            );
            let _: () = msg1(doc, "addSubview:", input);
            s.pages.name_input = input;
            let _: () = msg(input, "release");
            action(
                doc,
                d,
                "Save current layout",
                "page_save_layout",
                frame(530., h - 45., 178., 34.),
                None,
            );
            if layouts.is_empty() {
                label_(
                    doc,
                    "No saved layouts yet",
                    frame(18., h - 125., 670., 28.),
                    18.,
                    true,
                    false,
                );
                label_(
                    doc,
                    "Name your current workspace above to save your first layout.",
                    frame(18., h - 157., 670., 28.),
                    13.,
                    false,
                    true,
                );
            }
            for (i, (name, frames)) in layouts.iter().enumerate() {
                let y = h - 124. - i as f64 * 76.;
                row(doc, y);
                label_(doc, name, frame(18., y + 32., 420., 25.), 16., true, false);
                label_(
                    doc,
                    &format!("{} saved windows", frames.len()),
                    frame(18., y + 10., 420., 20.),
                    12.,
                    false,
                    true,
                );
                action(
                    doc,
                    d,
                    "Restore",
                    &format!("layout:{name}"),
                    frame(510., y + 17., 96., 30.),
                    None,
                );
                action(
                    doc,
                    d,
                    "Delete",
                    &format!("delete_layout:{name}"),
                    frame(610., y + 17., 86., 30.),
                    None,
                );
            }
        }
        3 => {
            let workspace: Id = msg(cls("NSWorkspace"), "sharedWorkspace");
            let mut apps: BTreeSet<String> = array(msg(workspace, "runningApplications"))
                .iter()
                .filter(|a| msg::<isize>(**a, "activationPolicy") == 0)
                .map(|a| string(msg(*a, "localizedName")))
                .collect();
            apps.extend(s.features.store.locked.iter().cloned());
            let h = (apps.len() as f64 * 76.).max(450.);
            let (sc, doc) = scroll(page, h);
            s.pages.scroll = sc;
            if apps.is_empty() {
                label_(
                    doc,
                    "No running apps to protect",
                    frame(18., h - 60., 670., 30.),
                    18.,
                    true,
                    false,
                );
            }
            for (i, app) in apps.iter().enumerate() {
                let y = h - 68. - i as f64 * 76.;
                row(doc, y);
                action(
                    doc,
                    d,
                    app,
                    &format!("lockapp:{app}"),
                    frame(18., y + 29., 670., 26.),
                    Some(s.features.store.locked.contains(app)),
                );
                label_(
                    doc,
                    if s.features.store.locked.contains(app) {
                        "Protected — excluded from automatic movement"
                    } else {
                        "Available for automatic arrangement"
                    },
                    frame(42., y + 8., 640., 20.),
                    12.,
                    false,
                    true,
                );
            }
        }
        4 => {
            let spots = s.features.store.spots.clone();
            let h = (spots.len() as f64 * 76. + 112.).max(450.);
            let (sc, doc) = scroll(page, h);
            s.pages.scroll = sc;
            action(
                doc,
                d,
                "Use saved spots",
                "use_spots",
                frame(0., h - 30., 240., 26.),
                Some(s.features.store.settings.spots_enabled),
            );
            action(
                doc,
                d,
                "Save current positions",
                "keep_spots",
                frame(0., h - 74., 200., 32.),
                None,
            );
            action(
                doc,
                d,
                "Restore spots",
                "restore_spots",
                frame(210., h - 74., 160., 32.),
                None,
            );
            if spots.is_empty() {
                label_(
                    doc,
                    "No saved spots yet",
                    frame(18., h - 145., 670., 28.),
                    18.,
                    true,
                    false,
                );
                label_(
                    doc,
                    "Arrange your windows, then save their current positions.",
                    frame(18., h - 177., 670., 28.),
                    13.,
                    false,
                    true,
                );
            }
            for (i, spot) in spots.iter().enumerate() {
                let y = h - 156. - i as f64 * 76.;
                row(doc, y);
                action(
                    doc,
                    d,
                    &format!("{} · window {}", spot.app, spot.ordinal + 1),
                    &format!("spot_toggle:{i}"),
                    frame(18., y + 29., 540., 26.),
                    Some(spot.enabled),
                );
                label_(
                    doc,
                    &format!(
                        "{:.0} × {:.0} window · saved for this display setup",
                        spot.rect.w, spot.rect.h
                    ),
                    frame(42., y + 8., 525., 20.),
                    12.,
                    false,
                    true,
                );
                action(
                    doc,
                    d,
                    "Forget",
                    &format!("spot_delete:{i}"),
                    frame(600., y + 17., 96., 30.),
                    None,
                );
            }
        }
        5 => {
            let usage = s
                .features
                .store
                .usage
                .get(&features::day())
                .cloned()
                .unwrap_or_default();
            let mut rows: Vec<_> = usage.into_iter().collect();
            rows.sort_by_key(|(_, u)| std::cmp::Reverse(u.seconds));
            let h = (rows.len() as f64 * 76. + 52.).max(450.);
            let (sc, doc) = scroll(page, h);
            s.pages.scroll = sc;
            action(
                doc,
                d,
                "Refresh",
                "page_refresh",
                frame(0., h - 34., 100., 30.),
                None,
            );
            action(
                doc,
                d,
                "Clear usage data",
                "clear_usage",
                frame(540., h - 34., 168., 30.),
                None,
            );
            if rows.is_empty() {
                label_(
                    doc,
                    "Nothing measured yet today",
                    frame(18., h - 108., 670., 30.),
                    18.,
                    true,
                    false,
                );
                label_(
                    doc,
                    "App usage appears here while usage learning is enabled.",
                    frame(18., h - 140., 670., 30.),
                    13.,
                    false,
                    true,
                );
            }
            for (i, (app, u)) in rows.iter().enumerate() {
                let y = h - 124. - i as f64 * 76.;
                row(doc, y);
                label_(doc, app, frame(18., y + 32., 470., 25.), 16., true, false);
                label_(
                    doc,
                    &format!(
                        "{} switches · {} clicks · {} keys · {} scrolls",
                        u.activations, u.clicks, u.keys, u.scrolls
                    ),
                    frame(18., y + 9., 550., 22.),
                    12.,
                    false,
                    true,
                );
                label_(
                    doc,
                    &format!("{}m {}s", u.seconds / 60, u.seconds % 60),
                    frame(570., y + 21., 120., 25.),
                    16.,
                    true,
                    false,
                );
            }
        }
        6 => {
            let c = s.features.store.settings.clone();
            let options = [
                ("Place new windows automatically", "place_new", c.place_new),
                ("Grow windows when space opens up", "grow", c.grow),
                (
                    "Rearrange unlocked windows when needed",
                    "rearrange",
                    c.rearrange,
                ),
                (
                    "Fill empty space when dropping a window",
                    "fill_drop",
                    c.fill_drop,
                ),
                (
                    "Split a window when another is dropped onto it",
                    "split_drop",
                    c.split_drop,
                ),
                (
                    "Preview where a dragged window will go",
                    "preview",
                    c.preview,
                ),
                (
                    "Reflow neighbors when a window is resized",
                    "push_resize",
                    c.push_resize,
                ),
                (
                    "Snap resized edges to neighbors, halves and thirds",
                    "snap_resize",
                    c.snap_resize,
                ),
                ("Flash newly placed windows", "flash", c.flash),
                (
                    "Learn app usage to prioritize space",
                    "learn_usage",
                    c.learn_usage,
                ),
                (
                    "Stack least-used windows to make room",
                    "stack_least",
                    c.stack_least,
                ),
                (
                    "Use two big stacks on a single display",
                    "laptop_stacks",
                    c.laptop_stacks,
                ),
                ("Show stack icons", "badges", c.badges),
                (
                    "Allow new windows on another display",
                    "other_display",
                    c.other_display,
                ),
                (
                    "Restore layout when a display returns",
                    "restore_display",
                    c.restore_display,
                ),
            ];
            let h = options.len() as f64 * 54. + 150.;
            let (sc, doc) = scroll(page, h);
            s.pages.scroll = sc;
            for (i, (title, key, value)) in options.iter().enumerate() {
                let y = h - 44. - i as f64 * 54.;
                action(
                    doc,
                    d,
                    title,
                    &format!("setting:{key}"),
                    frame(12., y, 680., 30.),
                    Some(*value),
                );
            }
            let y = 80.;
            label_(
                doc,
                "Layout",
                frame(12., y + 30., 160., 22.),
                13.,
                true,
                true,
            );
            for (i, (title, key)) in [
                ("Adaptive", "adaptive"),
                ("Columns", "columns"),
                ("Rows", "rows"),
                ("Main + stack", "master"),
            ]
            .iter()
            .enumerate()
            {
                action(
                    doc,
                    d,
                    &format!("{}{}", if c.layout == *key { "✓ " } else { "" }, title),
                    &format!("layout_mode:{key}"),
                    frame(i as f64 * 175., y - 5., 168., 32.),
                    None,
                );
            }
            label_(
                doc,
                "Window gap",
                frame(12., 25., 150., 22.),
                13.,
                true,
                true,
            );
            for (i, gap) in [0, 4, 8, 12, 16].iter().enumerate() {
                action(
                    doc,
                    d,
                    &format!("{}{} pt", if c.gap == *gap as f64 { "✓ " } else { "" }, gap),
                    &format!("gap:{gap}"),
                    frame(170. + i as f64 * 105., 18., 98., 32.),
                    None,
                );
            }
        }
        7 => {
            let (sc, doc) = scroll(page, 450.);
            s.pages.scroll = sc;
            label_(
                doc,
                if AXIsProcessTrusted() {
                    "Accessibility access is enabled"
                } else {
                    "Accessibility access is required"
                },
                frame(18., 375., 670., 32.),
                21.,
                true,
                false,
            );
            label_(doc,"PanePilot uses this permission to move and resize windows.\nYou can change it at any time in System Settings.",frame(18.,305.,670.,54.),14.,false,true);
            action(
                doc,
                d,
                "Open System Settings",
                "permission",
                frame(12., 242., 225., 36.),
                None,
            );
            action(
                doc,
                d,
                "Check again",
                "page_refresh",
                frame(246., 242., 150., 36.),
                None,
            );
        }
        8 => {
            let path = crate::model::directory().join("panepilot.log");
            let text = std::fs::read_to_string(path)
                .unwrap_or_else(|_| "No activity has been recorded yet.".into());
            let text: String = text
                .chars()
                .rev()
                .take(48000)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            let (sc, doc) = scroll(page, 450.);
            s.pages.scroll = sc;
            action(
                doc,
                d,
                "Refresh",
                "page_refresh",
                frame(0., 414., 110., 32.),
                None,
            );
            let tv: Id = msg(cls("NSTextView"), "alloc");
            let tv: Id = msg1(tv, "initWithFrame:", frame(0., 0., 710., 400.));
            let _: () = msg1(tv, "setEditable:", false);
            let _: () = msg1(tv, "setRichText:", false);
            let _: () = msg1(tv, "setDrawsBackground:", false);
            let _: () = msg1(tv, "setTextColor:", color(0.83, 0.86, 0.87));
            let font: unsafe extern "C" fn(Id, Sel, f64, f64) -> Id =
                std::mem::transmute(objc_msgSend as *const ());
            let _: () = msg1(
                tv,
                "setFont:",
                font(
                    cls("NSFont"),
                    sel("monospacedSystemFontOfSize:weight:"),
                    11.,
                    0.,
                ),
            );
            let _: () = msg1(tv, "setString:", ns(&text));
            let inner: Id = msg(cls("NSScrollView"), "alloc");
            let inner: Id = msg1(inner, "initWithFrame:", frame(0., 0., 710., 402.));
            let _: () = msg1(inner, "setHasVerticalScroller:", true);
            let _: () = msg1(inner, "setDrawsBackground:", false);
            let _: () = msg1(inner, "setDocumentView:", tv);
            let _: () = msg1(tv, "setVerticallyResizable:", true);
            let _: () = msg1(doc, "addSubview:", inner);
            let _: () = msg(tv, "release");
            let _: () = msg(inner, "release");
        }
        _ => {}
    }
    if let Some(p) = offset {
        if !s.pages.scroll.is_null() {
            let clip: Id = msg(s.pages.scroll, "contentView");
            let _: () = msg1(clip, "scrollToPoint:", p);
            let _: () = msg1(s.pages.scroll, "reflectScrolledClipView:", clip);
        }
    }
}
pub(super) unsafe extern "C" fn action_clicked(_: Id, _: Sel, sender: Id) {
    let command = string(msg(sender, "identifier"));
    if command == "page_refresh" {
        (*STATE).pages.dirty = true;
        return;
    }
    if command == "page_save_layout" {
        let s = &mut *STATE;
        let name = string(msg(s.pages.name_input, "stringValue"));
        let name = name.trim();
        if name.is_empty() {
            features::status(s, "Enter a name for this layout.");
            return;
        }
        let ws = windows();
        s.features.store.layouts.insert(name.into(), snapshot(&ws));
        features::save(s);
        features::status(s, &format!("Saved layout '{name}'."));
        s.pages.dirty = true;
        return;
    }
    let item: Id = msg(cls("NSMenuItem"), "new");
    let _: () = msg1(item, "setRepresentedObject:", ns(&command));
    features::dispatch(ptr::null_mut(), ptr::null_mut(), item);
    let _: () = msg(item, "release");
    (*STATE).pages.dirty = true;
}
pub(super) unsafe fn refresh(s: &mut State) {
    if s.pages.dirty {
        let tag = s.pages.selected;
        show(s, tag);
    }
}
