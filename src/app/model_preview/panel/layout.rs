//! The panel entry: the page the preview tab fills, as Blender lays out its
//! editors. The Animation Player is docked along the bottom at a fixed
//! height, the page's full width. Above it the viewport is in the middle of
//! the shared pane grid (`ui_kit::pane_grid`), whose panes hold the setup's
//! tabs: all in one to its right, until the user moves them.

use crate::app::ui_kit::button_icons::{ButtonIcon, close_menu, icon_button, icon_text_button};
use crate::app::ui_kit::dock::{SidebarLimits, TAB_RAIL_WIDTH};
use crate::app::ui_kit::pane_grid::{ColumnSpec, GridLayout, GridSpec, GridState, GridTab, Side};
use crate::app::ui_kit::pane_layouts::{LayoutChange, LayoutKind, LayoutPage, draw_in_menu_strip, draw_layout_menu, split_menu_strip};
use crate::app::ui_kit::style::{subtle_dark, text_dark};
use crate::app::{GameId, TagEntry, TagNameIndex};
use crate::app::editor::FieldEditContext;
use crate::app::editor::is_previewable_geometry_group_for_game;
use crate::app::model_preview::state::MAX_MODEL_SETUP_WIDTH;
use crate::app::model_preview::state::MIN_MODEL_SETUP_WIDTH;
use crate::app::model_preview::state::{DEFAULT_MODEL_SETUP_WIDTH, ModelPreviewState, SetupTab};
use crate::app::model_preview::data::ModelPreviewData;
use crate::app::model_preview::frame;
use blam_sim::animations::animation_playback::PreviewAnimationPlayback;
use crate::app::model_preview::state::ReloadingPreview;
use super::animation::{animation_card_height, draw_animation_player};
use super::functions::{SetupContents, draw_setup_tab, hide_materials, setup_tabs_by};
use super::section::{
    MODEL_PREVIEW_SECTION_GAP, MODEL_PREVIEW_STATS_FOOTER_HEIGHT, ModelPreviewSectionPart,
    MODEL_PREVIEW_TITLE, draw_model_preview_loading_shells, draw_model_preview_section,
    section_title,
};
use super::setup::draw_setup_header_actions;
use super::view_menu::{
    draw_mode_menu, draw_model_layer_toggles, draw_model_other_menu, draw_model_view_settings_menu,
    object_bounding_sphere,
};
use super::viewport_size::draw_model_viewport_with_stats;
use blam_tags::TagFile;
use eframe::egui;
use eframe::egui::{Rect, RichText, Sense, Ui, Vec2};

/// The narrowest the viewport is squeezed to by wide panes.
pub(in crate::app::model_preview) const MIN_MODEL_VIEWPORT_WIDTH: f32 = 320.0;


/// Whether the preview resolves `game`'s materials to textures, by its
/// rules.
pub(in crate::app::model_preview) fn model_preview_supports_textures(game: Option<GameId>) -> bool {
    crate::app::model_preview::load::rules(game).textures
}

/// Under wgpu, say which loose kit (`tags_root`, `definitions_root`) the new
/// renderer reads the tab's render methods from (`next::host::object_view`).
/// Said under the `source_key` of each preview the panel may show this frame
/// (its loaded data, and the data a reload holds aside), as the viewport
/// reads it by `data.source_key`: for an object or a `.model` that is its
/// render model's key, not the tab's, so a source said under the tab's key
/// was never found and every Halo 3, ODST, Reach and Halo 4 object drew
/// plainly. Nothing for a tab outside a loose kit.
pub(in crate::app::model_preview) fn say_preview_source(
    ctx: &egui::Context,
    state: &ModelPreviewState,
    tags_root: Option<&std::path::Path>,
    definitions_root: Option<&std::path::Path>,
    game: Option<GameId>,
) {
    use crate::app::model_preview::next::host::object_view;
    let (Some(tags_root), Some(definitions_root)) = (tags_root, definitions_root) else {
        return;
    };
    let source = object_view::PreviewSource {
        tags_root: tags_root.to_path_buf(),
        game,
        definitions_root: definitions_root.to_path_buf(),
    };
    let loaded = state.data.as_ref().and_then(|data| data.as_ref().ok());
    let held = state.reloading.as_ref().map(|reloading| &reloading.data);
    for data in loaded.into_iter().chain(held) {
        object_view::set_preview_source(ctx, &data.source_key, source.clone());
    }
}

/// The tag a model preview panel shows, and what reads it.
#[derive(Clone, Copy)]
pub(in crate::app) struct PreviewedTag<'a> {
    pub(in crate::app) tag: &'a TagFile,
    pub(in crate::app) entry: &'a TagEntry,
    pub(in crate::app) names: &'a TagNameIndex,
    pub(in crate::app) source_game: Option<GameId>,
}

