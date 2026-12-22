//! The HUD Preview on a weapon's page: what its Edit mode and Details card
//! write, the HUD tag they hold open for the page, and what becomes of it.

use super::*;
use crate::app::loose_fixture::LooseKit;
use crate::app::model_preview::state::{ModelTagPanelTab, SetupTab};
use blam_tags::{TagFieldData, TagReferenceData, TagStructMut};

/// A weapon whose HUD holds one bitmap widget, in one game.
struct Case {
    game: &'static str,
    hud: &'static str,
    /// The widget the preview names, to pick.
    widget: &'static str,
    /// Where its offset is in the HUD tag.
    offset: &'static str,
}

const REACH: Case = Case {
    game: "haloreach_mcc",
    hud: "ui\\smoke.chud_definition",
    widget: "",
    offset: "widget collections[0]/bitmap widgets[0]/base/placement data/placement data[0]/origin offset",
};
const HALO_2: Case = Case {
    game: "halo2_mcc",
    hud: "ui\\smoke.new_hud_definition",
    widget: "",
    offset: "bitmap widgets[0]/fullscreen offset",
};
const HALO_CE: Case = Case {
    game: "haloce_mcc",
    hud: "ui\\smoke.weapon_hud_interface",
    widget: "static 0",
    offset: "static elements[0]/anchor offset",
};

const WEAPON: &str = "objects\\smoke.weapon";

fn reference(group: [u8; 4], path: &str) -> TagFieldData {
    TagFieldData::TagReference(TagReferenceData { group_tag_and_name: Some((u32::from_be_bytes(group), path.to_owned())) })
}

fn set(mut root: TagStructMut<'_>, path: &str, value: TagFieldData) {
    root.field_path_mut(path).unwrap_or_else(|| panic!("no {path}")).set(value).unwrap_or_else(|error| panic!("set {path}: {error:?}"));
}

fn add(mut root: TagStructMut<'_>, block: &str) {
    root.field_path_mut(block).and_then(|mut field| field.as_block_mut().map(|mut block| block.add_element())).unwrap_or_else(|| panic!("no {block}"));
}

impl Case {
    fn group(&self) -> &'static str {
        self.hud.rsplit_once('.').unwrap().1
    }

    fn write(&self, kit: &LooseKit) {
        let (hud, group) = self.hud.rsplit_once('.').unwrap();
        match self.game {
            "haloreach_mcc" => {
                kit.write_mcc(hud, group, |tag| {
                    add(tag.root_mut(), "widget collections");
                    add(tag.root_mut(), "widget collections[0]/bitmap widgets");
                    add(tag.root_mut(), "widget collections[0]/bitmap widgets[0]/base/placement data/placement data");
                });
                kit.write_mcc("objects\\smoke", "weapon", |tag| {
                    set(tag.root_mut(), "player interface/chud interface", reference(*b"chdt", hud));
                });
            }
            "halo2_mcc" => {
                kit.write_mcc(hud, group, |tag| add(tag.root_mut(), "bitmap widgets"));
                kit.write_mcc("objects\\smoke", "weapon", |tag| {
                    set(tag.root_mut(), "player interface/new hud interface", reference(*b"nhdt", hud));
                });
            }
            _ => {
                let mut tag = classic_ce_tag(group);
                add(tag.root_mut(), "static elements");
                set(tag.root_mut(), "static elements[0]/interface bitmap", reference(*b"bitm", "ui\\plate"));
                // With no colour at all, it would draw nothing.
                set(tag.root_mut(), "static elements[0]/default color", TagFieldData::ArgbColor(blam_tags::math::ArgbColor(u32::MAX)));
                kit.write_tag(self.hud, &tag);
                let mut weapon = classic_ce_tag("weapon");
                set(weapon.root_mut(), "hud interface", reference(*b"wphi", hud));
                kit.write_tag(WEAPON, &weapon);
            }
        }
    }
}

/// A weapon's page on its HUD Preview tab, its HUD read and its widget
/// picked.
struct Page {
    h: Harness,
    kit: LooseKit,
    id: KitId,
    weapon: String,
    hud: String,
}

impl Page {
    fn open(case: &Case) -> Self {
        let mut h = Harness::new();
        let kit = LooseKit::new(&format!("hud_preview_{}", case.game), case.game);
        case.write(&kit);
        kit.install(&mut h.app);
        let weapon = kit.open(&mut h.app, WEAPON);
        let id = h.app.model.kits[h.app.model.active].id;
        h.app.views[id].caches.model_previews.entry(weapon.clone()).or_default().active_tab = ModelTagPanelTab::HudPreview;
        let hud = kit.key(case.hud);
        let mut page = Self { h, kit, id, weapon, hud };
        page.settle();
        page
    }

