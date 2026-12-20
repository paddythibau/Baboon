//! What is in the Model Setup tabs: a card per part of the object's setup,
//! each with a Reset in its header, and a tab for each part the object has
//! something for.

use crate::app::editor::fields::{BoxPart, draw_resettable_card};
use blam_sim::models::render_model_markers::ModelRegionSelection;
use crate::app::model_preview::{
    data::ModelPreviewData, state::{ModelPreviewState, SetupTab},
    selection::{compute_variant_selection, default_permutation, is_model_physics_overlay_region, reset_model_preview_selection},
    frame,
};
use super::rows::CardRows;
use super::setup::draw_scenario_setup;
use super::variants::{draw_variant_controls, draw_variant_selector};
use super::weapons::{carry_through_reload, draw_unit_weapon_pickers};
use crate::app::ui_kit::ButtonIcon;
use crate::app::ui_kit::dock::RailIcon;
use crate::app::ui_kit::pane_grid::{GridTab, Side};
use eframe::egui::Ui;

/// Which of the sidebar's sections the object has something for.
#[derive(Clone, Copy, Default)]
struct Sections {
    bsps: bool,
    decorators: bool,
    permutations: bool,
    materials: bool,
    weapons: bool,
    effects: bool,
    functions: bool,
    /// The object owns a scene sound world (its Scene Sound card).
    sound: bool,
}

/// The setup's tabs at home: all in one pane right of the viewport.
/// `title` and whether it is `shown` by tab.
pub(in crate::app::model_preview) fn setup_tabs_by(of: impl Fn(SetupTab) -> (&'static str, bool)) -> [GridTab; 6] {
    SetupTab::ALL.map(|tab| {
        let (title, shown) = of(tab);
        let icon = match tab {
            // Permutations, by the region they are of, in the render model's
            // colour; a scenario's BSPs and a decorator set's cards by the
            // render model's own icon.
            SetupTab::Model if title == PERMUTATIONS => RailIcon::Tinted(ButtonIcon::Region, *b"mode"),
            SetupTab::Model => RailIcon::Tag(*b"mode"),
            SetupTab::Materials => RailIcon::Tag(*b"rmsh"),
            SetupTab::Weapons => RailIcon::Tag(*b"weap"),
            SetupTab::Effects => RailIcon::Tag(*b"effe"),
            SetupTab::Functions => RailIcon::Button(ButtonIcon::Function),
            SetupTab::Sound => RailIcon::Tag(*b"snd!"),
        };
        GridTab { id: tab.id(), title, icon, home: Side::Right, shown, least_width: 0.0 }
    })
}

/// The Model tab's title for an object's permutations.
const PERMUTATIONS: &str = "Permutations";

/// What the tabs of a pass draw from, read once for them all: the sections
/// the object has, and its effects' and functions' names.
pub(in crate::app::model_preview) struct SetupContents<'a> {
    has: Sections,
    events: Vec<&'a str>,
    sliders: Vec<&'a str>,
    shader_inputs: &'a [String],
}

impl<'a> SetupContents<'a> {
    /// Reads `data`'s, settling the effects' events, whichever tabs show.
    pub(in crate::app::model_preview) fn read(
        data: &'a ModelPreviewData,
        state: &mut ModelPreviewState,
        shader_inputs: &'a [String],
        // The game's materials are drawn: there is a Materials tab.
        materials: bool,
        // The object owns a scene sound world: there is a Scene Sound tab.
        sound: bool,
    ) -> Self {
        let (events, sliders) = match data.object_functions.as_ref().filter(|_| state.game_shaders) {
            Some(functions) => crate::app::model_preview::functions::function_names(functions, shader_inputs),
            None => Default::default(),
        };
        if state.game_shaders {
            crate::app::model_preview::functions::settle_event_effects(&events, data.geometry_id, &mut state.function_inputs);
        }
        let has = sections(data, state, materials, sound, !events.is_empty(), !sliders.is_empty());
        Self { has, events, sliders, shader_inputs }
    }

    /// The setup's tabs: those the object has something for shown.
    pub(in crate::app::model_preview) fn tabs(&self) -> [GridTab; 6] {
        let has = self.has;
        setup_tabs_by(|tab| match tab {
            SetupTab::Model => {
                let title = if has.decorators {
                    "Decorators"
                } else if has.bsps && !has.permutations {
                    "Structure BSPs"
                } else {
                    PERMUTATIONS
                };
                (title, has.bsps || has.decorators || has.permutations)
            }
            SetupTab::Materials => ("Materials", has.materials),
            SetupTab::Weapons => ("Weapons", has.weapons),
            SetupTab::Effects => ("Effects", has.effects),
            SetupTab::Functions => ("Object Functions", has.functions),
            SetupTab::Sound => ("Scene Sound", has.sound),
        })
    }
}