pub(in crate::app) fn draw_model_preview_panel(
    ui: &mut Ui,
    previewed: PreviewedTag<'_>,
    state: &mut ModelPreviewState,
    model_setup_width: &mut f32,
    edit: &mut FieldEditContext<'_>,
    objectives: Option<&mut crate::app::editor::objectives::ObjectivesViewState>,
) {
    let PreviewedTag {
        tag,
        entry,
        names,
        source_game,
    } = previewed;
    let is_model = is_previewable_geometry_group_for_game(entry.group_tag, names, source_game);
    if !is_model {
        return;
    }
    // Under wgpu a scenario is the new renderer's level panel, before any GL
    // load or viewport. Every other tag keeps this panel, its viewport
    // drawn by the new renderer (`next::host::object_view`), which reads the
    // kit's render methods from the source said here.
    if crate::app::model_preview::next::host::active(ui.ctx()) {
        use crate::app::model_preview::next::host::panel;
        let group_name = names.name_for(entry.group_tag);
        if panel::is_scenario(entry.group_tag, group_name) {
            crate::app::model_preview::next::host::sidebar::properties::note_unsaveable(
                ui.ctx(),
                &entry.key,
                crate::core::document::value::unsaveable_reason(entry, tag),
            );
            return crate::app::model_preview::next::host::draw_panel(ui, &panel::PanelTag {
                key: &entry.key,
                display_path: &entry.display_path,
                group_tag: entry.group_tag,
                group_name,
                game: source_game,
                tag,
                tags_root: edit.tags_root,
                kit_root: edit.kit_layout.map(|layout| layout.root.as_path()),
                definitions_root: edit.definitions_root,
            }, Some(&mut *edit), objectives);
        }
        say_preview_source(ui.ctx(), state, edit.tags_root, edit.definitions_root, source_game);
    }

    let supports_textures = model_preview_supports_textures(source_game);
    if !supports_textures {
        state.render_mode = state.render_mode.without_textures();
    }

    // The rest of the page, so the tab never scrolls: the same height the
    // Tag Fields tab's own scroll area fills.
    let size = Vec2::new(
        ui.available_width().max(1.0),
        ui.available_height().max(1.0),
    );
    let (page, _) = ui.allocate_exact_size(size, Sense::hover());
    // The page draws in a child that cannot grow the tag page past it, and
    // what scroll it leaves is kept from the tag page's scroll area, which
    // on a trackpad rubber-bands even when nothing overflows (as the
    // scenario panel, `next::host::panel::draw_panel`).
    let mut page_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("model_preview_page")
            .max_rect(page)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let mut draw_page = |ui: &mut Ui| {
        let own_view = crate::app::model_preview::load::own_view_settings(tag);
        if state.needs_preview_load(&entry.key) {
            // The same model with new settings (Game Shaders, a weapon) keeps its
            // page: drawn from the model as it was, held aside once the load is
            // asked for, or still in place the pass before it is.
            let same_model = state.loaded_key.as_deref() == Some(entry.key.as_str());
            let shown = match (state.reloading.take(), state.data.take()) {
                (Some(reloading), data) => {
                    state.data = data;
                    Some((reloading, false))
                }
                (None, Some(Ok(data))) if same_model => {
                    let animation = state.animation.display_copy();
                    Some((ReloadingPreview { data, animation }, true))
                }
                (None, data) => {
                    state.data = data;
                    None
                }
            };
            let Some((shown, in_place)) = shown else {
                draw_model_preview_loading_shells(ui, &panel_rects(state, page, *model_setup_width, &every_setup_tab()));
                return;
            };
            let panel = PreviewPanel {
                tag,
                entry,
                source_game,
                supports_textures,
                own_view,
                data: &shown.data,
                reloading: true,
            };
            let animation = shown.animation.display_copy();
            let refreshed = draw_reloading_page(ui, page, &panel, state, animation, model_setup_width, edit);
            // Refresh Model starts over from the loading shells.
            if !refreshed {
                if in_place {
                    state.data = Some(Ok(shown.data));
                } else {
                    state.reloading = Some(shown);
                }
            }
            return;
        }

        let Some(data_result) = state.data.take() else {
            in_rect(ui, page, "model_preview_empty", |ui| {
                ui.label(RichText::new("No preview loaded").color(subtle_dark()));
            });
            return;
        };
        // Held by value while the page draws (the cards take `state` whole), and
        // put back in one place below: a load the cards asked for drops it.
        let mut data = match data_result {
            Ok(data) => data,
            Err(error) => {
                in_rect(ui, page, "model_preview_error", |ui| {
                    ui.colored_label(crate::app::ui_kit::panel_error_text(), &error);
                });
                state.data = Some(Err(error));
                return;
            }
        };
        let panel = PreviewPanel {
            tag,
            entry,
            source_game,
            supports_textures,
            own_view,
            data: &data,
            reloading: false,
        };

        let mut requests = SetupRequests::default();
        // After a reload, the page before it stays beside the new viewport
        // until what follows the load has arrived.
        let now = ui.input(|input| input.time);
        let was_settling = state.settling.is_some();
        let settling = state.settling.take().and_then(|mut settling| {
            settling.since.get_or_insert(now);
            (!state.page_settled(&settling, &data, now)).then_some(settling)
        });
        let held = settling.as_ref().map(|settling| PreviewPanel { data: &settling.page.data, ..panel });
        let beside = held.as_ref().unwrap_or(&panel);
        let shader_inputs = frame::shader_input_names(beside.data, 0);
        let setup = SetupPage::lay_out(page, beside, state, &shader_inputs, edit, *model_setup_width);
        let viewport = setup.rects.setup.main;
        in_rect(ui, viewport, "model_preview_viewport_card", |ui| {
            draw_preview_card(ui, &panel, state, &mut requests, viewport.height());
        });
        if let Some(settling) = &settling {
            draw_still_page(ui, &setup, state, settling.page.animation.display_copy(), model_setup_width, edit);
            ui.ctx().request_repaint();
        } else {
            draw_setup_panes(ui, &setup, state, model_setup_width, edit, &mut requests, true);
            in_rect(ui, setup.rects.animation, "model_preview_animation_card", |ui| {
                draw_animation_player(ui, &panel, state);
            });
            // Scene sound: this pass's step, after the player moved the clip.
            super::animation::publish_object_sound(ui.ctx(), &panel, state, names.name_for(entry.group_tag), &*edit);
        }
        // The old page settled: what was set for its geometry is read by nothing.
        if was_settling && settling.is_none() {
            state.forget_function_inputs_except(&[data.geometry_id]);
        }
        // Refresh Model starts over, with nothing held.
        state.settling = settling.filter(|_| !requests.reload);
        if requests.mutation {
            state.invalidate_load();
        } else if !requests.reload {
            relayout_in_place(&mut data, state);
            state.data = Some(Ok(data));
        }
    };
    draw_page(&mut page_ui);
    if ui.rect_contains_pointer(ui.clip_rect()) {
        ui.input_mut(|input| input.smooth_scroll_delta = Vec2::ZERO);
    }
}

