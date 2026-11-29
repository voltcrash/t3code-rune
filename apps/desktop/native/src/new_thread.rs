use super::{Desktop, Request, composer};
use crate::attachments::Selection as Attachment;
use rune::{El, TextEdit, TextStyle, col, row, spacer, text, tok};
use rune_kit::{Combobox, ComboboxOption, ComboboxState};
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Instant;
use uuid::Uuid;

use crate::permissions;
pub(super) type ProviderPermissions = HashMap<String, Vec<permissions::OptionRow>>;

#[derive(Clone, Deserialize)]
pub(super) struct Choice {
    id: String,
    name: String,
    provider: String,
    runtime: String,
    instance: String,
    preferred: bool,
}
#[derive(Default)]
pub(super) struct NewThreads {
    pub active: Option<String>,
    project_picker: ComboboxState,
    pub(crate) checkout_open: bool,
    drafts: HashMap<String, LaunchDraft>,
    preferred_by_project: HashMap<String, String>,
    discarded: Vec<DiscardedDraft>,
    pub(super) undo_until: f64,
    pub(super) undo_claimed: bool,
    pub(super) held_undo: bool,
    catalog_watch: Option<(u64, String, u64)>,
    catalog_dirty: bool,
}

struct DiscardedDraft {
    id: String,
    draft: LaunchDraft,
    preferred: bool,
}

struct LaunchDraft {
    project: String,
    created: Instant,
    sidebar_preview: Option<SidebarPreview>,
    prompt: TextEdit,
    files: Vec<Attachment>,
    base: TextEdit,
    checkout_branch: String,
    worktree: bool,
    checkout_override: Option<bool>,
    model: Option<String>,
    picked: Option<Choice>,
    choices: Vec<Choice>,
    permissions: ProviderPermissions,
    runtime_override: Option<String>,
    picker: ComboboxState,
    uncertain: bool,
}

pub(super) enum SidebarPreview {
    Text(String),
    Attachments(usize),
}

impl NewThreads {
    pub(super) fn provider_instance(&self) -> Option<&str> {
        self.drafts
            .get(self.active.as_deref()?)?
            .displayed_choice()
            .map(|c| c.instance.as_str())
    }
    pub(super) fn prompt(&self, id: &str) -> Option<&TextEdit> {
        self.drafts
            .get(id)
            .filter(|draft| !draft.uncertain)
            .map(|d| &d.prompt)
    }
    pub(super) fn active_project(&self) -> Option<&str> {
        Some(&self.drafts.get(self.active.as_ref()?)?.project)
    }
    pub(super) fn has_draft(&self, id: &str) -> bool {
        self.drafts.contains_key(id)
    }
    pub(super) fn projects_with_draft_content(&self) -> impl Iterator<Item = &str> {
        self.drafts
            .values()
            .filter(|draft| draft.has_content())
            .map(|draft| draft.project.as_str())
    }
    pub(super) fn sidebar_previews(
        &self,
    ) -> impl Iterator<Item = (&str, &str, Instant, &SidebarPreview)> {
        self.drafts.iter().filter_map(|(id, draft)| {
            Some((
                id.as_str(),
                draft.project.as_str(),
                draft.created,
                draft.sidebar_preview.as_ref()?,
            ))
        })
    }

    pub(super) fn leave(&mut self) {
        self.checkout_open = false;
        if let Some(id) = self.active.take()
            && let Some(draft) = self.drafts.get_mut(&id)
        {
            // The sidebar keeps the preview a draft had on entry until the user leaves it again.
            draft.sidebar_preview = draft.preview();
        }
    }
    fn activate(&mut self, id: &str) {
        if self.active.as_deref() != Some(id) {
            self.leave();
            self.active = Some(id.to_owned());
            self.catalog_dirty = true;
        }
        self.checkout_open = false;
        self.project_picker = ComboboxState::default();
    }
    pub(super) fn reopen(&mut self, id: &str) {
        self.activate(id);
        self.current().picker = ComboboxState::default();
    }
    pub fn configure(
        &mut self,
        project: String,
        choices: Vec<Choice>,
        permissions: ProviderPermissions,
        worktree: bool,
        base: &str,
        resume: Option<&str>,
    ) -> String {
        let reusable = |id: &&str| {
            self.drafts.get(*id).is_some_and(|draft| {
                draft.project == project && (draft.uncertain || !draft.has_content())
            })
        };
        let preferred = self.preferred_by_project.get(&project).map(String::as_str);
        let id = resume
            .filter(|id| {
                self.drafts
                    .get(*id)
                    .is_some_and(|draft| draft.project == project)
            })
            .or_else(|| preferred.filter(reusable))
            .or_else(|| self.active.as_deref().filter(reusable))
            .map(str::to_owned)
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        if resume.is_none() {
            self.preferred_by_project
                .insert(project.clone(), id.clone());
        }
        self.activate(&id);
        let draft = self
            .drafts
            .entry(id.clone())
            .or_insert_with(|| LaunchDraft {
                project,
                created: Instant::now(),
                sidebar_preview: None,
                prompt: TextEdit::new(""),
                files: vec![],
                base: TextEdit::new(base),
                checkout_branch: base.to_owned(),
                worktree,
                checkout_override: None,
                model: None,
                picked: None,
                choices: Vec::new(),
                permissions: Default::default(),
                runtime_override: None,
                picker: ComboboxState::default(),
                uncertain: false,
            });
        if !draft.uncertain {
            draft.update_models(choices, permissions);
            draft.checkout_branch = base.to_owned();
            draft.picker = ComboboxState::default();
        }
        id
    }
    pub(super) fn retarget(
        &mut self,
        id: &str,
        project: &crate::Project,
        worktree: bool,
        base: &str,
    ) {
        let Some(draft) = self.drafts.get_mut(id) else {
            return;
        };
        if draft.project == project.id || draft.uncertain || !draft.has_content() {
            return;
        }
        if self
            .preferred_by_project
            .get(&draft.project)
            .is_some_and(|preferred| preferred == id)
        {
            self.preferred_by_project.remove(&draft.project);
        }
        draft.project.clone_from(&project.id);
        draft.base = TextEdit::new(base);
        draft.worktree = !project.scratch && draft.checkout_override.unwrap_or(worktree);
        if let Some(previous) = self
            .preferred_by_project
            .insert(project.id.clone(), id.to_owned())
            && previous != id
            && self
                .drafts
                .get(&previous)
                .is_some_and(|old| !old.uncertain && !old.has_content())
        {
            self.forget(&previous);
        }
    }