    fn preview(&mut self) -> &mut crate::app::model_preview::hud::HudPreviewState {
        &mut self.h.app.views[self.id].caches.model_previews.get_mut(&self.weapon).unwrap().hud
    }

    /// Frames until the HUD is read, with no newer reading under way.
    fn settle(&mut self) {
        let (id, weapon) = (self.id, self.weapon.clone());
        self.h.idle(2);
        frames_until(&mut self.h, "the HUD read", move |h| {
            h.app.views[id].caches.model_previews.get(&weapon).is_some_and(|preview| preview.hud.is_read_for_shot())
        });
    }

    /// Picks the widget, and waits for the HUD tag its Details card opens.
    fn pick(&mut self, case: &Case) {
        self.preview().select_for_shot(case.widget);
        assert!(self.preview().details_target().is_some(), "{}: the widget is picked", case.game);
        let hud = self.hud.clone();
        frames_until(&mut self.h, "the held HUD tag", move |h| h.app.model.kits[0].parsed_tags.contains_key(&hud));
        self.h.idle(4);
    }

    fn dirty(&self) -> bool {
        self.h.app.model.kits[0].parsed_tags.get(&self.hud).is_some_and(|document| document.dirty.is_set())
    }

    fn stored(&self, case: &Case) -> [f32; 2] {
        let tag = self.h.app.model.kits[0].parsed_tags[&self.hud].tag();
        match tag.root().field_path(case.offset).and_then(|field| field.value()) {
            Some(TagFieldData::RealPoint2d(point)) => [point.x, point.y],
            Some(TagFieldData::RealVector2d(vector)) => [vector.i, vector.j],
            Some(TagFieldData::Point2d(point)) => [f32::from(point.x), f32::from(point.y)],
            other => panic!("{}: {} is {other:?}", case.game, case.offset),
        }
    }

    /// Whether the app stops asking for a frame after every frame. Timers
    /// that run out on their own (the status line's, the window layout's
    /// save) don't count, however near they are.
    fn goes_idle(&mut self) -> bool {
        self.h.idle(60);
        (0..5).any(|_| {
            self.h.idle(1);
            !self.h.repaint_delay.is_zero()
        })
    }
}

/// A widget moved in Edit mode is written into the HUD tag the weapon
/// names, held for the page with no tab; the preview draws the unsaved
/// move rather than the file, and one Undo takes it back.
#[test]
fn a_moved_widget_is_written_into_its_hud_and_drawn_unsaved() {
    for case in [REACH, HALO_2, HALO_CE] {
        let game = case.game;
        let mut page = Page::open(&case);
        page.pick(&case);
        let kit = &page.h.app.model.kits[0];
        assert!(kit.held_documents[&page.hud].contains(&page.weapon), "{game}: held for the page");
        assert!(!kit.open_tabs.contains(&page.hud), "{game}: no tab of its own");
        assert!(!page.dirty());
        let before = page.preview().picked_offset_for_test().unwrap();

        page.preview().nudge_for_test([3.0, 5.0]);
        page.h.idle(4);
        assert!(page.dirty(), "{game}: written into the HUD tag");
        assert_eq!(page.stored(&case), [3.0, 5.0], "{game}");
        page.settle();
        let drawn = page.preview().picked_offset_for_test().unwrap();
        assert_eq!(drawn, [before[0] + 3.0, before[1] + 5.0], "{game}: read again, the preview keeps the move");
        assert!(!page.h.app.model.kits[0].parsed_tags[&page.weapon].dirty.is_set(), "{game}: the weapon is untouched");

        // The move is the card's, so Undo steps the HUD tag.
        page.h.app.undo_current_tag();
        page.settle();
        assert!(!page.dirty(), "{game}: one step back");
        assert_eq!(page.preview().picked_offset_for_test(), Some(before), "{game}: drawn back too");
    }
}

/// An edit to the held HUD tag's fields, as the Details card makes one,
/// draws in the preview.
#[test]
fn a_held_huds_field_edit_is_drawn() {
    for case in [REACH, HALO_2, HALO_CE] {
        let mut page = Page::open(&case);
        page.pick(&case);
        let hud = page.hud.clone();
        edit_field(&mut page.h.app, &hud, case.offset, "7, 9");
        page.settle();
        assert_eq!(page.preview().picked_offset_for_test(), Some([7.0, 9.0]), "{}", case.game);
    }
}