/// A decorator set laid out again as the cards ask, the camera left where it
/// was: the view orbits the bounds' centre plus the focus and fits their
/// radius, both of which a new patch moves, so the focus takes up the move
/// and the zoom the change of radius.
fn relayout_in_place(data: &mut ModelPreviewData, state: &mut ModelPreviewState) {
    use crate::app::model_preview::common::camera::preview_center_radius;
    let mesh = data.mesh_id;
    let (center, radius) = preview_center_radius(&data.model);
    crate::app::model_preview::decorators::relayout(data, state.decorator_layout);
    if data.mesh_id == mesh {
        return;
    }
    let (moved, grown) = preview_center_radius(&data.model);
    state.focus = std::array::from_fn(|axis| center[axis] + state.focus[axis] - moved[axis]);
    if radius > 0.0 && grown > 0.0 {
        state.scale *= grown / radius;
    }
}

/// The page as it was while the same model loads again with new settings
/// (Game Shaders, a weapon): the header works as ever, the viewport waits on
/// the load, and the setup and player show what they did, still, until the
/// new model arrives. Whether Refresh Model was pressed.
fn draw_reloading_page(
    ui: &mut Ui,
    page: Rect,
    panel: &PreviewPanel<'_>,
    state: &mut ModelPreviewState,
    shown_animation: PreviewAnimationPlayback,
    setup_width: &mut f32,
    edit: &mut FieldEditContext<'_>,
) -> bool {
    // Header actions write nothing to the tag; a click on Refresh Model, or
    // a shading change, starts its own load next pass.
    let mut requests = SetupRequests::default();
    let shader_inputs = frame::shader_input_names(panel.data, 0);
    let setup = SetupPage::lay_out(page, panel, state, &shader_inputs, edit, *setup_width);
    let viewport = setup.rects.setup.main;
    in_rect(ui, viewport, "model_preview_viewport_card", |ui| {
        draw_preview_card(ui, panel, state, &mut requests, viewport.height());
    });
    if requests.reload {
        state.invalidate_load();
    }
    draw_still_page(ui, &setup, state, shown_animation, setup_width, edit);
    requests.reload
}

