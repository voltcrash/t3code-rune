use super::{Desktop, NEW_THREAD_ICON, label, sidebar_border};
use crate::new_thread::SidebarPreview;
use rune::{El, col, el, icon, row, tok};
use serde::Deserialize;
use std::cmp::Reverse;

#[derive(Deserialize)]
pub(crate) struct Labels {
    unsent: String,
    attachments: Vec<String>,
}

pub(super) fn has_content(s: &Desktop) -> bool {
    s.workspace.sidebar_draft_labels.is_some()
        && s.new_threads
            .projects_with_draft_content()
            .any(|id| s.workspace.project_scope.includes(id))
}

pub(super) fn rows(s: &Desktop, theme: &tok::Theme, dark: bool) -> Option<El> {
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
        let heading = row()
            .w_full()
            .h(20.)
            .gap(6.)
            .center_y()
            .child(icon(&NEW_THREAD_ICON, 12.).color(pen))
            .children(project.badge(ws.feed, dark))
            .child(
                label(&project.title, 12., 500., theme.text_secondary)
                    .min_w(0.)
                    .truncate(),
            );
        let mut card = col()
            .key(format!("draft-{id}"))
            .w_full()
            .h(78.)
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