/// What the object has for each section, with its effects' and functions'
/// names read: Game Shaders' alone (off, the load reads none).
fn sections(data: &ModelPreviewData, state: &ModelPreviewState, materials: bool, sound: bool, events: bool, sliders: bool) -> Sections {
    let own = crate::app::model_preview::panel::games::game_panel(data.model.game).object_controls;
    let shared_weapons = data.weapons.as_ref().is_some_and(|weapons| weapons.can_hold());
    let shaders = state.game_shaders;
    Sections {
        bsps: !data.scenario_bsps.is_empty(),
        decorators: data.model.decorators.is_some(),
        permutations: data.model.decorators.is_none() && has_permutations(data),
        materials: materials && names_materials(data),
        weapons: shared_weapons || (own.weapons.has)(data),
        effects: shaders && (events || (own.effects.has)(data)),
        functions: shaders && (sliders || (own.functions.has)(data)),
        sound,
    }
}

/// The cards of one `tab`: a scenario's BSPs and the permutations (with the
/// variant picker and `variant_actions` in its header), the materials, the
/// weapons, or, with Game Shaders on, the effects or the object's functions.
/// Scene Sound's card is the caller's.
pub(in crate::app::model_preview) fn draw_setup_tab(
    ui: &mut Ui,
    data: &ModelPreviewData,
    state: &mut ModelPreviewState,
    contents: &SetupContents<'_>,
    tab: SetupTab,
    variant_actions: &mut dyn FnMut(&mut Ui, &mut ModelPreviewState),
) {
    let own = crate::app::model_preview::panel::games::game_panel(data.model.game).object_controls;
    let SetupContents { has, events, sliders, shader_inputs } = contents;
    let key = data.geometry_id;
    if tab == SetupTab::Model {
        if has.bsps {
            let changed = !state.scenario_bsp_selection.is_empty();
            if setup_section(ui, "Structure BSPs", changed, |ui, part| {
                if part == BoxPart::Body {
                    draw_scenario_setup(ui, data, state);
                }
            }) {
                state.scenario_bsp_selection.clear();
            }
        }
        if has.decorators {
            super::decorators::draw_decorator_cards(ui, data, state);
        } else if has.permutations {
            let changed = permutations_changed(data, state);
            if setup_section(ui, "Permutations", changed, |ui, part| {
                if part == BoxPart::Body {
                    let mut rows = CardRows::default();
                    draw_variant_selector(ui, data, state, &mut rows, variant_actions);
                    draw_variant_controls(ui, data, state, &mut rows);
                }
            }) {
                reset_model_preview_selection(state, data, state.selected_variant);
            }
        }
    }
    if has.materials && tab == SetupTab::Materials {
        draw_materials_card(ui, state);
    }
    if has.weapons && tab == SetupTab::Weapons {
        let changed = weapons_changed(state) || (own.weapons.changed)(data, state);
        if setup_section(ui, "Weapons", changed, |ui, part| {
            if part == BoxPart::Body {
                draw_unit_weapon_pickers(ui, data, state);
                if (own.weapons.has)(data) {
                    (own.weapons.draw)(ui, data, state);
                }
            }
        }) {
            reset_weapons(data, state);
            (own.weapons.reset)(data, state);
        }
    }
    if has.effects && tab == SetupTab::Effects {
        let changed = held_inputs(state, key, events)
            || state.shield_plays.contains_key(&key)
            || (own.effects.changed)(data, state);
        let mut pressed = Vec::new();
        if setup_section(ui, "Effects", changed, |ui, part| {
            if part == BoxPart::Body {
                let mut rows = CardRows::default();
                pressed = crate::app::model_preview::functions::draw_event_effects(
                    ui,
                    &mut rows,
                    events,
                    key,
                    &mut state.function_inputs,
                );
                if (own.effects.has)(data) {
                    (own.effects.draw)(ui, data, state);
                }
            }
        }) {
            release_inputs(state, key, events);
            state.shield_plays.remove(&key);
            (own.effects.reset)(data, state);
        }
        // A play of a shield effect runs the shield from now
        // (`functions::shield`).
        if let Some(rules) = data.shield.as_ref() {
            let now = frame::preview_clock(ui);
            for name in pressed {
                if let Some(play) = rules.play_of(name, now) {
                    state.shield_plays.insert(key, play);
                }
            }
        }
        // While the shield runs, the view keeps drawing.
        if let (Some(rules), Some(play)) = (data.shield.as_ref(), state.shield_plays.get(&key))
            && frame::preview_clock(ui) < play.at + rules.settles_after()
        {
            ui.ctx().request_repaint();
        }
    }
    if has.functions && tab == SetupTab::Functions {
        let changed = held_inputs(state, key, sliders) || (own.functions.changed)(data, state);
        if setup_section(ui, "Object Functions", changed, |ui, part| {
            if part != BoxPart::Body {
                return;
            }
            if let Some(functions) = data
                .object_functions
                .as_ref()
                .filter(|_| !sliders.is_empty())
            {
                // The viewport's own clock, so the card shows what the frame
                // draws however long the session has run.
                let time = frame::preview_clock(ui);
                let shielded = frame::shield_inputs(data, state, time);
                let values = frame::object_function_values(data, shielded.as_ref().unwrap_or(&state.function_inputs), time);
                crate::app::model_preview::functions::draw_function_controls(
                    ui,
                    functions,
                    sliders,
                    key,
                    &mut state.function_inputs,
                    &values,
                    shader_inputs,
                );
            }
            if (own.functions.has)(data) {
                (own.functions.draw)(ui, data, state);
            }
        }) {
            release_inputs(state, key, sliders);
            (own.functions.reset)(data, state);
        }
    }
}

