use super::{Desktop, NEW_THREAD_ICON, Project, Workspace, add_project, label};
use rune::{El, Icon, Key, KeyEvent, TextStyle, Tx, col, el, icon, row, tok};
use rune_kit::{Combobox, ComboboxOption, ComboboxState};
use std::collections::HashSet;

#[derive(serde::Deserialize)]
pub(crate) struct ScopedEmptyLabels {
    one: String,
    multiple: String,
    inactive_one: String,
    inactive_multiple: String,
    show_all: String,
}

#[derive(serde::Deserialize)]
pub(crate) struct ScopeLabels {
    projects: String,
    named: String,
    add: String,
    all: String,
    search: String,
    empty: String,
    selected: String,
}

impl Default for ScopeLabels {
    fn default() -> Self {
        Self {
            projects: "Projects".into(),
            named: "Projects: {projects}".into(),
            add: "Add project".into(),
            all: "All projects".into(),
            search: "Search projects...".into(),
            empty: "No matching projects.".into(),
            selected: "Selected".into(),
        }
    }
}

#[derive(Default)]
pub(super) struct ProjectScope {
    chosen: Vec<String>,
    active: HashSet<String>,
    picker: ComboboxState,
}

impl ProjectScope {
    pub(super) fn is_open(&self) -> bool {
        self.picker.is_open()
    }
    pub fn update(&mut self, projects: &[Project]) {
        self.active = projects
            .iter()
            .filter(|p| !p.archived && self.chosen.contains(&p.id))
            .map(|p| p.id.clone())
            .collect();
    }

    pub fn close(&mut self) {
        self.picker.close();
    }

    pub fn includes(&self, id: &str) -> bool {
        self.active.is_empty() || self.active.contains(id)
    }

    pub fn single(&self) -> Option<&str> {
        if self.active.len() == 1 {
            self.active.iter().next().map(String::as_str)
        } else {
            None
        }
    }

    fn choose(&mut self, id: &str, toggle: bool, projects: &[Project]) {
        if id.is_empty() {
            self.chosen.clear();
        } else if !projects.iter().any(|p| p.id == id && !p.archived) {
            return;
        } else if toggle {
            if self.chosen.iter().any(|p| p == id) {
                self.chosen.retain(|p| p != id);
            } else {
                self.chosen.push(id.into());
            }
        } else {
            self.chosen = vec![id.into()];
        }
        self.update(projects);
    }
}

impl Workspace {
    fn query_changed(&mut self) {
        self.filter();
        self.search_target = self
            .filtered
            .first()
            .filter(|_| !self.search.text.trim().is_empty())
            .map(|&i| self.threads[i].id.clone());
    }
    fn choose_scope(&mut self, id: &str, multi: bool) {
        self.draft_menu = None;
        self.project_scope.choose(id, multi, &self.projects);
        self.filter();
    }
    fn clear_search(&mut self) {
        self.search.clear();
        self.query_changed();
    }
}

impl Desktop {
    fn new_thread_from_sidebar(&mut self, shift: bool, tx: &mut Tx) {
        if !shift && let Some(project) = self.workspace.project_scope.single().map(str::to_owned) {
            self.prepare_thread(&project);
        } else {
            self.new_thread_in_workspace(shift, tx);
        }
    }

    pub(super) fn select_sidebar_thread(&mut self, id: &str) {
        if self.pending || !self.workspace.has_thread(id) {
            return;
        }
        if !self.workspace.search.text.is_empty() {
            self.workspace.clear_search();
        }
        if self.workspace.visible_thread().is_some_and(|t| t.id == id)
            && self.right_panel_open()
            && (self.workspace.drawer.get() == Some(true) || self.workspace.panel_maximized())
        {
            self.dismiss_right_panel();
        }
        self.open_thread(id);
    }
}