/// The setup's panes and the player, as `shown_animation`, drawn as they
/// look: the panes still move, fold and resize, but nothing in them takes a
/// click.
fn draw_still_page(
    ui: &mut Ui,
    setup: &SetupPage<'_>,
    state: &mut ModelPreviewState,
    shown_animation: PreviewAnimationPlayback,
    setup_width: &mut f32,
    edit: &mut FieldEditContext<'_>,
) {
    // Shown, not worked: what is picked here would be lost to the load's
    // own carry, and the player's clip indexes the old model's list.
    let live = std::mem::replace(&mut state.animation, shown_animation);
    let mut discard = SetupRequests::default();
    draw_setup_panes(ui, setup, state, setup_width, edit, &mut discard, false);
    still(ui, setup.rects.animation, "model_preview_animation_card", |ui| {
        draw_animation_player(ui, setup.panel, state);
    });
    state.animation = live;
}

/// `add_contents` in `rect`, drawn as it looks but taking no clicks.
fn still(ui: &mut Ui, rect: Rect, id: &str, add_contents: impl FnOnce(&mut Ui)) {
    in_rect(ui, rect, id, |ui| {
        ui.visuals_mut().disabled_alpha = 1.0;
        ui.add_enabled_ui(false, add_contents);
    });
}

pub(in crate::app::model_preview) use crate::app::ui_kit::dock::in_rect;

/// Where each card of the panel goes in its page.
pub(in crate::app::model_preview) struct PanelRects {
    /// The viewport's card in the middle, and the setup's panes beside it.
    pub(in crate::app::model_preview) setup: GridLayout,
    /// The Animation Player, along the bottom.
    pub(in crate::app::model_preview) animation: Rect,
    /// The menu row along the top, over the rest.
    pub(in crate::app::model_preview) menus: Rect,
}

/// A column of the setup's panes, with its tab strip: the width the
/// preferences keep is its cards' alone, as before the strip, so a saved
/// width shows the cards as wide as it did.
const SETUP_LIMITS: SidebarLimits = SidebarLimits {
    min: MIN_MODEL_SETUP_WIDTH + TAB_RAIL_WIDTH,
    max: MAX_MODEL_SETUP_WIDTH + TAB_RAIL_WIDTH,
    min_main: MIN_MODEL_VIEWPORT_WIDTH,
    gap: MODEL_PREVIEW_SECTION_GAP,
};

/// The two columns. The left is split off first, and leaves the right one
/// its least width too.
const SETUP_GRID: GridSpec = [
    ColumnSpec {
        limits: SidebarLimits { min_main: SETUP_LIMITS.min_main + SETUP_LIMITS.gap + SETUP_LIMITS.min, ..SETUP_LIMITS },
        fold_below: 0.0,
    },
    ColumnSpec { limits: SETUP_LIMITS, fold_below: 0.0 },
];

/// The setup's tabs before the user moves any.
pub(in crate::app::model_preview) fn new_setup_grid() -> GridState {
    GridState::new([DEFAULT_MODEL_SETUP_WIDTH + TAB_RAIL_WIDTH; 2])
}

/// Every tab a setup can have, for a page whose object isn't known.
pub(in crate::app::model_preview) fn every_setup_tab() -> [GridTab; 6] {
    setup_tabs_by(|_| ("", true))
}

/// Shows `tab` in its pane, its side unfolded.
#[cfg(test)]
pub(in crate::app) fn show_setup_tab(state: &mut ModelPreviewState, tab: SetupTab) {
    state.setup_grid.show(&every_setup_tab(), tab.id(), &SETUP_GRID, f32::INFINITY);
}

/// Whether the setup's `side` is folded to its tab strips.
#[cfg(test)]
pub(in crate::app) fn setup_folded(state: &ModelPreviewState, side: Side) -> bool {
    state.setup_grid.folded(&SETUP_GRID, side, f32::INFINITY)
}

