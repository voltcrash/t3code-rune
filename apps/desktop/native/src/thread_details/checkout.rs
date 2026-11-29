use super::super::WORKTREE_ICON;
use super::label;
use crate::{Desktop, permissions};
use rune::{Color, El, KeyEvent, Shadow, Tx, col, icon, row, tok};
use rune_kit::{Kit, Placement, glyphs, popover};

const TRIGGER: &str = "draft-workspace";
const CURRENT: &str = "draft-workspace-current";
const WORKTREE: &str = "draft-workspace-worktree";

impl Desktop {
    pub(super) fn can_pick_workspace_mode(&self) -> bool {
        self.can_operate
            && !self.pending
            && !self.settings_open
            && self.palette.is_none()
            && self.details_checkout().1
    }

    fn toggle_workspace_mode_picker(&mut self, tx: &mut Tx) {
        if !self.can_pick_workspace_mode() {
            return;
        }
        self.new_threads.checkout_open = !self.new_threads.checkout_open;
        if self.new_threads.checkout_open {
            tx.focus_when_shown(
                if self.details_checkout().0 {
                    WORKTREE
                } else {
                    CURRENT
                },
                tx.by_keys(),
            );
        }
    }

    pub(crate) fn workspace_mode_shortcut(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if !event.is_command('x')
            || !event.mods.shift
            || event.mods.alt
            || tx.focused() == Some("thread-terminal-grid")
            || !self.can_pick_workspace_mode()
        {
            return false;
        }
        if !tx.key_repeat() {
            self.toggle_workspace_mode_picker(tx);
        }
        true
    }
}

pub(crate) fn control(
    s: &Desktop,
    compact: bool,
    narrow: bool,
    theme: &tok::Theme,
    kit: &Kit,
    overlays: &mut Vec<El>,
) -> El {
    let worktree = s.details_checkout().0;
    let locked = !s.can_pick_workspace_mode();
    let labels = s
        .workspace
        .details
        .settings
        .as_ref()
        .map(|settings| &settings.labels);
    let workspace = labels
        .and_then(|l| l.workspace.as_deref())
        .unwrap_or("Workspace");
    let current = labels.map_or("Current checkout", |l| &l.checkout);
    let new = labels.map_or("New worktree", |l| &l.worktree);
    let caption = if worktree { new } else { current };
    let glyph = if worktree {
        &WORKTREE_ICON
    } else {
        &glyphs::FOLDER
    };
    let open = s.new_threads.checkout_open && !locked;
    if open {
        let mut list = col()
            .key("draft-workspace-options")
            .min_w(155.)
            .padding(4.)
            .role("listbox")
            .label(workspace)
            .focus_group()
            .focus_return(TRIGGER)
            .modal(true, |s: &mut Desktop| s.new_threads.checkout_open = false)
            .child(row().h(28.).px(8.).center_y().child(label(
                workspace,
                12.,
                500.,
                theme.text_secondary,
            )));
        for (value, key, title, glyph) in [
            (false, CURRENT, current, &glyphs::FOLDER),
            (true, WORKTREE, new, &WORKTREE_ICON),
        ] {
            let draft = s.new_threads.active.clone();
            list = list.child(
                row()
                    .key(key)
                    .role("option")
                    .label(title)
                    .focus_selected(value == worktree)
                    .focusable(true)
                    .h(if narrow { 32. } else { 29. })
                    .px(8.)
                    .center_y()
                    .gap(6.)
                    .radius(4.)
                    .fill(if value == worktree {
                        theme.text.alpha(0.08)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(theme.hover)
                    .focus_highlight(theme.hover)
                    .child(icon(glyph, 12.).color(theme.text_secondary))
                    .child(label(
                        title,
                        if narrow { 16. } else { 14. },
                        400.,
                        theme.text,
                    ))
                    .on_press_tx(move |s: &mut Desktop, tx| {
                        s.new_threads.checkout_open = false;
                        if s.new_threads.active == draft && s.can_pick_workspace_mode() {
                            s.set_details_checkout(value);
                            tx.focus_when_shown("new-thread-prompt", false);
                        }
                    }),
            );
        }
        overlays.push(popover::anchored(
            kit,
            list.radius(8.)
                .border(1., theme.text.alpha(0.10))
                .border_layout()
                .backdrop_blur(if kit.dark { 16. } else { 12. })
                .fill(kit.c.surface_raised.alpha(0.836))
                .box_shadow(Shadow {
                    y: if kit.dark { 18. } else { 16. },
                    blur: if kit.dark { 44. } else { 40. },
                    spread: -18.,
                    color: Color::BLACK.alpha(if kit.dark { 0.80 } else { 0.55 }),
                    ..Default::default()
                }),
            TRIGGER,
            Placement::BottomStart,
            5.,
        ));
    }
    let shortcut = if cfg!(target_os = "macos") {
        "⇧⌘X"
    } else {
        "Ctrl+Shift+X"
    };
    permissions::context_button(
        caption,
        glyph,
        theme,
        (!compact).then_some(if narrow { 14. } else { 12. }),
    )
    .h(if narrow { 28. } else { 24. })
    .px(8.)
    .gap(6.)
    .key(TRIGGER)
    .role("combobox")
    .label(workspace)
    .a11y_value(caption)
    .help(format!("{caption} · {shortcut}"))
    .expanded(open)
    .fill(if open {
        theme.text.alpha(0.06)
    } else {
        Color::TRANSPARENT
    })
    .disabled(locked)
    .focusable(!locked)
    .on_press_tx(Desktop::toggle_workspace_mode_picker)
}