fn search_key(s: &mut Desktop, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.undo_sidebar_drafts_key(ev, tx, true) {
        return true;
    }
    let ws = &mut s.workspace;
    if ws.search.preedit().is_some()
        || ws.search.text.is_empty()
        || (ev.key != Key::Escape && ws.search.text.trim().is_empty())
    {
        return false;
    }
    match ev.key {
        Key::Escape => {
            ws.clear_search();
            tx.scroll_to("thread-list", 0., 0.);
        }
        Key::Down | Key::Up if !ws.filtered.is_empty() => {
            let current = ws
                .search_target
                .as_ref()
                .and_then(|id| ws.by_thread.get(id))
                .and_then(|i| ws.filtered.iter().position(|index| index == i));
            let n = ws.filtered.len();
            let next = match (ev.key == Key::Down, current) {
                (true, None) => 0,
                (true, Some(i)) => (i + 1) % n,
                (false, Some(0) | None) => n - 1,
                (false, Some(i)) => i - 1,
            };
            let id = &ws.threads[ws.filtered[next]].id;
            tx.scroll_into_view(format!("thread-rows/{id}"));
            ws.search_target = Some(id.clone());
        }
        Key::Enter if !tx.key_repeat() => {
            if let Some(id) = ws.search_target.clone() {
                s.select_sidebar_thread(&id);
            }
        }
        _ => return false,
    }
    true
}

