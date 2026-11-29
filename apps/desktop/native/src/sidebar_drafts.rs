use super::{Desktop, NEW_THREAD_ICON, label, sidebar_border};
use crate::new_thread::SidebarPreview;
use rune::{El, col, el, icon, row, tok};
use serde::Deserialize;
use std::cmp::Reverse;

#[derive(Deserialize)]
pub(crate) struct Labels {
    unsent: String,
    attachments: Vec<String>,
    undo: Option<UndoLabels>,
}

#[derive(Deserialize)]
struct UndoLabels {
    discard: String,
    one: String,
    multiple: String,
    action: String,
}

impl Desktop {
    fn discard_sidebar_draft(&mut self, id: &str, tx: &mut rune::Tx) {
        self.workspace.draft_menu = None;
        if self.pending {
            return;
        }
        let active = self.new_threads.active.as_deref() == Some(id);
        if !self.new_threads.discard(id, tx.clock()) {
            return;
        }
        tx.wake_at(self.new_threads.undo_until);
        if active {
            self.history.replace(crate::navigation::Page::Home);
            self.show_projects();
            let request = self.next_request_id();
            self.landing = crate::navigation::Landing::Choosing(request);
            self.write_request(Some(request), crate::Request::PickLandingProject);
        }
        self.history.retain(&self.workspace, &self.new_threads);
    }

    pub(crate) fn workspace_input(&self, edit: &rune::TextEdit, style: rune::TextStyle) -> El {
        let field = rune::text_input(edit, style);
        if self.new_threads.discarded_count() == 0 && !self.new_threads.held_undo {
            return field;
        }
        field
            .on_input_key(|s: &mut Desktop, ev, tx| s.undo_sidebar_drafts_key(ev, tx, true))
            .on_input_change(|s: &mut Desktop, _| s.new_threads.undo_claimed = false)
    }

    pub(crate) fn undo_sidebar_drafts_key(
        &mut self,
        ev: &rune::KeyEvent,
        tx: &mut rune::Tx,
        editing: bool,
    ) -> bool {
        if (!self.new_threads.held_undo && self.new_threads.discarded_count() == 0)
            || matches!(ev.key, rune::Key::Modifier { .. })
        {
            return false;
        }
        let undo = ev.is_command('z') && !ev.mods.shift && !ev.mods.alt;
        if tx.key_repeat() {
            return self.new_threads.held_undo && undo;
        }
        self.new_threads.held_undo = false;
        if !undo {
            self.new_threads.undo_claimed = false;
            return false;
        }
        if self.settings_open
            || self.workspace.usage.open
            || self.palette.is_some()
            || self.update.open
            || !self.pairing_offers.is_empty()
            || self.script_editor_open()
            || self.permission_menu.is_some()
            || matches!(
                tx.focused(),
                Some("search" | "thread-terminal-grid" | "browser-page")
            )
            || (editing
                && !(self.new_threads.undo_claimed && self.workspace.row_clock.mounted.get()))
        {
            return false;
        }
        let restored = self.new_threads.undo_discards(tx.clock());
        self.new_threads.held_undo = restored;
        restored
    }
}

const UNDO: rune::Icon = rune::Icon {
    name: "undo",
    view: 24.,
    body: r#"<path d="m9 14-5-5 5-5M4 9h10a6 6 0 0 1 0 12h-2" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub(super) fn notice(s: &Desktop, cx: &rune::Cx<Desktop>, theme: &tok::Theme) -> Option<El> {
    let count = s.new_threads.discarded_count();
    if count == 0 {
        return None;
    }
    let labels = s.workspace.sidebar_draft_labels.as_ref()?.undo.as_ref()?;
    let summary = if count == 1 {
        labels.one.clone()
    } else {
        labels.multiple.replace("{count}", &count.to_string())
    };
    let width = cx.layout_size("draft-undo-slot").map_or(0., |size| size[0]);
    let style = rune::TextStyle::new(11., 400.);
    let action_width = rune::text::advance(&labels.action, rune::TextStyle::new(11., 500.)).ceil();
    let mut slot = row()
        .key("draft-undo-slot")
        .w(0.)
        .grow(1.)
        .min_w(0.)
        .h(24.)
        .gap(4.)
        .center_y()
        .justify_end()
        .clip_rounded(0.)
        .role("status")
        .label(format!("{summary} {}", labels.action));
    if width >= action_width + 4. + rune::text::advance(&summary, style).ceil() {
        slot = slot.child(label(&summary, 11., 400., theme.text_secondary));
    }
    let button = el()
        .key("undo-discard-drafts")
        .role("button")
        .label(&labels.action)
        .help(&labels.action)
        .focusable(true)
        .h(24.)
        .center()
        .no_window_drag()
        .on_press_tx(|s: &mut Desktop, tx| {
            s.new_threads.undo_discards(tx.clock());
        });
    Some(slot.child(if width >= action_width {
        button
            .hover_group()
            .child(label(&labels.action, 11., 500., theme.text))
            .child(
                el().absolute(0., 19.)
                    .w_full()
                    .h(1.)
                    .fill(theme.text)
                    .group_opacity(0., 1.),
            )
    } else {
        button.w(16.).child(icon(&UNDO, 16.).color(theme.text))
    }))
}