/// Splits `page` into the panel's cards: `tabs` where the user left them,
/// the right column's cards `setup_width` wide.
pub(in crate::app::model_preview) fn panel_rects(
    state: &mut ModelPreviewState,
    page: Rect,
    setup_width: f32,
    tabs: &[GridTab],
) -> PanelRects {
    let (menus, page) = split_menu_strip(page);
    let animation_height = animation_card_height(page.width());
    let animation = Rect::from_min_max(egui::pos2(page.left(), page.bottom() - animation_height), page.max);
    let bottom = (animation.top() - MODEL_PREVIEW_SECTION_GAP).max(page.top());
    let above = Rect::from_min_max(page.min, egui::pos2(page.right(), bottom));
    // Every tab on Standard shares the right column's width; one showing a
    // saved layout keeps that layout's own.
    if !state.layout_pick.is_saved() {
        state.setup_grid.set_width(Side::Right, setup_width + TAB_RAIL_WIDTH);
    }
    PanelRects { setup: state.setup_grid.layout(&SETUP_GRID, above, tabs), animation, menus }
}

/// The least width of a column showing a shader's grid: the grid's own,
/// with the pane's and the card's padding and the tab strip.
const MATERIALS_SETUP_WIDTH: f32 =
    crate::app::editor::SHADER_GRID_MIN_WIDTH + 4.0 * SETUP_PANEL_PADDING + 24.0 + TAB_RAIL_WIDTH;

/// A pass's setup: the page it is drawn from, what its tabs show, and where
/// they are.
struct SetupPage<'a> {
    panel: &'a PreviewPanel<'a>,
    contents: SetupContents<'a>,
    tabs: [GridTab; 6],
    rects: PanelRects,
    /// The object's Scene Sound (the same section the scenario's Sound card
    /// shows); none for a bare model, render model or structure, which owns
    /// no sound (spec §5.1).
    scene_sound: Option<(GameId, crate::app::audio::scene::PlaybackKey)>,
}

impl<'a> SetupPage<'a> {
    fn lay_out(
        page: Rect,
        panel: &'a PreviewPanel<'a>,
        state: &mut ModelPreviewState,
        shader_inputs: &'a [String],
        edit: &FieldEditContext<'_>,
        setup_width: f32,
    ) -> Self {
        let scene_sound = match (panel.source_game, edit.kit) {
            (Some(game), Some(kit)) if blam_sim::objects::object_types::object_type_from_group_tag(game, panel.entry.group_tag.to_be_bytes()).is_some() => {
                Some((game, crate::app::audio::scene::PlaybackKey { kit, key: panel.entry.key.clone() }))
            }
            _ => None,
        };
        let contents = SetupContents::read(panel.data, state, shader_inputs, panel.supports_textures, scene_sound.is_some());
        let mut tabs = contents.tabs();
        // Wide enough for a shader's grid while the Materials card shows one.
        if state.material_editor.as_ref().is_some_and(|editor| editor.selected.is_some())
            && let Some(materials) = tabs.iter_mut().find(|tab| tab.id == SetupTab::Materials.id())
        {
            materials.least_width = MATERIALS_SETUP_WIDTH;
        }
        let rects = panel_rects(state, page, setup_width, &tabs);
        Self { panel, contents, tabs, rects, scene_sound }
    }
}

/// What every section of a loaded preview's panel draws from.
pub(in crate::app::model_preview) struct PreviewPanel<'a> {
    pub(in crate::app::model_preview) tag: &'a TagFile,
    pub(in crate::app::model_preview) entry: &'a TagEntry,
    pub(in crate::app::model_preview) source_game: Option<GameId>,
    pub(in crate::app::model_preview) supports_textures: bool,
    /// The view menu's own settings for the tag's model, if its game has any.
    pub(in crate::app::model_preview) own_view: Option<crate::app::model_preview::panel::games::OwnViewSettings>,
    pub(in crate::app::model_preview) data: &'a ModelPreviewData,
    /// Drawn from the model as it was while another loads: the viewport
    /// waits. Said here, not asked of the state, whose data the page holds
    /// out while it draws.
    pub(in crate::app::model_preview) reloading: bool,
}

/// What the panel's header actions asked for this pass.
#[derive(Default)]
pub(in crate::app::model_preview) struct SetupRequests {
    /// A variant was written, so the preview loads again.
    pub(in crate::app::model_preview) mutation: bool,
    /// Refresh Model was pressed.
    pub(in crate::app::model_preview) reload: bool,
}

/// The Model Preview card, `height` tall: the viewport over its stats
/// footer.
pub(in crate::app::model_preview) fn draw_preview_card(
    ui: &mut Ui,
    panel: &PreviewPanel<'_>,
    state: &mut ModelPreviewState,
    requests: &mut SetupRequests,
    height: f32,
) {
    let body_height = (height - PREVIEW_HEADER_HEIGHT).max(1.0);
    draw_model_preview_section(
        ui,
        MODEL_PREVIEW_TITLE,
        Some(body_height),
        |ui, part| match part {
            ModelPreviewSectionPart::Header => draw_preview_header(ui, panel, state, requests),
            ModelPreviewSectionPart::Body => {
                let viewport = Vec2::new(
                    ui.available_width().max(1.0),
                    (body_height - MODEL_PREVIEW_STATS_FOOTER_HEIGHT).max(1.0),
                );
                draw_model_viewport_with_stats(ui, panel.data, state, viewport, panel.reloading);
            }
        },
    );
}

