//! Touch controls for voxel selections. Object membership uses Scene > Objects.
use super::*;
use crate::state::SelectionMode;

pub(super) fn button(ui: &mut Ui, session: &mut Session, mobile: &mut MobileUi, width: f32) {
    let mark = match session.selection_mode {
        SelectionMode::Replace => "",
        SelectionMode::Add => "+ ",
        SelectionMode::Subtract => "− ",
    };
    let label = format!("{mark}{} · {}", tr!("Selection"), session.picked.len());
    let response = ui.add_sized(
        [width, TOUCH],
        touch(&label, mobile.sheet == Sheet::Selection),
    );
    session.note_ui(
        "mobile.selection",
        tr_mark!("Selection"),
        response.rect,
        UiAction::None,
    );
    if response.clicked() {
        mobile.activate("mobile.selection", session);
    }
}

pub(super) fn sheet(ui: &mut Ui, session: &mut Session, mobile: &mut MobileUi) {
    egui::ScrollArea::vertical()
        .id_salt("selection-actions")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            ui.spacing_mut().interact_size.y = TOUCH;
            if session.can_select() {
                caption(ui, tr!("Selection"));
                ui.horizontal_wrapped(|ui| {
                    for (mode, text) in [
                        (SelectionMode::Replace, tr!("Replace")),
                        (SelectionMode::Add, tr!("Add")),
                        (SelectionMode::Subtract, tr!("Exclude")),
                    ] {
                        if ui
                            .add(touch(text, session.selection_mode == mode))
                            .clicked()
                        {
                            session.selection_mode = mode;
                            mobile.sheet = Sheet::None;
                        }
                    }
                });
                ui.separator();
            }
            let picked = !session.picked.is_empty();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        picked && session.active_slot != 0,
                        touch(tr!("Paint"), false),
                    )
                    .clicked()
                {
                    session.paint_selection();
                }
                if ui.add_enabled(picked, touch(tr!("Copy"), false)).clicked() {
                    session.copy_picked();
                }
                if ui.add_enabled(picked, touch(tr!("Cut"), false)).clicked() {
                    session.cut_picked();
                }
                if ui
                    .add_enabled(picked, touch(tr!("Delete"), false))
                    .clicked()
                {
                    session.delete_picked();
                }
                if ui
                    .add_enabled(picked, touch(tr!("Deselect"), false))
                    .clicked()
                {
                    session.deselect();
                    session.selection_mode = SelectionMode::Replace;
                    mobile.sheet = Sheet::None;
                }
            });
            ui.separator();
            caption(ui, tr!("Offset"));
            ui.horizontal_wrapped(|ui| {
                let width = ((ui.available_width() - 2.0 * GAP) / 3.0).min(120.);
                for (axis, value) in ["X", "Y", "Z"]
                    .into_iter()
                    .zip(&mut mobile.selection_offset)
                {
                    ui.add_sized(
                        [width, TOUCH],
                        egui::DragValue::new(value)
                            .prefix(format!("{axis} "))
                            .range(-4096..=4096)
                            .speed(0.2),
                    );
                }
            });
            ui.horizontal_wrapped(|ui| {
                let offset = mobile.selection_offset;
                if ui
                    .add_enabled(picked && offset != [0; 3], touch(tr!("Move"), false))
                    .clicked()
                {
                    session.move_picked_by(offset);
                    mobile.selection_offset = [0; 3];
                }
                if ui
                    .add_enabled(session.has_voxel_clipboard(), touch(tr!("Paste"), false))
                    .clicked()
                {
                    session.paste_by(offset);
                    mobile.selection_offset = [0; 3];
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_selection_sheet_edits_only_selected_voxels() {
        let ctx = egui::Context::default();
        crate::apply_theme(&ctx);
        let mut session = Session::new();
        session.tool = Tool::Marquee;
        session.objects[0].cells = [((0, 0, 0), 4), ((1, 0, 0), 7)].into_iter().collect();
        session.picked.insert((0, 0, 0));
        session.select_palette_slot(8, false);
        let mut mobile = MobileUi::default();
        let mut cache = ViewCache::new();
        let mut frame = |s: &mut Session, m: &mut MobileUi, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(390., 844.),
                )),
                events,
                ..Default::default()
            };
            s.ui_regions.clear();
            let mut out = ctx.run_ui(input, |ui| {
                show(ui, None, s, &mut cache, m);
            });
            out.textures_delta.clear();
            out
        };
        let mut tap = |s: &mut Session, m: &mut MobileUi, label: &str| {
            frame(s, m, vec![]);
            let out = frame(s, m, vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(t)
                        if t.galley.text().starts_with(label)
                            && shape.clip_rect.contains(t.visual_bounding_rect().center()) =>
                    {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label}"));
            for pressed in [true, false] {
                let mut events = vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }];
                if !pressed {
                    events.push(egui::Event::PointerGone);
                }
                frame(s, m, events);
            }
        };
        tap(&mut session, &mut mobile, tr!("Selection"));
        assert_eq!(mobile.sheet, Sheet::Selection);
        tap(&mut session, &mut mobile, tr!("Paint"));
        assert_eq!(session.active().cells[&(0, 0, 0)], 8);
        tap(&mut session, &mut mobile, tr!("Copy"));
        mobile.selection_offset = [0, 2, 0];
        tap(&mut session, &mut mobile, tr!("Paste"));
        assert_eq!(session.active().cells[&(0, 2, 0)], 8);
        mobile.selection_offset = [0, 0, -1];
        tap(&mut session, &mut mobile, tr!("Move"));
        assert_eq!(session.active().cells[&(0, 2, -1)], 8);
        tap(&mut session, &mut mobile, tr!("Cut"));
        assert!(!session.active().cells.contains_key(&(0, 2, -1)));
        tap(&mut session, &mut mobile, tr!("Paste"));
        tap(&mut session, &mut mobile, tr!("Delete"));
        assert_eq!(session.active().cells.len(), 2);
        assert_eq!(session.active().cells[&(1, 0, 0)], 7);
        tap(&mut session, &mut mobile, tr!("Add"));
        assert!(session.selection_mode == SelectionMode::Add);
        assert_eq!(mobile.sheet, Sheet::None);
    }
}