/// Nothing picked, the page lets go of a HUD tag left as it was, and keeps
/// one with unsaved edits, which closing the page asks about.
#[test]
fn an_unpicked_hud_is_let_go_unless_it_has_unsaved_edits() {
    let mut page = Page::open(&REACH);
    page.pick(&REACH);
    page.preview().select_for_shot("no such widget");
    page.h.idle(4);
    assert!(!page.h.app.model.kits[0].parsed_tags.contains_key(&page.hud), "clean: let go");
    assert!(page.h.app.model.kits[0].held_documents.is_empty());
    assert!(page.goes_idle(), "holding nothing, nothing is let go of again");

    page.pick(&REACH);
    page.preview().nudge_for_test([1.0, 0.0]);
    page.h.idle(4);
    page.preview().select_for_shot("no such widget");
    page.h.idle(4);
    assert!(page.dirty(), "unsaved edits: kept");
    assert!(page.goes_idle());

    let close = PendingCloseAction::AllTabs { kit: page.id };
    page.h.app.request_close_action(close, &page.h.ctx.clone());
    let prompt = page.h.app.dialogs.get::<SaveChangesPrompt>().expect("closing the page asks");
    assert!(prompt.dirty_tags.iter().any(|entry| entry.tag_id == page.hud), "about the HUD tag");
}

/// Clicking the sidebar's strip shows that tab's cards alone; its top
/// button folds the sidebar away, and clicking a tab while folded opens it.
#[test]
fn clicking_the_sidebars_strip_changes_folds_and_opens_it() {
    let mut page = Page::open(&REACH);
    // A card's title is drawn once its tab shows; the strip's are hovers.
    let shows = |page: &Page, card: &str| page.h.painted.iter().any(|text| text.trim() == card);
    page.h.click_rail("Values");
    assert!(shows(&page, "Values") && !shows(&page, "Game State"), "{:?}", page.h.painted);
    page.h.click_rail("Game State");
    assert!(shows(&page, "Game State") && !shows(&page, "Values"), "{:?}", page.h.painted);
    page.h.click_rail("Hide the sidebar");
    assert!(!shows(&page, "Game State"), "{:?}", page.h.painted);
    page.h.click_rail("Values");
    assert!(shows(&page, "Values"), "{:?}", page.h.painted);
}

/// Game State dragged under Values gets a pane of its own there, so both
/// show at once; Reset layout puts it back with the others.
#[test]
fn a_hud_tab_stacks_under_another_and_resets() {
    let mut page = Page::open(&REACH);
    let shows = |page: &Page, card: &str| page.h.painted.iter().any(|text| text.trim() == card);
    page.h.click_rail("Values");
    let rail = |page: &Page, tip: &str| {
        let id = crate::app::ui_kit::dock::rail_button_id(tip);
        page.h.ctx.data(|data| data.get_temp::<egui::Rect>(id)).unwrap_or_else(|| panic!("no {tip:?}")).center()
    };
    let from = rail(&page, "Game State");
    // Near the bottom of the right side's pane.
    let to = egui::pos2(from.x + 120.0, page.h.screen.y - 90.0);
    page.h.drag(from, to - from);
    assert!(shows(&page, "Values") && shows(&page, "Game State"), "both show: {:?}", page.h.painted);
    let at = rail(&page, "Game State");
    page.h.frame(vec![pointer_at(at)]);
    for pressed in [true, false] {
        page.h.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE }]);
    }
    page.h.idle(4);
    page.h.click("Reset layout", 0);
    page.h.idle(4);
    assert!(!(shows(&page, "Values") && shows(&page, "Game State")), "one pane again: {:?}", page.h.painted);
}