/// The Model Preview card's header height: one row.
pub(in crate::app::model_preview) const PREVIEW_HEADER_HEIGHT: f32 = 40.0;

/// The setup's panes, with the tab picked in each, where the user left them;
/// what is moved, picked, folded and resized is kept. Not `live`, the cards
/// are drawn as they look but take no clicks. A right-click on a tab has
/// Reset layout.
fn draw_setup_panes(
    ui: &mut Ui,
    setup: &SetupPage<'_>,
    state: &mut ModelPreviewState,
    setup_width: &mut f32,
    edit: &mut FieldEditContext<'_>,
    requests: &mut SetupRequests,
    live: bool,
) {
    // A new tab opens on the kind's default layout; one laid out last pass
    // is the layout as picked.
    if let Some(change) = state.layout_pick.start(ui.ctx(), LayoutKind::Model) {
        state.pending_layout = Some(change);
    }
    if state.pending_layout.is_none() {
        let grid = &state.setup_grid;
        state.layout_pick.settle(|| grid.save(Vec::new()));
    }
    if live {
        draw_in_menu_strip(ui, setup.rects.menus, "model_preview_menus", |ui| draw_layout_picker(ui, state, false));
    }
    // Out of the state while its cards, which take all of it, draw.
    let mut grid = std::mem::replace(&mut state.setup_grid, new_setup_grid());
    let mut materials_shown = false;
    let mut reset = false;
    grid.draw(
        ui,
        &setup.panel.entry.key,
        &SETUP_GRID,
        &setup.rects.setup,
        &setup.tabs,
        &mut |ui, tab| {
            let Some(tab) = SetupTab::of_id(tab.id) else { return };
            materials_shown |= tab == SetupTab::Materials;
            if !live {
                ui.visuals_mut().disabled_alpha = 1.0;
                ui.disable();
            }
            draw_setup_pane(ui, setup, tab, state, edit, requests);
        },
        &mut |ui, _| {
            if ui.button("Reset layout").on_hover_text("Every tab back in the pane at the right, in its own order.").clicked() {
                reset = true;
                close_menu(ui);
            }
        },
    );
    if !materials_shown {
        hide_materials(state, &setup.contents, live);
    }
    if reset {
        grid = new_setup_grid();
    }
    // Laid out from the next pass.
    let changed = state.pending_layout.take().map(|change| {
        grid = match change {
            LayoutChange::Standard => new_setup_grid(),
            LayoutChange::Apply(saved) => GridState::restore(&saved, &every_setup_tab()),
        };
        ui.ctx().request_repaint();
    });
    // The shared width follows the user's resizing, not a layout switched
    // to: Standard takes the shared width from the next pass.
    if changed.is_none() && !state.layout_pick.is_saved() {
        *setup_width = grid.width(Side::Right) - TAB_RAIL_WIDTH;
    }
    state.setup_grid = grid;
}

/// `tab`'s cards filling its pane, scrolling together, clear of the scroll
/// bar that floats over the pane's right edge.
fn draw_setup_pane(
    ui: &mut Ui,
    setup: &SetupPage<'_>,
    tab: SetupTab,
    state: &mut ModelPreviewState,
    edit: &mut FieldEditContext<'_>,
    requests: &mut SetupRequests,
) {
    let panel = setup.panel;
    // The scroll area reaches the pane's border at the right, so its scroll
    // bar, which floats and shows only while used, rides in the padding
    // rather than taking room of its own.
    let mut rect = ui.max_rect();
    rect.max.x += SETUP_PANEL_PADDING;
    in_rect(ui, rect, "model_setup_pane", |ui| {
        crate::app::ScrollArea::vertical()
            .id_salt(("model_setup_body", tab.id()))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(egui::Margin { right: SETUP_PANEL_PADDING as i8, ..Default::default() })
                    .show(ui, |ui| {
                        // A card leaves 8 points above it for what came before;
                        // the first has nothing before it, and starts level with
                        // the viewport's card.
                        ui.add_space(-(8.0 - ui.spacing().item_spacing.y).max(0.0));
                        draw_setup_tab(ui, panel.data, state, &setup.contents, tab, &mut |ui, state| {
                            draw_setup_header_actions(ui, panel, state, edit, requests)
                        });
                        if let Some((game, key)) = &setup.scene_sound
                            && tab == SetupTab::Sound
                        {
                            draw_model_preview_section(ui, SCENE_SOUND_TITLE, None, |ui, part| {
                                if part == ModelPreviewSectionPart::Body {
                                    crate::app::audio::scene::draw_scene_sound(ui, Some(key), Some(*game));
                                }
                            });
                        }
                    });
            });
    });
}