    pub fn mark_unconfirmed(&mut self, id: &str, uncertain: bool) {
        if let Some(draft) = self.drafts.get_mut(id) {
            draft.uncertain = uncertain;
        }
    }
    pub fn forget(&mut self, id: &str) {
        if let Some(draft) = self.drafts.remove(id)
            && self
                .preferred_by_project
                .get(&draft.project)
                .is_some_and(|preferred| preferred == id)
        {
            self.preferred_by_project.remove(&draft.project);
        }
        if self.active.as_deref() == Some(id) {
            self.active = None;
        }
    }
    pub(super) fn can_discard(&self, id: &str) -> bool {
        self.drafts
            .get(id)
            .is_some_and(|d| !d.uncertain && d.sidebar_preview.is_some())
    }

    pub(super) fn discard(&mut self, id: &str, now: f64) -> bool {
        self.expire_discards(now);
        if !self.can_discard(id) {
            return false;
        }
        if self.active.as_deref() == Some(id) {
            self.leave();
        }
        let (id, draft) = self.drafts.remove_entry(id).unwrap();
        let preferred = self.preferred_by_project.get(&draft.project) == Some(&id);
        if preferred {
            self.preferred_by_project.remove(&draft.project);
        }
        self.discarded.push(DiscardedDraft {
            id,
            draft,
            preferred,
        });
        self.undo_until = now + 5.;
        self.undo_claimed = true;
        true
    }

    pub(super) fn discarded_count(&self) -> usize {
        self.discarded.len()
    }

    pub(super) fn expire_discards(&mut self, now: f64) -> bool {
        if self.discarded.is_empty() || now < self.undo_until {
            return false;
        }
        self.discarded.clear();
        self.undo_claimed = false;
        true
    }

    pub(super) fn undo_discards(&mut self, now: f64) -> bool {
        self.expire_discards(now);
        if self.discarded.is_empty() {
            return false;
        }
        for DiscardedDraft {
            id,
            draft,
            preferred,
        } in self.discarded.drain(..)
        {
            if preferred {
                self.preferred_by_project
                    .entry(draft.project.clone())
                    .or_insert_with(|| id.clone());
            }
            self.drafts.insert(id, draft);
        }
        self.undo_claimed = false;
        true
    }