/// A layout saved from the Layout menu is kept in the preferences, comes
/// back when picked after Standard, and, set as the default, is the one a
/// new page opens on.
#[test]
fn a_saved_layout_switches_back_and_opens_new_pages() {
    use crate::app::ui_kit::pane_layouts::LayoutKind;
    let mut page = Page::open(&REACH);
    let shows = |page: &Page, card: &str| page.h.painted.iter().any(|text| text.trim() == card);
    let both = |page: &Page| shows(page, "Values") && shows(page, "Game State");
    assert!(shows(&page, "Standard") && !shows(&page, "Standard \u{2022}"), "opens unchanged: {:?}", page.h.painted);
    page.h.click_rail("Values");
    let rail = |page: &Page, tip: &str| {
        let id = crate::app::ui_kit::dock::rail_button_id(tip);
        page.h.ctx.data(|data| data.get_temp::<egui::Rect>(id)).unwrap_or_else(|| panic!("no {tip:?}")).center()
    };
    let from = rail(&page, "Game State");
    page.h.drag(from, egui::pos2(from.x + 120.0, page.h.screen.y - 90.0) - from);
    assert!(both(&page));
    assert!(shows(&page, "Standard \u{2022}"), "changed from Standard: {:?}", page.h.painted);

    page.h.click("Standard \u{2022}", 0);
    page.h.click("Save as New Layout\u{2026}", 0);
    page.h.frame(vec![egui::Event::Text("Tuning".to_owned())]);
    page.h.click("Save", 0);
    page.h.idle(4);
    let kept = &page.h.app.model.prefs.preview_layouts;
    assert_eq!(kept.of(LayoutKind::Hud).layouts.iter().map(|layout| layout.name.as_str()).collect::<Vec<_>>(), ["Tuning"]);
    assert!(shows(&page, "Tuning"), "the menu names it: {:?}", page.h.painted);

    page.h.click("Tuning", 0);
    assert!(shows(&page, "default"), "Standard marked the default at its right: {:?}", page.h.painted);
    page.h.click("Standard", 0);
    page.h.idle(4);
    assert!(!both(&page), "Standard: one pane");
    page.h.click("Standard", 0);
    page.h.click("Tuning", 0);
    page.h.idle(4);
    assert!(both(&page), "Tuning again: {:?}", page.h.painted);
    assert!(!shows(&page, "Tuning \u{2022}"), "as saved");

    // Set as Default is in the layout's own "…" menu, shown while its row
    // is hovered.
    page.h.click("Tuning", 0);
    let row = page.h.painted_rects.iter().filter(|(text, _)| text == "Tuning").nth(1).map(|(_, rect)| *rect).expect("Tuning's row");
    page.h.frame(vec![egui::Event::PointerMoved(row.center())]);
    page.h.frame(Vec::new());
    let more = page.h.ctx.data(|data| data.get_temp::<egui::Rect>(crate::app::ui_kit::pane_layouts::more_button_id("Tuning"))).expect("its \u{2026} button");
    page.h.click_at(more.center());
    page.h.idle(2);
    page.h.click("Set as Default", 0);
    page.h.idle(4);
    assert_eq!(page.h.app.model.prefs.preview_layouts.of(LayoutKind::Hud).default.as_deref(), Some("Tuning"));
    // A page opened afresh starts on it.
    page.h.app.views[page.id].caches.model_previews.get_mut(&page.weapon).unwrap().hud = Default::default();
    page.settle();
    page.h.idle(4);
    assert!(both(&page), "the default: {:?}", page.h.painted);

    // A row's "…" menu, opened from the menu of the page on `shown`.
    let more = |page: &mut Page, shown: &str, name: &str| {
        page.h.click(shown, 0);
        let row = page.h.painted_rects.iter().filter(|(text, _)| text == name).nth(usize::from(shown == name)).map(|(_, rect)| *rect).expect("the row");
        page.h.frame(vec![egui::Event::PointerMoved(row.center())]);
        page.h.frame(Vec::new());
        let at = page.h.ctx.data(|data| data.get_temp::<egui::Rect>(crate::app::ui_kit::pane_layouts::more_button_id(name))).expect("its \u{2026} button");
        page.h.click_at(at.center());
        page.h.idle(2);
    };

    // Renaming a layout the page doesn't show leaves the page on its own.
    page.h.click("Tuning", 0);
    page.h.click("Save as New Layout\u{2026}", 0);
    page.h.frame(vec![egui::Event::Text("Other".to_owned())]);
    page.h.click("Save", 0);
    page.h.idle(4);
    page.h.click("Other", 0);
    page.h.click("Tuning", 0);
    page.h.idle(4);
    more(&mut page, "Tuning", "Other");
    page.h.click("Rename\u{2026}", 0);
    page.h.idle(2);
    page.h.frame(vec![egui::Event::Text(" 2".to_owned())]);
    page.h.click("Rename", 0);
    page.h.idle(4);
    let names = |page: &Page| page.h.app.model.prefs.preview_layouts.of(LayoutKind::Hud).layouts.iter().map(|layout| layout.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&page), ["Tuning", "Other 2"]);
    assert!(shows(&page, "Tuning") && !shows(&page, "Other 2"), "still on Tuning: {:?}", page.h.painted);
    more(&mut page, "Tuning", "Other 2");
    page.h.click("Delete", 0);
    page.h.idle(4);
    assert_eq!(names(&page), ["Tuning"]);

    // Its "…" menu renames it, the name field opening under the list,
    // and deletes it.
    more(&mut page, "Tuning", "Tuning");
    page.h.click("Rename\u{2026}", 0);
    page.h.idle(2);
    assert!(shows(&page, "New name"), "renaming: {:?}", page.h.painted);
    page.h.frame(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    page.h.idle(2);
    more(&mut page, "Tuning", "Tuning");
    page.h.click("Delete", 0);
    page.h.idle(4);
    let kept = page.h.app.model.prefs.preview_layouts.of(LayoutKind::Hud);
    assert!(kept.layouts.is_empty() && kept.default.is_none(), "deleted, and no longer the default");
}