/// Whether the model names any shader.
fn names_materials(data: &ModelPreviewData) -> bool {
    data.model.materials.iter().any(|material| !material.shader_path.trim().is_empty())
}

/// The Materials card: room for the Material Editor, which the tag pane
/// draws there once its own drawing is done. Shown, the editor is open; a
/// pass that doesn't draw it puts the editor away ([`hide_materials`]).
fn draw_materials_card(ui: &mut Ui, state: &mut ModelPreviewState) {
    let live = ui.is_enabled();
    let mut slot = None;
    crate::app::editor::fields::draw_foundation_card(ui, "Materials", ("model_setup_section", "Materials"), |ui, part| {
        if part == BoxPart::Body {
            // As tall as the editor drew last pass; its dropdown's height
            // before it has drawn.
            let height = state
                .material_content_height
                .unwrap_or(crate::app::model_preview::material_editor::MATERIAL_SLOT_PICKER_HEIGHT);
            slot = Some(crate::app::editor::CardSlot::reserve(ui, height));
        }
    });
    state.material_slot = slot;
    // Still, while the model loads again: shown as it was, kept as it is.
    if live && state.material_editor.is_none() {
        state.material_editor = Some(state.material_editor_closed.take().unwrap_or_default());
    }
}

/// The Material Editor put away while its card doesn't show (another tab
/// over it, or its side folded): it lets go of the shaders it holds that
/// have no unsaved edits, and is kept as it was, to show again when the
/// card does. An object with no materials (`has` none) keeps nothing. A page
/// that isn't `live`, as the model loads again, keeps it as it is.
pub(in crate::app::model_preview) fn hide_materials(state: &mut ModelPreviewState, contents: &SetupContents<'_>, live: bool) {
    state.material_slot = None;
    if !live {
        return;
    }
    if !contents.has.materials {
        state.material_editor = None;
        return;
    }
    if let Some(mut kept) = state.material_editor.take() {
        kept.hovered = None;
        kept.confirm_reset = None;
        state.material_editor_closed = Some(kept);
    }
}

/// A card titled `title`, boxed like a tag block, with a Reset at the
/// right of its header that is enabled when `changed`;
/// `contents` draws its other header controls and its body. Whether Reset
/// was pressed.
pub(in crate::app::model_preview) fn setup_section(
    ui: &mut Ui,
    title: &str,
    changed: bool,
    contents: impl FnMut(&mut Ui, BoxPart),
) -> bool {
    draw_resettable_card(ui, title, ("model_setup_section", title), changed, contents)
}

/// Whether any region shows in the Permutations section.
fn has_permutations(data: &ModelPreviewData) -> bool {
    data.model
        .regions
        .iter()
        .any(|region| !is_model_physics_overlay_region(data, region))
}

/// Whether any region is away from what the variant shown gives it.
pub(in crate::app::model_preview) fn permutations_changed(
    data: &ModelPreviewData,
    state: &ModelPreviewState,
) -> bool {
    let wanted = compute_variant_selection(data, state.selected_variant);
    data.model
        .regions
        .iter()
        .filter(|region| !is_model_physics_overlay_region(data, region))
        .any(|region| {
            // A region the panel has not drawn yet starts as it will be drawn.
            let live = state
                .region_selections
                .get(&region.name)
                .cloned()
                .unwrap_or_else(|| ModelRegionSelection {
                    enabled: !region.permutations.is_empty(),
                    permutation: default_permutation(region),
                });
            wanted.get(&region.name) != Some(&live)
        })
}

/// Whether the unit holds a weapon the panel gave it.
fn weapons_changed(state: &ModelPreviewState) -> bool {
    state.weapon.is_some() || state.secondary_weapon.is_some()
}

/// Empties both hands, carrying the selection through the reload.
fn reset_weapons(data: &ModelPreviewData, state: &mut ModelPreviewState) {
    if weapons_changed(state) {
        carry_through_reload(data, state);
        state.weapon = None;
        state.secondary_weapon = None;
    }
}

/// Whether the panel holds any of the object's inputs that a card shows as
/// `rows` (its event effects, or its sliders) off its rest. A name only an
/// earlier load read, carried through a reload, has no row and counts for
/// neither card, so a Reset is never lit for nothing the card shows.
pub(in crate::app::model_preview) fn held_inputs(state: &ModelPreviewState, key: u64, rows: &[&str]) -> bool {
    state.function_inputs.names_of(key).any(|name| rows.contains(&name))
}

/// Lets go of the inputs [`held_inputs`] finds.
pub(in crate::app::model_preview) fn release_inputs(state: &mut ModelPreviewState, key: u64, rows: &[&str]) {
    state.function_inputs.retain_of(key, |name| !rows.contains(&name));
}