/// The room between the setup panel's border and its cards.
pub(in crate::app) const SETUP_PANEL_PADDING: f32 = 8.0;

/// The object preview's Scene Sound card title.
pub(in crate::app::model_preview) const SCENE_SOUND_TITLE: &str = "Scene Sound";

/// How much of the Model Preview card's header a narrow card keeps, widest
/// first: each step gives up more to fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeaderFit {
    /// Every control with its label.
    Full,
    /// The right group's View, Shading and Refresh Model as icons.
    Compact,
    /// As Compact, with the model toggles folded into the Other menu.
    Folded,
}

/// The Model Preview card's header. Right to left: the snapshot, View and
/// Shading menus, then Refresh Model. At the left, the model and armature
/// toggles, or the card's title for a tag with none, then the Other menu.
/// The two groups are measured first, and a card too narrow for both gives
/// up labels, then the toggles ([`HeaderFit`]), rather than overlap them.
pub(in crate::app::model_preview) fn draw_preview_header(
    ui: &mut Ui,
    panel: &PreviewPanel<'_>,
    state: &mut ModelPreviewState,
    requests: &mut SetupRequests,
) {
    state.bounding_sphere = object_bounding_sphere(panel.tag, panel.source_game);
    let fit = header_fit(ui, panel, state);
    let compact = fit != HeaderFit::Full;
    // Right of the View menu, as the header lays out from the right.
    super::snapshot::draw_snapshot_controls(ui, state);
    draw_model_view_settings_menu(
        ui,
        panel.data,
        state,
        panel.supports_textures,
        panel.own_view,
        compact,
    );
    // Right of Refresh Model, as the header lays out from the right.
    draw_refresh_button(ui, state, requests, compact);
    // What the menus leave, from the header's left edge. Even narrower than
    // the folded header fits, what doesn't fit is cut off, not drawn over
    // the menus.
    let left = ui.available_rect_before_wrap();
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(left)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            // Cut at the sides only: a hovered button's outline stands out
            // past the row's top and bottom.
            let clip = ui.clip_rect();
            ui.set_clip_rect(egui::Rect::from_x_y_ranges(left.x_range(), clip.y_range()).intersect(clip));
            draw_mode_menu(ui, state, has_armature(panel), fit == HeaderFit::Folded);
            match fit {
                HeaderFit::Folded => {
                    let mut toggles = |ui: &mut Ui, state: &mut ModelPreviewState| draw_header_toggles(ui, panel, state);
                    draw_model_other_menu(ui, panel.data, state, Some(&mut toggles));
                }
                HeaderFit::Full | HeaderFit::Compact => {
                    if !draw_header_toggles(ui, panel, state) {
                        section_title(ui, MODEL_PREVIEW_TITLE);
                    }
                    draw_model_other_menu(ui, panel.data, state, None);
                }
            }
        },
    );
}

/// The Layout menu, first in the page's menu row: the setup panes' saved
/// layouts. One picked is laid out when the panes next draw
/// ([`draw_setup_panes`]).
fn draw_layout_picker(ui: &mut Ui, state: &mut ModelPreviewState, compact: bool) {
    let grid = &state.setup_grid;
    let page = LayoutPage { kind: LayoutKind::Model, matches: &|saved| grid.matches(saved), now: &|| grid.save(Vec::new()), sides: grid.side_shapes() };
    if let Some(change) = draw_layout_menu(ui, &page, &mut state.layout_pick, compact) {
        state.pending_layout = Some(change);
    }
}

/// The header's model and armature toggles; false for a tag with none.
fn draw_header_toggles(ui: &mut Ui, panel: &PreviewPanel<'_>, state: &mut ModelPreviewState) -> bool {
    draw_model_layer_toggles(
        ui,
        panel.tag,
        panel.data,
        state,
        panel.own_view,
        panel.source_game,
        has_armature(panel),
    )
}

fn has_armature(panel: &PreviewPanel<'_>) -> bool {
    !panel.data.model.nodes.is_empty()
}