    pub fn retain(&mut self, available: impl Fn(&str) -> bool) {
        self.drafts.retain(|_, draft| available(&draft.project));
        self.discarded.retain(|item| available(&item.draft.project));
        self.preferred_by_project
            .retain(|_, id| self.drafts.contains_key(id));
        if self
            .active
            .as_ref()
            .is_some_and(|id| !self.drafts.contains_key(id))
        {
            self.active = None;
        }
    }
    pub(super) fn editable_files(&mut self) -> Option<(&mut Vec<Attachment>, &mut TextEdit)> {
        let draft = self.current();
        (!draft.uncertain).then_some((&mut draft.files, &mut draft.prompt))
    }
    pub(super) fn picker_options(&self) -> Option<(&[permissions::OptionRow], &str)> {
        let draft = self.drafts.get(self.active.as_ref()?)?;
        if draft.uncertain || draft.permission_options().is_empty() {
            return None;
        }
        Some((
            draft.permission_options(),
            draft.permission().map_or("", |p| p.mode.as_str()),
        ))
    }
    pub(super) fn select_permission(&mut self, mode: &str) -> bool {
        if self.active.is_none() {
            return false;
        }
        let draft = self.current();
        if draft.uncertain
            || !draft
                .permission_options()
                .iter()
                .any(|p| p.mode == mode && p.denied.is_none())
        {
            return false;
        }
        draft.runtime_override = Some(mode.into());
        true
    }
    pub(super) fn toggle_models(&mut self, tx: &mut rune::Tx) {
        let draft = self.current();
        if draft.uncertain {
            return;
        }
        draft.picker.step(rune_kit::ComboboxEvent::Toggle {
            current: draft.model.as_deref(),
        });
        tx.focus(
            if draft.picker.is_open() {
                "search"
            } else {
                "launch-model-trigger"
            },
            true,
        );
    }
    fn current(&mut self) -> &mut LaunchDraft {
        self.drafts
            .get_mut(self.active.as_deref().expect("open thread draft"))
            .expect("known project")
    }
}

impl LaunchDraft {
    fn preview(&self) -> Option<SidebarPreview> {
        if let Some(line) = self.prompt.text.trim().lines().next() {
            return Some(SidebarPreview::Text(line.into()));
        }
        let files = self
            .files
            .iter()
            .filter(|f| f.selected(&self.prompt))
            .count();
        (files > 0).then_some(SidebarPreview::Attachments(files))
    }
    fn update_models(&mut self, choices: Vec<Choice>, permissions: ProviderPermissions) {
        if self.picked.is_none() {
            self.model = choices
                .iter()
                .find(|choice| choice.preferred)
                .or_else(|| {
                    choices
                        .iter()
                        .find(|choice| Some(&choice.id) == self.model.as_ref())
                })
                .or_else(|| choices.first())
                .map(|choice| choice.id.clone());
        }
        self.choices = choices;
        self.permissions = permissions;
    }
    fn select_model(&mut self, id: &str) {
        if let Some(choice) = self.choices.iter().find(|choice| choice.id == id) {
            self.model = Some(choice.id.clone());
            self.picked = Some(choice.clone());
        }
    }
    fn choice(&self) -> Option<&Choice> {
        self.choices
            .iter()
            .find(|choice| Some(&choice.id) == self.model.as_ref())
    }
    fn displayed_choice(&self) -> Option<&Choice> {
        self.choice().or(self.picked.as_ref())
    }
    fn permission_options(&self) -> &[permissions::OptionRow] {
        self.choice()
            .and_then(|choice| self.permissions.get(&choice.instance))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    fn permission(&self) -> Option<&permissions::OptionRow> {
        let choice = self.choice()?;
        let mode = self.runtime_override.as_deref().unwrap_or(&choice.runtime);
        self.permission_options()
            .iter()
            .find(|p| p.mode == mode && p.denied.is_none())
    }
    fn has_content(&self) -> bool {
        !self.prompt.text.trim().is_empty() || self.files.iter().any(|f| f.selected(&self.prompt))
    }
    fn ready(&self, worktree: bool) -> bool {
        self.permission().is_some()
            && self.has_content()
            && (!worktree || !self.base.text.trim().is_empty())
    }
}

impl Desktop {
    pub(crate) fn details_checkout(&self) -> (bool, bool) {
        if !self.draft_offers_workspace_modes() {
            return (false, false);
        }
        self.new_threads
            .active
            .as_ref()
            .and_then(|id| self.new_threads.drafts.get(id))
            .map_or((false, false), |d| (d.worktree, !d.uncertain))
    }
    pub(crate) fn set_details_checkout(&mut self, worktree: bool) {
        if self.details_checkout().1 {
            let draft = self.new_threads.current();
            draft.worktree = worktree;
            draft.checkout_override = Some(worktree);
        }
    }

    fn model_watch_target(&self) -> Option<(u64, &str)> {
        let id = self.new_threads.active.as_deref()?;
        let draft = self.new_threads.drafts.get(id)?;
        if draft.uncertain || !self.can_operate {
            return None;
        }
        Some((self.workspace.feed?, &draft.project))
    }

    pub(super) fn sync_draft_model_watch(&mut self) {
        if self.pending {
            return;
        }
        let target = self.model_watch_target();
        let previous = self.new_threads.catalog_watch.as_ref();
        if !self.new_threads.catalog_dirty
            && target == previous.map(|(watch, id, _)| (*watch, id.as_str()))
        {
            return;
        }
        let next = target.map(|(watch, id)| (watch, id.to_owned()));
        self.new_threads.catalog_dirty = false;
        let old = self.new_threads.catalog_watch.take();
        if let Some((watch, project)) = next {
            let operation = self.next_request_id();
            if self.write_request(
                Some(operation),
                Request::WatchDraftModels {
                    watch,
                    project: Some(&project),
                },
            ) {
                self.new_threads.catalog_watch = Some((watch, project, operation));
            }
        } else if let Some((watch, _, _)) = old {
            self.write_request(
                None,
                Request::WatchDraftModels {
                    watch,
                    project: None,
                },
            );
        }
    }