/// The Materials card on "None" counts only its own documents: a HUD tag
/// the Details card holds for the same page is neither let go of nor asked
/// to be, every frame.
#[test]
fn the_materials_card_leaves_a_held_hud_alone() {
    let mut page = Page::open(&REACH);
    page.pick(&REACH);
    let mut loaded = crate::app::model_preview::state::ModelPreviewState::loaded_with_shaders_for_test(
        &page.weapon,
        &[(b"rmsh", "shaders\\smoke")],
    );
    let previews = &mut page.h.app.views[page.id].caches.model_previews;
    loaded.hud = previews.remove(&page.weapon).unwrap().hud;
    loaded.active_tab = ModelTagPanelTab::ModelPreview;
    previews.insert(page.weapon.clone(), loaded);
    page.h.pick_setup_tab(SetupTab::Materials);
    assert!(page.h.painted.iter().any(|text| text.trim() == "None"), "on None: {:?}", page.h.painted);
    assert!(page.h.app.model.kits[0].held_documents.contains_key(&page.hud), "still held");
    assert!(page.goes_idle(), "nothing asked for every frame");
}

/// A HUD whose tag won't open is asked for once, not every frame.
#[test]
fn a_hud_that_wont_open_is_not_asked_for_every_frame() {
    let mut page = Page::open(&REACH);
    let path = page.kit.path(REACH.hud);
    std::fs::write(&path, b"not a tag").unwrap();
    page.preview().select_for_shot(REACH.widget);
    page.h.idle(10);
    let hud = page.hud.clone();
    frames_until(&mut page.h, "the failed load", move |h| !h.app.model.kits[0].loading_tags.contains(&hud));
    assert!(page.goes_idle(), "{}: {:?}", REACH.group(), page.h.painted);
    assert!(!page.h.app.model.kits[0].loading_tags.contains(&page.hud));
}

/// At rest the preview keeps the scene it drew, and builds another once
/// something it shows changes: the screen mode, a game state, a move.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_hud_at_rest_keeps_its_scene_until_something_changes() {
    let mut page = Page::open(&REACH);
    page.pick(&REACH);
    page.h.idle(10);
    let scene = |page: &mut Page| page.preview().scene_for_test().expect("a scene");
    let rest = scene(&mut page);
    page.h.idle(3);
    assert!(std::sync::Arc::ptr_eq(&rest, &scene(&mut page)), "nothing changed");
    page.preview().mode_for_shot(2);
    page.h.idle(3);
    let half = scene(&mut page);
    assert!(!std::sync::Arc::ptr_eq(&rest, &half), "another screen mode");
    page.preview().turn_on_for_shot(["zoom lvl 1"]);
    page.h.idle(3);
    let zoomed = scene(&mut page);
    assert!(!std::sync::Arc::ptr_eq(&half, &zoomed), "a game state");
    page.preview().nudge_for_test([4.0, 0.0]);
    page.h.idle(1);
    assert!(!std::sync::Arc::ptr_eq(&zoomed, &scene(&mut page)), "a move");
}

/// A HUD read again without the widget picked lets it go. Another screen
/// mode reads Halo 2's again, here from a file that has lost its widgets.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_picked_widget_gone_from_its_hud_is_let_go() {
    let mut page = Page::open(&HALO_2);
    page.pick(&HALO_2);
    let (hud, group) = HALO_2.hud.rsplit_once('.').unwrap();
    page.kit.write_mcc(hud, group, |_| {});
    page.preview().mode_for_shot(2);
    page.settle();
    page.h.idle(3);
    assert!(page.preview().details_target().is_none(), "nothing picked");
}