fn draw_refresh_button(ui: &mut Ui, state: &mut ModelPreviewState, requests: &mut SetupRequests, compact: bool) {
    const TIP: &str = "Load the model again from its tags.";
    let response = if compact {
        icon_button(ui, ButtonIcon::Refresh, "Refresh Model", true, text_dark())
            .on_hover_text(format!("Refresh Model\n{TIP}"))
    } else {
        icon_text_button(ui, ButtonIcon::Refresh, "Refresh Model", true).on_hover_text(TIP)
    };
    if response.clicked() {
        state.invalidate_load();
        requests.reload = true;
    }
}

/// The widest [`HeaderFit`] whose two groups fit the header side by side,
/// each group drawn first where nothing shows and nothing can be clicked,
/// to measure it.
fn header_fit(ui: &mut Ui, panel: &PreviewPanel<'_>, state: &mut ModelPreviewState) -> HeaderFit {
    let available = ui.available_width();
    let gap = ui.spacing().item_spacing.x;
    let mut measure = |salt: &str, draw: &mut dyn FnMut(&mut Ui, &mut ModelPreviewState)| {
        // Far off the page, so its widgets lie under nothing real.
        let far = egui::Rect::from_min_size(egui::pos2(-100_000.0, -100_000.0), egui::vec2(10_000.0, 100.0));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(salt)
                .max_rect(far)
                .layout(egui::Layout::left_to_right(egui::Align::Center))
                .invisible()
                .sizing_pass(),
        );
        draw(&mut child, state);
        child.min_rect().width()
    };
    let right = |compact: bool| {
        move |ui: &mut Ui, state: &mut ModelPreviewState| {
            super::snapshot::draw_snapshot_controls(ui, state);
            draw_model_view_settings_menu(ui, panel.data, state, panel.supports_textures, panel.own_view, compact);
            draw_refresh_button(ui, state, &mut SetupRequests::default(), compact);
        }
    };
    let right_full = measure("header_measure_right_full", &mut right(false));
    let right_compact = measure("header_measure_right_compact", &mut right(true));
    let left_full = measure("header_measure_left", &mut |ui, state| {
        draw_mode_menu(ui, state, has_armature(panel), false);
        if !draw_header_toggles(ui, panel, state) {
            section_title(ui, MODEL_PREVIEW_TITLE);
        }
        draw_model_other_menu(ui, panel.data, state, None);
    });
    if right_full + gap + left_full <= available {
        HeaderFit::Full
    } else if right_compact + gap + left_full <= available {
        HeaderFit::Compact
    } else {
        HeaderFit::Folded
    }
}

/// What the preview panel and its tab call themselves, by tag group. Only
/// `.model`-family tags actually show a *render model*; the derived previews
/// name what they draw.
pub(in crate::app) fn preview_panel_title(group_tag: u32) -> &'static str {
    match &group_tag.to_be_bytes() {
        b"coll" => "Collision Model",
        b"phmo" => "Physics Model",
        b"sbsp" => "Structure BSP",
        b"scnr" => "Scenario Geometry",
        _ => "Model Preview",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::model_preview::common::camera::preview_center_radius;
    use crate::app::model_preview::harness::kit::{kit_preview, kit_root};

    /// With `BLAM_TEST_H3EK`: a bigger patch leaves the camera where it
    /// was. The view orbits the bounds' centre plus the focus at a zoom of
    /// the scale over the radius, and the new bounds move both; the world
    /// point and the world size of a pixel stay.
    #[test]
    fn a_new_patch_leaves_the_camera_alone() {
        let Some(root) = kit_root(GameId::Halo3) else {
            return;
        };
        let mut data = kit_preview(
            &root,
            GameId::Halo3,
            "levels\\shared\\decorators\\outskirts_tall_grass\\isolation_deadgrass",
            "decorator_set",
            *b"dctr",
        );
        let mut state = ModelPreviewState {
            focus: [0.3, -0.2, 0.1],
            scale: 2.0,
            ..Default::default()
        };
        let view = |data: &ModelPreviewData, state: &ModelPreviewState| {
            let (center, radius) = preview_center_radius(&data.model);
            let orbit: [f32; 3] = std::array::from_fn(|axis| center[axis] + state.focus[axis]);
            (orbit, state.scale / radius)
        };
        let before = view(&data, &state);
        state.decorator_layout.size = 12.0;
        relayout_in_place(&mut data, &mut state);
        let after = view(&data, &state);
        assert_ne!(preview_center_radius(&data.model).1, 0.0);
        assert!((0..3).all(|axis| (before.0[axis] - after.0[axis]).abs() < 1e-4), "{before:?} {after:?}");
        assert!((before.1 - after.1).abs() < 1e-5, "{before:?} {after:?}");
        assert_ne!(state.scale, 2.0, "the zoom took up the new radius");
    }
}