    pub(super) fn receive_draft_models(
        &mut self,
        watch: u64,
        project: &str,
        operation: Option<u64>,
        choices: Vec<Choice>,
        permissions: ProviderPermissions,
    ) {
        if self.model_watch_target() == Some((watch, project))
            && self
                .new_threads
                .catalog_watch
                .as_ref()
                .is_some_and(|(w, id, op)| *w == watch && id == project && Some(*op) == operation)
        {
            if self.pending {
                self.new_threads.catalog_dirty = true;
                return;
            }
            self.new_threads
                .current()
                .update_models(choices, permissions);
        }
    }
    pub fn prepare_thread(&mut self, project: &str) {
        self.prepare_project_draft(Some(project), None);
    }

    pub(super) fn prepare_scratch(&mut self) {
        self.prepare_project_draft(None, None);
    }

    fn prepare_project_draft(&mut self, project: Option<&str>, draft: Option<String>) {
        if !self.can_operate || self.pending {
            return;
        }
        let request = match project {
            Some(project) => Request::PrepareThread {
                project: project.to_owned(),
                draft,
            },
            None if self.workspace.scratch_available => Request::PrepareScratch { draft },
            None => return,
        };
        self.close_sidebar_drawer();
        self.send(request);
    }

    fn choose_composer_project(&mut self, project: Option<&str>) {
        let Some(id) = self.new_threads.active.as_ref() else {
            return;
        };
        let draft = &self.new_threads.drafts[id];
        if Some(draft.project.as_str()) != project {
            let written = (!draft.uncertain && draft.has_content()).then(|| id.clone());
            self.prepare_project_draft(project, written);
        }
    }