pub(super) fn has_content(s: &Desktop) -> bool {
    s.workspace.sidebar_draft_labels.is_some()
        && s.new_threads
            .projects_with_draft_content()
            .any(|id| s.workspace.project_scope.includes(id))
}

pub(super) fn rows(
    s: &Desktop,
    theme: &tok::Theme,
    dark: bool,
    overlays: &mut Vec<El>,
) -> Option<El> {
    let ws = &s.workspace;
    let labels = ws.sidebar_draft_labels.as_ref()?;
    let mut drafts = s
        .new_threads
        .sidebar_previews()
        .filter(|(_, project, _, _)| ws.project_scope.includes(project))
        .filter_map(|(id, project, created, preview)| {
            let project = ws.project(project).filter(|p| !p.archived)?;
            let title = match preview {
                SidebarPreview::Text(title) => title,
                SidebarPreview::Attachments(count) => labels.attachments.get(count - 1)?,
            };
            Some((created, id, project, title))
        })
        .collect::<Vec<_>>();
    if drafts.is_empty() {
        return None;
    }
    drafts.sort_unstable_by_key(|(created, _, _, _)| Reverse(*created));
    let warning = rune::oklch(0.769, 0.188, 70.08);
    let pen = if dark {
        rune::oklch(0.828, 0.189, 84.429)
    } else {
        rune::oklch(0.555, 0.163, 48.998)
    };
    let mut block = col().w_full().gap(1.);
    for (_, id, project, title) in drafts {
        let id = id.to_owned();
        let active = s.new_threads.active.as_ref() == Some(&id);
        let mut heading = row()
            .w_full()
            .h(20.)
            .gap(6.)
            .center_y()
            .child(icon(&NEW_THREAD_ICON, 12.).color(pen))
            .children(project.badge(ws.feed, dark))
            .child(
                label(&project.title, 12., 500., theme.text_secondary)
                    .min_w(0.)
                    .grow(1.)
                    .truncate(),
            );
        if let Some(undo) = &labels.undo {
            let draft = id.clone();
            heading = heading.child(
                el().key(format!("discard-{id}"))
                    .size(20., 20.)
                    .role("button")
                    .label(&undo.discard)
                    .help(&undo.discard)
                    .no_window_drag()
                    .focusable(true)
                    .disabled(s.pending || !s.new_threads.can_discard(&id))
                    .center()
                    .group_opacity(0., 1.)
                    .child(icon(&rune_kit::glyphs::CLOSE, 12.).color(theme.text_secondary))
                    .on_press_tx(move |s: &mut Desktop, tx| s.discard_sidebar_draft(&draft, tx)),
            );
        }
        let mut card = col()
            .key(format!("draft-{id}"))
            .w_full()
            .h(78.)
            .hover_group()
            .role("button")
            .label(format!("{title}, {}, {}", labels.unsent, project.title))
            .px(10.)
            .py(8.)
            .gap(2.)
            .radius(6.)
            .child(heading)
            .child(label(title, 14., 500., theme.text.alpha(0.9)).truncate());
        card = if active {
            if dark {
                card.fill(theme.text.alpha(0.11))
            } else {
                card.fill(rune::Color::WHITE)
            }
        } else {
            card.fill(warning.alpha(0.04)).hover(warning.alpha(0.08))
        };
        if let Some(undo) = &labels.undo {
            let draft = id.clone();
            card = card.on_secondary_press(move |s: &mut Desktop, point, _| {
                if !s.pending && s.new_threads.can_discard(&draft) {
                    s.workspace.draft_menu = Some((draft.clone(), (point.x, point.y)));
                }
            });
            if let Some((_, point)) = ws.draft_menu.as_ref().filter(|(draft, _)| draft == &id) {
                let draft = id.clone();
                rune_kit::Menu::new("sidebar-draft-actions")
                    .open(true)
                    .at(point.0, point.1)
                    .on_close(|s: &mut Desktop| s.workspace.draft_menu = None)
                    .item(
                        rune_kit::MenuItem::new(&undo.discard)
                            .danger(true)
                            .disabled(s.pending)
                            .on_select_tx(move |s: &mut Desktop, tx| {
                                s.discard_sidebar_draft(&draft, tx)
                            }),
                    )
                    .build(&s.contrast.kit(dark), overlays);
            }
        }
        card = card
            .focusable(true)
            .disabled(s.pending)
            .on_press_tx(move |s: &mut Desktop, tx| {
                s.open_sidebar_draft(&id);
                tx.focus("new-thread-prompt", true);
            });
        block = block.child(col().w_full().py(2.).child(card));
    }
    Some(
        block.child(
            col()
                .w_full()
                .px(10.)
                .py(6.)
                .child(el().w_full().h(1.).fill(sidebar_border(s, dark).alpha(0.6))),
        ),
    )
}