const CLEAR: Icon = Icon {
    name: "clear-search",
    view: 24.,
    body: r#"<path d="m6 6 12 12M18 6 6 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

fn button(name: &str, theme: &tok::Theme) -> El {
    el().role("button")
        .label(name)
        .help(name)
        .focusable(true)
        .size(28., 28.)
        .center()
        .radius(5.)
        .hover(theme.separator)
}

fn scope_options(s: &Desktop, query: &str) -> Vec<ComboboxOption> {
    let labels = &s.workspace.project_picker_labels.scope;
    let mut options = Vec::new();
    if query.trim().is_empty() {
        if s.can_operate {
            let mut add = ComboboxOption::new("add-project", &labels.add);
            add.disabled = s.pending;
            options.push(add);
        }
        options.push(ComboboxOption::new("", &labels.all));
    }
    let active = &s.workspace.project_scope.active;
    for p in s.workspace.projects.iter().filter(|p| !p.archived) {
        let mut option = ComboboxOption::new(format!("project:{}", p.id), &p.title);
        if active.len() > 1 && active.contains(&p.id) {
            option.detail = labels.selected.clone();
        }
        options.push(option);
    }
    options
}

fn scope_picker(s: &Desktop, theme: &tok::Theme, dark: bool, overlays: &mut Vec<El>) -> El {
    let ws = &s.workspace;
    let scope = &ws.project_scope;
    let labels = &ws.project_picker_labels.scope;
    let options = if scope.picker.is_open() {
        scope_options(s, &scope.picker.search().text)
    } else {
        Vec::new()
    };
    let projects = scope
        .chosen
        .iter()
        .filter(|id| scope.active.contains(*id))
        .filter_map(|id| ws.project(id))
        .collect::<Vec<_>>();
    let caption = if projects.is_empty() {
        labels.projects.clone()
    } else {
        let names = projects
            .iter()
            .map(|p| p.title.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        labels.named.replace("{projects}", &names)
    };
    let folder = || icon(&rune_kit::glyphs::FOLDER, 16.).color(theme.text_secondary);
    let badge = |p: &Project| p.badge(ws.feed, dark).unwrap_or_else(folder);
    let graphic = match projects.as_slice() {
        [] => folder(),
        [project] => badge(project),
        [first, second, ..] => {
            let background = super::sidebar_fill(dark);
            el().size(24., 14.)
                .child(badge(first).absolute(-1., -1.).scale(0.875))
                .child(
                    el().absolute(10., 0.)
                        .size(14., 14.)
                        .radius(3.5)
                        .outline(2., 0., background)
                        .fill(background)
                        .child(badge(second).absolute(-1., -1.).scale(0.875)),
                )
        }
    };
    let current = scope.single().map(|id| format!("project:{id}"));
    let open = scope.picker.is_open().then(|| scope.picker.clone());
    Combobox::new(
        "project-scope",
        &scope.picker,
        &options,
        |s: &mut Desktop| &mut s.workspace.project_scope.picker,
    )
    .label(&caption)
    .search_placeholder(&labels.search)
    .empty_message(&labels.empty)
    .width(288.)
    .current(if scope.active.is_empty() {
        Some("")
    } else {
        current.as_deref()
    })
    .trigger(button(&caption, theme).child(graphic))
    .on_choose(move |s, id, tx| {
        if id == "add-project" {
            if tx.by_keys()
                && open
                    .as_ref()
                    .is_some_and(|picker| picker.active().is_none())
            {
                return;
            }
            if s.can_operate && !s.pending {
                if !s.local {
                    s.show_projects();
                }
                add_project(s, tx);
            }
            return;
        }
        let id = id.strip_prefix("project:").unwrap_or("");
        let ws = &mut s.workspace;
        let multi = tx.mods().shift && !id.is_empty();
        ws.choose_scope(id, multi);
        if multi && let Some(open) = &open {
            ws.project_scope.picker = open.clone();
        }
        tx.scroll_to("thread-list", 0., 0.);
    })
    .build(&s.contrast.kit(dark), overlays)
}

impl ScopedEmptyLabels {
    fn caption(&self, ws: &Workspace, drafts: &crate::new_thread::NewThreads) -> Option<String> {
        let scope = &ws.project_scope;
        if scope.active.is_empty()
            || !ws.filtered.is_empty()
            || !ws.snoozed.is_empty()
            || !ws.search.text.trim().is_empty()
            || drafts
                .projects_with_draft_content()
                .any(|id| scope.includes(id))
        {
            return None;
        }
        let project = scope.single().and_then(|id| ws.project(id));
        Some(match (project, ws.settled.is_empty()) {
            (Some(p), true) => self.one.replace("{project}", &p.title),
            (Some(p), false) => self.inactive_one.replace("{project}", &p.title),
            (None, true) => self.multiple.clone(),
            (None, false) => self.inactive_multiple.clone(),
        })
    }
}

pub(super) fn empty_scope(s: &Desktop, theme: &tok::Theme) -> Option<El> {
    let ws = &s.workspace;
    let labels = ws.scoped_empty_labels.as_ref()?;
    let caption = labels.caption(ws, &s.new_threads)?;
    Some(
        col()
            .w_full()
            .items_center()
            .px(8.)
            .py(24.)
            .gap(8.)
            .child(
                label(&caption, 12., 400., theme.text_secondary.alpha(0.6))
                    .min_h(16.)
                    .wrap()
                    .align(rune::Align::Center),
            )
            .child(
                row()
                    .key("sidebar-show-all-projects")
                    .role("button")
                    .label(&labels.show_all)
                    .focusable(true)
                    .min_h(26.)
                    .px(10.)
                    .center()
                    .radius(6.)
                    .border(1., theme.separator)
                    .border_layout()
                    .hover(theme.hover)
                    .child(label(&labels.show_all, 11., 500., theme.text_secondary))
                    .on_press_tx(|s: &mut Desktop, tx| {
                        s.workspace.choose_scope("", false);
                        tx.scroll_to("thread-list", 0., 0.);
                    }),
            ),
    )
}

pub(super) fn view(s: &Desktop, theme: &tok::Theme, dark: bool, overlays: &mut Vec<El>) -> El {
    let ws = &s.workspace;
    let edit = rune::text_input(&ws.search, TextStyle::new(14., 400.))
        .key("thread-search")
        .label("Search threads")
        .min_w(0.)
        .grow(1.)
        .h(19.)
        .color(theme.text)
        .placeholder("Search", theme.text_secondary)
        .single_line()
        .on_edit(|s: &mut Desktop| &mut s.workspace.search)
        .on_input_change(|s: &mut Desktop, tx| {
            s.new_threads.undo_claimed = false;
            s.workspace.query_changed();
            tx.scroll_to("thread-list", 0., 0.);
        })
        .on_input_key(search_key);
    let mut search = row()
        .grow(1.)
        .min_w(0.)
        .h(32.)
        .center_y()
        .gap(8.)
        .px(8.)
        .radius(6.)
        .hover(theme.separator)
        .child(icon(&rune_kit::glyphs::SEARCH, 16.).color(theme.text_secondary))
        .child(edit);
    if !ws.search.text.is_empty() {
        search = search.child(
            button("Clear thread search", theme)
                .child(icon(&CLEAR, 12.).color(theme.text_secondary))
                .size(16., 20.)
                .on_press_tx(|s: &mut Desktop, tx| {
                    s.workspace.clear_search();
                    tx.focus("thread-search", true);
                    tx.scroll_to("thread-list", 0., 0.);
                }),
        );
    }
    let mut bar = row()
        .w_full()
        .h(48.)
        .center_y()
        .child(search)
        .child(el().w(4.));
    if !ws.projects.is_empty() {
        bar = bar.child(scope_picker(s, theme, dark, overlays));
    }
    if s.can_operate {
        bar = bar.child(
            button("New thread", theme)
                .child(icon(&NEW_THREAD_ICON, 16.).color(theme.text_secondary))
                .key("new-thread")
                .disabled(s.pending)
                .on_drag(|s: &mut Desktop, drag, tx| {
                    if drag.phase == rune::Phase::Up {
                        // The key may already be up when Rune dispatches the click on the next frame.
                        s.workspace.new_thread_release =
                            tx.input_time().map(|at| (at, drag.mods.shift));
                    }
                    tx.live_only();
                })
                .on_press_tx(|s: &mut Desktop, tx| {
                    let shift = s
                        .workspace
                        .new_thread_release
                        .take()
                        .filter(|(at, _)| Some(*at) == tx.input_time())
                        .map_or(tx.mods().shift, |(_, shift)| shift);
                    s.new_thread_from_sidebar(shift, tx);
                }),
        );
    }
    bar
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn project_scope_search_excludes_menu_actions() {
        let mut app = Desktop::new();
        app.can_operate = true;
        let project = serde_json::from_value(json!({
            "id": "add-project", "title": "Web", "path": "/web", "scratch": false, "archived": false
        }))
        .unwrap();
        app.workspace.replace(vec![project], vec![]);
        let ids = |query| {
            scope_options(&app, query)
                .into_iter()
                .map(|o| o.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(" "), ["add-project", "", "project:add-project"]);
        assert_eq!(ids("proj"), ["project:add-project"]);
    }

    #[test]
    fn new_thread_button_starts_in_the_filtered_project() {
        #[cfg(unix)]
        use std::os::fd::OwnedFd as PipeHandle;
        #[cfg(windows)]
        use std::os::windows::io::OwnedHandle as PipeHandle;

        let mut app = Desktop::new();
        app.environment = Some("test".into());
        app.can_operate = true;
        let projects = ["first", "second"].map(|id| {
            serde_json::from_value(json!({
                "id": id, "title": id, "path": id, "scratch": false, "archived": false
            }))
            .unwrap()
        });
        app.workspace.replace(projects.into(), vec![]);
        app.workspace.choose_scope("second", false);
        let (reader, writer) = std::io::pipe().unwrap();
        app.output = Some(PipeHandle::from(writer).into());
        app.new_thread_from_sidebar(false, &mut Tx::default());
        assert!(
            app.palette.is_none(),
            "a single project scope resolves the destination"
        );
        drop(app.output.take());
        let request: serde_json::Value = serde_json::from_reader(reader).unwrap();
        assert_eq!(request["type"], "preparethread");
        assert_eq!(request["project"], "second");
    }

    #[test]
    fn scoped_empty_caption_follows_the_visible_projects_and_drafts() {
        let labels = ScopedEmptyLabels {
            one: "empty {project}".into(),
            multiple: "empty projects".into(),
            inactive_one: "inactive {project}".into(),
            inactive_multiple: "inactive projects".into(),
            show_all: "show all".into(),
        };
        let projects = ["p", "q"].map(|id| {
            serde_json::from_value(json!({
                "id": id, "title": id, "path": id, "scratch": false, "archived": false
            }))
            .unwrap()
        });
        let mut ws = Workspace::new();
        let mut drafts = crate::new_thread::NewThreads::default();
        ws.replace(projects.into(), vec![]);
        assert_eq!(labels.caption(&ws, &drafts), None);
        ws.choose_scope("p", false);
        assert_eq!(labels.caption(&ws, &drafts).as_deref(), Some("empty p"));
        ws.choose_scope("q", true);
        assert_eq!(
            labels.caption(&ws, &drafts).as_deref(),
            Some("empty projects")
        );
        let thread = serde_json::from_value(json!({
            "id": "t", "project": "p", "title": "Thread", "model": "test", "status": "idle",
            "settled": true
        }))
        .unwrap();
        ws.insert_launched(thread);
        assert_eq!(
            labels.caption(&ws, &drafts).as_deref(),
            Some("inactive projects")
        );
        ws.choose_scope("p", false);
        assert_eq!(labels.caption(&ws, &drafts).as_deref(), Some("inactive p"));
        ws.threads[0].snoozed_until = Some(i64::MAX);
        ws.filter();
        assert_eq!(labels.caption(&ws, &drafts), None);
        ws.choose_scope("q", false);
        ws.search = rune::TextEdit::new("missing");
        ws.query_changed();
        assert_eq!(labels.caption(&ws, &drafts), None);
        ws.clear_search();
        drafts.configure("p".into(), vec![], Default::default(), false, "", None);
        *drafts.editable_files().unwrap().1 = rune::TextEdit::new("draft");
        assert_eq!(labels.caption(&ws, &drafts).as_deref(), Some("empty q"));
        ws.choose_scope("p", true);
        ws.threads[0].snoozed_until = None;
        ws.filter();
        assert_eq!(labels.caption(&ws, &drafts), None);
    }

    #[test]
    fn project_filters_follow_archive_restore_and_do_not_redirect_search_selection() {
        let project = |id: &str, archived: bool| {
            serde_json::from_value(json!({
                "id": id, "title": id, "path": id, "scratch": false, "archived": archived
            }))
            .unwrap()
        };
        let thread = |id: &str, project: &str, settled: bool| {
            serde_json::from_value(json!({
                "id": id, "project": project, "title": "Matching", "model": "test",
                "status": "idle", "settled": settled
            }))
            .unwrap()
        };
        let mut ws = Workspace::new();
        ws.replace(
            vec![project("p", false), project("q", false)],
            vec![thread("a", "p", false), thread("b", "q", true)],
        );
        ws.project_scope.choose("q", false, &ws.projects);
        ws.filter();
        assert!(ws.filtered.is_empty());
        assert_eq!(ws.settled, [1]);
        ws.show_settled = true;
        ws.filter();
        assert!(
            ws.filtered.is_empty(),
            "settled rows belong in their own section"
        );
        ws.search = rune::TextEdit::new("match");
        ws.query_changed();
        assert_eq!(ws.search_target.as_deref(), Some("b"));
        ws.choose_scope("p", true);
        assert_eq!(ws.filtered, [0, 1]);
        assert_eq!(ws.search_target.as_deref(), Some("b"));
        ws.replace(
            vec![project("p", false), project("q", true)],
            vec![thread("a", "p", false), thread("b", "q", true)],
        );
        assert_eq!(ws.filtered, [0]);
        assert_eq!(ws.search_target, None);
        ws.replace(
            vec![project("p", false), project("q", false)],
            vec![thread("a", "p", false), thread("b", "q", true)],
        );
        assert_eq!(ws.filtered, [0, 1]);
        ws.project_scope.choose("p", true, &ws.projects);
        assert_eq!(ws.project_scope.single(), Some("q"));
        ws.project_scope.choose("", false, &ws.projects);
        assert!(ws.project_scope.active.is_empty());
    }
}