    pub(super) fn launch(&mut self) {
        if self.finish_dictation(true) {
            return;
        }
        if self.pending || !self.can_operate || self.submit_after_paste() {
            return;
        }
        let Some(operation) = self.new_threads.active.clone() else {
            return;
        };
        let worktree = self.details_checkout().0;
        let draft = self.new_threads.current();
        if !draft.ready(worktree) {
            return;
        }
        let Some(choice) = draft.choice() else {
            return;
        };
        let request = Request::LaunchThread {
            runtime: choice.runtime.clone(),
            runtime_override: draft.runtime_override.clone(),
            project: draft.project.clone(),
            model: draft.model.clone().unwrap(),
            text: crate::mentions::prompt(&draft.prompt),
            files: draft
                .files
                .iter()
                .filter(|f| f.selected(&draft.prompt))
                .cloned()
                .collect(),
            operation,
            base: worktree.then(|| draft.base.text.trim().to_owned()),
        };
        self.send(request);
    }
}

pub(super) fn view(
    s: &Desktop,
    record: &crate::workspace::Project,
    theme: &tok::Theme,
    cx: &rune::Cx<Desktop>,
    lane: crate::workspace::thread_details::Lane,
    overlays: &mut Vec<El>,
    draft_preview: &mut Option<El>,
) -> El {
    let (project, title, scratch) = (record.id.as_str(), record.title.as_str(), record.scratch);
    let dark = s.dark(cx);
    let kit = &s.contrast.kit(dark);
    let width = cx
        .layout_size("thread-titlebar")
        .map_or(840., |size| size[0]);
    let [viewport_width, viewport_height] = cx.layout_size("workspace").unwrap_or([1100., 780.]);
    let heading_width = (width - lane.left - lane.right)
        .clamp(0., s.chat_width.limit().unwrap_or(1024.).min(1024.));
    let compact = width < 404.;
    let id = s.new_threads.active.as_ref().expect("open draft");
    let draft = &s.new_threads.drafts[id];
    let locked = s.pending || draft.uncertain;
    let target = super::attachments::Target::Draft(id.clone());
    s.mentions.view(&target, cx, kit, overlays);
    let field = composer::input(
        cx,
        "new-thread-prompt",
        &draft.prompt,
        &s.composer_hints.message,
        theme,
        |field| {
            if s.dictating(&target) {
                return super::dictation::recording_field(field);
            }
            let field = field
                .label("Message")
                .disabled(locked)
                .on_edit(|s: &mut Desktop| &mut s.new_threads.current().prompt)
                .on_input_change(|s: &mut Desktop, _| {
                    s.new_threads.undo_claimed = false;
                    let draft = s.new_threads.current();
                    crate::attachments::release_unreachable(&mut draft.files, &draft.prompt);
                })
                .on_submit(|s: &mut Desktop, _| s.launch());
            target.input(field, &s.copied_files, &draft.files)
        },
    );
    let options = draft
        .choices
        .iter()
        .map(|c| {
            let mut item = ComboboxOption::new(&c.id, &c.name);
            item.detail = c.provider.clone();
            item
        })
        .collect::<Vec<_>>();
    let selected = draft.displayed_choice();
    let model = Combobox::new(
        "launch-model",
        &draft.picker,
        &options,
        |s: &mut Desktop| &mut s.new_threads.current().picker,
    )
    .disabled(locked)
    .label("Model")
    .current(draft.model.as_deref())
    .trigger(crate::models::trigger(
        s,
        selected.map(|c| c.instance.as_str()),
        selected
            .map(|c| c.name.as_str())
            .unwrap_or("Choose a model"),
        theme,
        !locked,
        cx,
    ))
    .placeholder("Choose a model")
    .search_placeholder("Search models")
    .on_choose(|s, id, _| {
        if !s.pending {
            s.new_threads.current().select_model(id);
        }
    })
    .build(kit, overlays);
    let mut controls = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(target.button(theme, locked));
    let mut footer = s.chat_width.lane(row()).center_y().gap(6.);
    let offers_modes = s.draft_offers_workspace_modes();
    if offers_modes {
        footer = footer.child(crate::workspace::thread_details::checkout::control(
            s,
            compact,
            viewport_width < 640.,
            theme,
            kit,
            overlays,
        ));
    }
    footer = footer.child(spacer());
    if offers_modes && draft.worktree {
        footer = footer.child(
            s.workspace_input(&draft.base, TextStyle::new(12.0, 400.0))
                .key("launch-base")
                .label("Base branch")
                .single_line()
                .w(100.)
                .h(26.)
                .color(theme.text)
                .placeholder("Base branch", theme.text_secondary)
                .disabled(locked)
                .on_edit(|s: &mut Desktop| &mut s.new_threads.current().base),
        );
    } else if offers_modes && !draft.checkout_branch.is_empty() && draft.checkout_branch != "HEAD" {
        footer = footer.child(permissions::branch_label(
            &draft.checkout_branch,
            theme,
            compact,
        ));
    }
    if !draft.permission_options().is_empty() {
        footer = footer.child(permissions::control(
            s,
            draft
                .permission()
                .map(|p| (p.mode.as_str(), p.label.as_str())),
            theme,
            kit,
            overlays,
            locked,
            compact,
        ));
    }
    controls = controls.child(spacer());
    controls = controls.child(model);
    if !locked && let Some(button) = s.dictation_button(&target, theme) {
        controls = controls.child(button);
    }
    controls = controls.child(s.send_button(
        cx,
        theme,
        if draft.uncertain {
            "Retry launch"
        } else {
            "Start thread"
        },
        !s.pending && (draft.ready(offers_modes && draft.worktree) || s.dictating(&target)),
        Desktop::launch,
    ));
    let heading_font = if viewport_width >= 640. {
        TextStyle::new(30., 400.).tracking(-0.75).lh(36.)
    } else {
        TextStyle::new(24., 400.).tracking(-0.6).lh(32.)
    };
    let project_font = TextStyle {
        weight: 500.,
        ..heading_font
    };
    let prefix = "What should we build in";
    let inline = !scratch
        && viewport_width >= 1024.
        && rune::text::advance(prefix, heading_font)
            + 8.
            + rune::text::advance(title, project_font)
            + rune::text::advance("?", heading_font)
            <= heading_width;
    let show_question = scratch || viewport_height > 448.;
    let project_options = s.workspace.launch_projects();
    let project_picker = Combobox::new(
        "launch-project",
        &s.new_threads.project_picker,
        &project_options,
        |s: &mut Desktop| &mut s.new_threads.project_picker,
    )
    .disabled(s.pending)
    .current(Some(project))
    .label("Project")
    .search_placeholder("Search projects")
    .trigger(
        row()
            .label("Project")
            .help(if scratch { "No project" } else { title })
            .role("button")
            .focusable(true)
            .shrink()
            .child(
                text(if scratch { "No project" } else { title })
                    .truncate()
                    .max_w(heading_width)
                    .font(if inline {
                        project_font
                    } else if scratch {
                        TextStyle::new(14., 400.).lh(24.)
                    } else {
                        TextStyle::new(16., 500.).lh(24.)
                    })
                    .color(if scratch {
                        theme.text_secondary
                    } else {
                        theme.text
                    }),
            ),
    )
    .on_choose(|s, id, _| s.choose_composer_project(Some(id)))
    .build(kit, overlays);
    let mut headline = if inline { row() } else { col() };
    headline = headline.w(heading_width).center().gap(8.);
    if show_question {
        let question = if scratch {
            "What should we work on?"
        } else if inline {
            prefix
        } else {
            "What should we build?"
        };
        headline = headline.child(
            text(question)
                .max_w(heading_width)
                .wrap()
                .font(heading_font)
                .color(theme.text),
        );
    }
    let mut selector = row().center_y().min_w(0.).child(project_picker);
    if inline && show_question {
        selector = selector.child(text("?").font(heading_font).color(theme.text));
    }
    let mut heading = col().items_center().gap(8.).child(headline.child(selector));
    if !scratch && s.workspace.scratch_available {
        heading = heading.child(super::workspace::action(
            "or start without a project",
            theme,
            !s.pending,
            |s| s.choose_composer_project(None),
        ));
    }
    let list = target.list(&draft.files, &draft.prompt, theme, locked, s, draft_preview);
    let surface = composer::surface(
        s.composer_card(theme, dark).key("composer-new-thread"),
        field,
        controls,
        list,
        Some(footer),
        lane,
    )
    .pt(0.)
    .pb(28.);
    let top = col()
        .w_full()
        .grow(1.)
        .justify_end()
        .items_center()
        .child(lane.pad(row().w_full().justify_center().child(heading.pb(16.))));
    let mut content = col()
        .key("new-thread-body")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        })
        .items_center()
        .child(top)
        .child(target.drop_area(surface, locked));
    if draft.uncertain {
        content = content.child(
            text("Delivery is unconfirmed. Retry to recover this thread.")
                .color(theme.text_secondary),
        );
    }
    if draft.choices.is_empty() {
        content = content
            .child(text("No available models for this project.").color(theme.text_secondary));
    }
    if viewport_height > 544. {
        content = content.child(spacer());
    }
    content
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_previews_change_when_leaving_a_draft() {
        let mut drafts = NewThreads::default();
        let a = drafts.configure("a".into(), vec![], Default::default(), false, "", None);
        drafts.current().prompt = TextEdit::new("  Original title\nSecond line  ");
        assert!(drafts.sidebar_previews().next().is_none());
        let b = drafts.configure("b".into(), vec![], Default::default(), false, "", None);
        assert!(
            matches!(drafts.sidebar_previews().next(), Some((_, "a", _, SidebarPreview::Text(s))) if s == "Original title")
        );
        drafts.current().files.push(Attachment::local("photo.png"));
        drafts.reopen(&a);
        drafts.current().prompt = TextEdit::new("Edited title");
        drafts.configure("a".into(), vec![], Default::default(), false, "", Some(&a));
        assert!(
            matches!(&drafts.current().sidebar_preview, Some(SidebarPreview::Text(s)) if s == "Original title")
        );
        drafts.leave();
        assert!(
            matches!(&drafts.drafts[&a].sidebar_preview, Some(SidebarPreview::Text(s)) if s == "Edited title")
        );
        assert!(matches!(
            drafts.drafts[&b].sidebar_preview,
            Some(SidebarPreview::Attachments(1))
        ));
        drafts.reopen(&a);
        drafts.current().prompt.clear();
        drafts.leave();
        assert!(drafts.drafts[&a].sidebar_preview.is_none());
        drafts.forget(&b);
        assert!(drafts.sidebar_previews().next().is_none());
    }

    #[test]
    fn discarding_drafts_restores_each_original_until_the_notice_expires() {
        let mut drafts = NewThreads::default();
        let start = |drafts: &mut NewThreads| {
            drafts.configure("p".into(), vec![], Default::default(), false, "main", None)
        };
        let first = start(&mut drafts);
        drafts.current().prompt.insert("first task");
        let second = start(&mut drafts);
        drafts.current().files.push(Attachment::local("photo.png"));
        drafts.leave();
        assert!(drafts.discard(&first, 1.));
        assert!(drafts.discard(&second, 3.));
        let third = start(&mut drafts);
        drafts.current().prompt.insert("third task");
        assert!(drafts.undo_discards(7.));
        assert_eq!(drafts.active.as_ref(), Some(&third));
        assert_eq!(drafts.current().prompt.text, "third task");
        drafts.reopen(&first);
        assert_eq!(drafts.current().prompt.text, "first task");
        drafts.reopen(&second);
        assert_eq!(drafts.current().files[0].path, "photo.png");
        drafts.mark_unconfirmed(&second, true);
        assert!(!drafts.discard(&second, 10.));
        assert!(drafts.discard(&first, 10.));
        assert!(!drafts.undo_discards(15.));
        assert!(!drafts.has_draft(&first));
        drafts.mark_unconfirmed(&second, false);
        assert!(drafts.discard(&second, 16.));
        drafts.retain(|_| false);
        assert!(!drafts.undo_discards(17.));
    }

    #[test]
    fn new_threads_in_the_same_project_keep_separate_prompts() {
        let mut drafts = NewThreads::default();
        let start = |drafts: &mut NewThreads| {
            drafts.configure("p".into(), vec![], Default::default(), false, "main", None)
        };
        let first = start(&mut drafts);
        drafts.current().prompt.insert("first task");
        let second = start(&mut drafts);
        assert!(drafts.current().prompt.text.is_empty());
        assert_ne!(first, second);
        start(&mut drafts);
        assert_eq!(drafts.active.as_ref(), Some(&second));
        drafts.current().files.push(Attachment::local("photo.png"));
        let newer = start(&mut drafts);
        assert_eq!(drafts.sidebar_previews().count(), 2);
        drafts.reopen(&first);
        assert_eq!(drafts.current().prompt.text, "first task");
        drafts.forget(&second);
        assert_eq!(drafts.active.as_ref(), Some(&first));
        assert!(drafts.has_draft(&first));
        assert!(!drafts.has_draft(&second));
        drafts.reopen(&newer);
        drafts.current().prompt.insert("newer task");
        drafts.reopen(&first);
        drafts.current().prompt.clear();
        start(&mut drafts);
        assert_eq!(drafts.active.as_ref(), Some(&first));
        drafts.leave();
        start(&mut drafts);
        assert_eq!(drafts.active.as_ref(), Some(&first));
    }

    #[test]
    fn choosing_another_project_keeps_the_written_draft() {
        let mut app = Desktop::new();
        let prepare = |app: &mut Desktop, project: &str, scratch: bool, worktree: bool| {
            let record = serde_json::from_value(serde_json::json!({
                "id":project, "title":project, "path":project, "scratch":scratch, "archived":false
            }))
            .unwrap();
            app.pending = true;
            app.request_draft = app.new_threads.active.clone();
            app.receive(crate::WorkerMessage {
                id: Some(app.request_id),
                reply: crate::Reply::LaunchOptions {
                    record,
                    project: project.into(),
                    choices: vec![],
                    permissions: Default::default(),
                    base: format!("{project}-main"),
                    worktree,
                },
            });
        };
        let drafts = &mut app.new_threads;
        let empty = drafts.configure(
            "scratch".into(),
            vec![],
            Default::default(),
            false,
            "",
            None,
        );
        let sibling = drafts.configure("b".into(), vec![], Default::default(), false, "", None);
        drafts.current().prompt.insert("separate draft");
        let id = drafts.configure("a".into(), vec![], Default::default(), false, "", None);
        drafts.current().files.push(Attachment::local("photo.png"));
        prepare(&mut app, "b", false, true);
        assert_eq!(app.new_threads.active.as_ref(), Some(&id));
        let moved = app.new_threads.current();
        assert_eq!(moved.files[0].path, "photo.png");
        assert!(moved.worktree);
        assert_eq!(moved.base.text, "b-main");
        assert_eq!(app.new_threads.preferred_by_project.get("b"), Some(&id));
        assert!(!app.new_threads.preferred_by_project.contains_key("a"));
        assert_eq!(
            app.new_threads.drafts[&sibling].prompt.text,
            "separate draft"
        );
        app.set_details_checkout(true);
        prepare(&mut app, "scratch", true, false);
        assert!(!app.new_threads.current().worktree);
        assert!(!app.new_threads.has_draft(&empty));
        prepare(&mut app, "a", false, false);
        assert!(app.new_threads.current().worktree);
        assert_eq!(app.new_threads.current().base.text, "a-main");
    }

    #[test]
    fn plain_folder_launch_uses_root_and_preserves_the_worktree_preference() {
        use serde_json::{Value, json};
        #[cfg(unix)]
        use std::os::fd::OwnedFd as PipeHandle;
        #[cfg(windows)]
        use std::os::windows::io::OwnedHandle as PipeHandle;

        let mut app = Desktop::new();
        app.can_operate = true;
        app.workspace.feed = Some(5);
        app.workspace.upsert_project(
            serde_json::from_value(json!({
                "id": "p", "title": "Plain", "path": "/plain", "scratch": false, "archived": false
            }))
            .unwrap(),
        );
        let choices = serde_json::from_value(json!([{
            "id":"one", "name":"One", "instance":"replay", "provider":"Replay",
            "runtime":"full-access", "preferred":true
        }]))
        .unwrap();
        let permissions = serde_json::from_value(json!({
            "replay": [{"mode":"full-access", "label":"Full access", "description":""}]
        }))
        .unwrap();
        app.new_threads
            .configure("p".into(), choices, permissions, true, "", None);
        app.new_threads.current().prompt.insert("hello");
        let (reader, writer) = std::io::pipe().unwrap();
        app.output = Some(PipeHandle::from(writer).into());
        assert!(app.sync_git());
        let watch = Some(app.last_id);
        let shortcut = rune::KeyEvent {
            key: rune::Key::Command('x'),
            mods: rune::Mods {
                shift: true,
                ..Default::default()
            },
        };
        let mut tx = rune::Tx::default();
        assert!(app.workspace_mode_shortcut(&shortcut, &mut tx));
        assert!(app.new_threads.checkout_open);
        app.pending = true;
        app.reconcile_details();
        app.pending = false;
        assert!(!app.new_threads.checkout_open);
        assert!(app.workspace_mode_shortcut(&shortcut, &mut tx));
        app.git_status(5, watch, true, false);
        app.reconcile_details();
        assert!(!app.new_threads.checkout_open);
        assert!(!app.workspace_mode_shortcut(&shortcut, &mut tx));
        assert_eq!(app.details_checkout(), (false, false));
        app.launch();
        drop(app.output.take());
        let messages = serde_json::Deserializer::from_reader(reader)
            .into_iter::<Value>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[1]["type"], "launchthread");
        assert_eq!(messages[1].get("base"), Some(&Value::Null));
        app.git_status(5, watch, false, false);
        assert_eq!(app.details_checkout(), (true, true));
    }

    #[test]
    fn returning_to_a_project_preserves_its_draft_and_pending_launch_identity() {
        let choice = |id: &str| Choice {
            id: id.into(),
            name: id.into(),
            provider: "Replay".into(),
            instance: "replay".into(),
            runtime: "approval-required".into(),
            preferred: true,
        };
        let modes = || {
            serde_json::from_str(r#"{"replay":[{"mode":"approval-required","label":"Supervised","description":""}]}"#).unwrap()
        };
        let mut drafts = NewThreads::default();
        drafts.configure(
            "a".into(),
            vec![choice("one")],
            modes(),
            false,
            "main",
            None,
        );
        drafts
            .editable_files()
            .unwrap()
            .0
            .push(Attachment::local("photo.png"));
        assert!(drafts.current().ready(false));
        drafts.current().runtime_override = Some("approval-required".into());
        let original = drafts.active.clone().unwrap();
        let mut app = Desktop::new();
        app.workspace.feed = Some(5);
        app.can_operate = true;
        app.new_threads = drafts;
        let update = |app: &mut Desktop, watch: u64, name: &str| {
            let message = serde_json::json!({
                "type": "draftmodels", "watch": watch, "project": "a", "id": 7,
                "choices": [{"id":name,"name":name,"provider":"Replay","instance":"replay",
                    "runtime":"approval-required","preferred":true}],
                "permissions": {"replay":[{"mode":"approval-required","label":"Supervised","description":""}]},
            });
            app.receive(serde_json::from_value(message).unwrap());
        };
        app.new_threads.catalog_watch = Some((5, "a".into(), 7));
        app.new_threads
            .current()
            .picker
            .step(rune_kit::ComboboxEvent::Toggle {
                current: Some("one"),
            });
        update(&mut app, 5, "live");
        assert_eq!(app.new_threads.current().model.as_deref(), Some("live"));
        assert!(app.new_threads.current().picker.is_open());
        app.new_threads.current().select_model("live");
        update(&mut app, 5, "other");
        assert_eq!(app.new_threads.current().model.as_deref(), Some("live"));
        assert!(!app.new_threads.current().ready(false));
        assert_eq!(app.new_threads.provider_instance(), Some("replay"));
        update(&mut app, 5, "live");
        assert!(app.new_threads.current().ready(false));
        app.new_threads.current().picked = None;
        update(&mut app, 5, "one");
        update(&mut app, 4, "stale");
        assert_eq!(app.new_threads.current().model.as_deref(), Some("one"));
        app.pending = true;
        update(&mut app, 5, "during-launch");
        assert_eq!(app.new_threads.current().model.as_deref(), Some("one"));
        let mut drafts = app.new_threads;
        drafts.mark_unconfirmed(&original, true);
        drafts.configure("b".into(), vec![choice("two")], modes(), true, "main", None);
        assert!(drafts.current().prompt.text.is_empty());
        assert!(drafts.projects_with_draft_content().eq(["a"]));
        drafts.configure(
            "a".into(),
            vec![choice("one")],
            modes(),
            false,
            "main",
            None,
        );
        assert_eq!(drafts.active.as_ref(), Some(&original));
        assert_eq!(drafts.current().files[0].path, "photo.png");
        assert!(drafts.editable_files().is_none());
        drafts.configure(
            "a".into(),
            vec![choice("replacement")],
            modes(),
            false,
            "main",
            None,
        );
        assert_eq!(drafts.active.as_ref(), Some(&original));
        assert_eq!(drafts.current().model.as_deref(), Some("one"));
        drafts.mark_unconfirmed(&original, false);
        drafts.configure(
            "a".into(),
            vec![choice("replacement")],
            modes(),
            false,
            "main",
            Some(&original),
        );
        assert_eq!(drafts.active.as_ref(), Some(&original));
        assert_eq!(drafts.current().model.as_deref(), Some("replacement"));
        assert_eq!(
            drafts.current().permission().unwrap().mode,
            "approval-required"
        );
        let mut changed = choice("replacement");
        changed.runtime = "full-access".into();
        let permissions = serde_json::from_str(
            r#"{"replay":[{"mode":"full-access","label":"Full access","description":""}]}"#,
        )
        .unwrap();
        drafts.configure(
            "a".into(),
            vec![changed],
            permissions,
            false,
            "main",
            Some(&original),
        );
        assert!(!drafts.current().ready(false));
        drafts.retain(|id| id == "b");
        assert!(drafts.active.is_none());
    }
}
