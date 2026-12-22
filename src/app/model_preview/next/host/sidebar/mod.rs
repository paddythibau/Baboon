//! The scenario tab's cards, one per Sapien window (plan §1.1): Hierarchy
//! in a pane left of the level view, as layers sit beside a canvas, and the
//! rest as the tabs of a sidebar right of it, in the object preview's card
//! style (`editor::fields::draw_foundation_card`), one card shown at a
//! time. Owned by P1-A.
//!
//! - **A card** is a [`CardDef`] constant in its own file (`level.rs`,
//!   `layers.rs`, `log.rs`, and the other packages' `camera.rs`,
//!   `hierarchy.rs`, `properties.rs`, …), listed in [`REGISTRY`] in Sapien's
//!   card order. A card the tab's game lacks ([`CardDef::games`]) is absent,
//!   not greyed. Cards that go together share a tab ([`TAB_GROUPS`]),
//!   stacked in it.
//! - **The panes** are the shared grid's (`ui_kit::pane_grid`): a column at
//!   either side of the view, each of up to three stacked panes of tabs,
//!   between which the tabs drag.
//! - **What a card draws from** is a [`CardCx`]: the tab's key, game,
//!   document, loaded level, level view, field-edit context, and per-tab
//!   state of the card's own type ([`CardCx::tab_state`]).
//! - **The layout is the tab's** ([`SidebarState`], in egui memory by the
//!   tab's key): which cards the View menu hides, where the tabs are, which
//!   of them show, the panes' sizes, and which columns are folded to their
//!   tab strips.
//! - **Narrow screens.** Below [`AUTO_RAIL_BELOW`] points of page the
//!   sidebar folds to its tab strip by default (the strip's top button
//!   overrides it, per tab); picking a tab unfolds it. Nothing needs a wheel
//!   or a middle button: every list scrolls by its bar as well.

pub mod layers;
pub mod level;
pub mod log;
// The other P1 packages' cards (plan §4 P1): each file exposes `pub const
// CARD: CardDef`.
pub mod camera;
pub mod hierarchy;
pub mod properties;
// P3-E's card: C7.
pub mod palettes;
// P2-A's cards: C8, C9, C10, C17.
pub mod cinematics;
pub mod comments;
pub mod netgame;
pub mod volumes;
// P2-B's cards: C11, C12.
pub mod ai;
pub mod ai_objectives;
// P2-C's card: C14.
pub mod clusters;
// P2-D's cards: C15, C16.
pub mod lighting;
pub mod sound;
// P2-E's card: C18.
pub mod measure;
// P3-D's card: C6.
pub mod tool_options;

use std::collections::HashSet;
use std::sync::Arc;

use blam_sim::scenario::scenario_zone_sets::BspSelection;
use blam_tags::TagFile;
use blam_tags::game::GameId;
use eframe::egui;
use eframe::egui::{Rect, Ui};

use super::panel::LevelViewInner;
use crate::app::model_preview::next::overlay as ov;
use super::state::with_tab_state;
use crate::app::ui_kit::pane_layouts::{Arrangement, LayoutChange, LayoutKind, LayoutPick, SavedPane};
pub use super::toolbar::{ToolMode, ToolbarMenu};
pub use self::log::LogLevel;
use crate::app::editor::FieldEditContext;
use crate::app::editor::fields::{BoxPart, draw_foundation_box_opened, draw_foundation_card};
use blam_render::main::main_game::LoadedLevel;
use crate::app::ui_kit::button_icons::{ButtonIcon, close_menu, icon_menu_button};
use crate::app::ui_kit::dock::{RailIcon, SidebarLimits};
use crate::app::ui_kit::pane_grid::{ColumnSpec, GridSpec, GridState, GridTab};
pub(in crate::app) use crate::app::ui_kit::pane_grid::{GridLayout, Side};
use crate::app::ui_kit::CheckboxUi as _;
use crate::app::ui_kit::style::subtle_dark;

/// The sidebar's width when the tab first shows.
pub const DEFAULT_WIDTH: f32 = 320.0;
/// How wide the sidebar is dragged, and what it leaves the view.
pub const LIMITS: SidebarLimits = SidebarLimits { min: 260.0, max: 640.0, min_main: 320.0, gap: 8.0 };
/// The left pane's card: Hierarchy, as layers sit beside a canvas.
pub const LEFT_CARD: CardId = CardId::HIERARCHY;
/// The left pane's width when the tab first shows.
pub const LEFT_DEFAULT_WIDTH: f32 = 314.0;
/// How wide the left pane is dragged, and what it leaves the view and the
/// sidebar.
pub const LEFT_LIMITS: SidebarLimits = SidebarLimits { min: 234.0, max: 514.0, min_main: 640.0, gap: 8.0 };
/// A tab of the sidebar: cards that go together, stacked in it. A card in
/// no group has a tab of its own.
pub struct TabGroup {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: ButtonIcon,
    pub cards: &'static [CardId],
}

/// The sidebar's tabs, by theme. A tab sits where its first card is in
/// the cards' order.
pub const TAB_GROUPS: &[TabGroup] = &[
    TabGroup { id: "view", title: "View", icon: ButtonIcon::View, cards: &[CardId::LEVEL, CardId::LAYERS, ov::CARD_CLUSTERS] },
    TabGroup {
        id: "tools",
        title: "Tools",
        icon: ButtonIcon::ToolMove,
        cards: &[CardId::CAMERA, tool_options::CARD_TOOL_OPTIONS, ov::CARD_MEASURE],
    },
    TabGroup {
        id: "markers",
        title: "Markers",
        icon: ButtonIcon::Markers,
        cards: &[ov::CARD_NETGAME, ov::CARD_VOLUMES, ov::CARD_CINEMATICS, ov::CARD_COMMENTS],
    },
    TabGroup { id: "environment", title: "Environment", icon: ButtonIcon::Shading, cards: &[ov::CARD_LIGHTING, ov::CARD_SOUND] },
    TabGroup { id: "ai", title: "AI", icon: ButtonIcon::Objectives, cards: &[ov::CARD_AI, ov::CARD_AI_OBJECTIVES] },
];

/// One of the sidebar's tabs, for a tab's cards: its group's, or a lone
/// card's own.
pub struct SidebarTab<'r> {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: ButtonIcon,
    pub cards: Vec<&'r CardDef>,
}

/// Below this page width the sidebar folds to its tabs unless the tab says
/// otherwise: a 13-inch laptop's pane beside the browser.
pub const AUTO_RAIL_BELOW: f32 = 900.0;
/// The room right of stacked cards, for their scroll bar.
const CARD_GUTTER: i8 = 8;
/// The two columns: the left folds only by its own button, the right by the
/// page's width too.
const GRID: GridSpec = [
    ColumnSpec { limits: LEFT_LIMITS, fold_below: 0.0 },
    ColumnSpec { limits: LIMITS, fold_below: AUTO_RAIL_BELOW },
];

/// A card's stable key: the layout keeps cards by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CardId(pub &'static str);

impl CardId {
    /// C1 Level (P1-A).
    pub const LEVEL: CardId = CardId("level");
    /// C2 Layers & render (P1-A).
    pub const LAYERS: CardId = CardId("layers");
    /// C3 Hierarchy (P1-D).
    pub const HIERARCHY: CardId = CardId("hierarchy");
    /// C4 Properties (P1-F).
    pub const PROPERTIES: CardId = CardId("properties");
    /// C5 Camera (P1-B).
    pub const CAMERA: CardId = CardId("camera");
    /// C24 Log (P1-A).
    pub const LOG: CardId = CardId("log");
}

/// The games a card is for: a bit per [`GameId`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSet(u32);

impl GameSet {
    const fn bit(game: GameId) -> u32 {
        1 << (game as u32)
    }

    #[cfg(test)]
    pub const NONE: GameSet = GameSet(0);
    /// The seven MCC games.
    pub const ALL: GameSet = GameSet::from_games(&[
        GameId::HaloCe,
        GameId::Halo2,
        GameId::Halo2Amp,
        GameId::Halo3,
        GameId::Halo3Odst,
        GameId::HaloReach,
        GameId::Halo4,
    ]);
    /// The plan's "H4" column: Halo 4 and H2AMP, whose Sapien is Halo 4's.
    pub const H4: GameSet = GameSet::from_games(&[GameId::Halo4, GameId::Halo2Amp]);
    /// Every MCC game but Halo CE.
    pub const H2_ON: GameSet = GameSet::ALL.without(GameId::HaloCe);
    /// Halo 3 and its descendants (ODST, Reach, Halo 4, H2AMP).
    pub const H3_ON: GameSet = GameSet::H2_ON.without(GameId::Halo2);

    pub const fn from_games(games: &[GameId]) -> GameSet {
        let mut mask = 0;
        let mut i = 0;
        while i < games.len() {
            mask |= GameSet::bit(games[i]);
            i += 1;
        }
        GameSet(mask)
    }

    pub const fn with(self, game: GameId) -> GameSet {
        GameSet(self.0 | GameSet::bit(game))
    }

    pub const fn without(self, game: GameId) -> GameSet {
        GameSet(self.0 & !GameSet::bit(game))
    }

    pub const fn contains(self, game: GameId) -> bool {
        self.0 & GameSet::bit(game) != 0
    }

    /// Whether a tab of `game` shows the card: a tab whose game is not known
    /// shows only the cards every game has.
    pub fn admits(self, game: Option<GameId>) -> bool {
        match game {
            Some(game) => self.contains(game),
            None => self.0 & GameSet::ALL.0 == GameSet::ALL.0,
        }
    }
}

/// A card's header controls or body.
pub type CardFn = fn(&mut Ui, &mut CardCx<'_, '_>);
/// A card's items in one of the toolbar's menus.
pub type CardMenuFn = fn(&mut Ui, ToolbarMenu, &mut CardCx<'_, '_>);

/// One card of the sidebar.
#[derive(Clone, Copy)]
pub struct CardDef {
    pub id: CardId,
    pub title: &'static str,
    /// Its icon on the sidebar's tab strip.
    pub icon: ButtonIcon,
    pub games: GameSet,
    /// Its body waits for the level to load.
    pub needs_level: bool,
    /// Small controls at the right of its header.
    pub header: Option<CardFn>,
    pub body: CardFn,
    /// Items it adds to the toolbar's menus.
    pub menu: Option<CardMenuFn>,
}

/// Every card, in Sapien's card order (plan §1.1). Later phases add theirs
/// here.
pub const REGISTRY: &[CardDef] = &[
    level::CARD,
    layers::CARD,
    hierarchy::CARD,
    properties::CARD,
    camera::CARD,
    tool_options::CARD, // C6
    palettes::CARD,     // C7
    netgame::CARD,       // C8
    volumes::CARD,       // C9
    cinematics::CARD,    // C10
    ai::CARD,            // C11
    ai_objectives::CARD, // C12
    clusters::CARD,      // C14
    lighting::CARD,      // C15
    sound::CARD,         // C16
    comments::CARD,      // C17
    measure::CARD,       // C18
    log::CARD,
];

/// What the panel is asked for by its cards and toolbar this pass.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PanelRequests {
    /// Load the level again with this zone set or BSP (`None`: Sapien's
    /// initial selection).
    pub selection: Option<Option<BspSelection>>,
}

/// What a card draws from.
pub struct CardCx<'a, 'e> {
    pub ctx: egui::Context,
    /// The scenario tab's tag key.
    pub tab_key: &'a str,
    pub game: Option<GameId>,
    /// The document: the editor's copy, unsaved edits and all.
    pub tag: &'a TagFile,
    /// The level shown; `None` while it loads or when it did not.
    pub loaded: Option<Arc<LoadedLevel>>,
    /// The tab's level view: camera, colouring, layers, the walk.
    pub view: &'a mut LevelViewInner,
    /// The tab's field-edit context; `None` in a headless test.
    pub edit: Option<&'a mut FieldEditContext<'e>>,
    /// The card was revealed this pass ([`reveal`]): scroll to it, focus
    /// its search.
    pub revealed: bool,
    pub requests: &'a mut PanelRequests,
}

impl CardCx<'_, '_> {
    /// Per-tab state of the caller's own type, in egui memory by this tab's
    /// key. `f` runs inside egui's memory lock: it must not call into the
    /// context.
    pub fn tab_state<T, R>(&self, f: impl FnOnce(&mut T) -> R) -> R
    where
        T: Clone + Default + Send + Sync + 'static,
    {
        with_tab_state::<T, R>(&self.ctx, self.tab_key, f)
    }

    /// A line in this tab's Log card.
    pub fn log(&self, level: LogLevel, text: impl Into<String>) {
        log::push(&self.ctx, self.tab_key, level, text);
    }

    /// Show and scroll to `card` next pass, picking its tab.
    pub fn reveal(&self, card: CardId) {
        reveal(&self.ctx, self.tab_key, card);
    }

    /// The toolbar's tool mode.
    pub fn tool_mode(&self) -> ToolMode {
        super::toolbar::tool_mode(&self.ctx, self.tab_key)
    }
}

/// A card [`reveal`] asked for, until the sidebar draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PendingReveal {
    card: Option<CardId>,
    /// Asked for in an earlier pass, which had no room laid out for it.
    again: bool,
}

/// Show and scroll to `card` in `tab_key`'s sidebar next pass (picking its
/// tab, and unfolding the sidebar): for keyboard bindings and menu items
/// outside a card.
pub fn reveal(ctx: &egui::Context, tab_key: &str, card: CardId) {
    with_tab_state::<PendingReveal, _>(ctx, tab_key, |pending| *pending = PendingReveal { card: Some(card), again: false });
    ctx.request_repaint();
}

/// The tab's sidebar layout.
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarState {
    /// Cards the View menu hides.
    pub hidden: HashSet<CardId>,
    /// Cards folded in a tab of several.
    pub collapsed: HashSet<CardId>,
    /// Where the tabs are, and the panes' sizes.
    pub(in crate::app) grid: GridState,
    /// The saved layout shown (`ui_kit::pane_layouts`), and one picked, laid
    /// out once the sidebar next draws.
    pub(in crate::app) layout_pick: LayoutPick,
    pub(in crate::app) pending_layout: Option<LayoutChange>,
    /// What the saved layout applied placed or hid that this level's game
    /// lacks, kept to write back when it is saved again.
    aside: Aside,
}

/// A saved layout's tabs and hidden cards another game has and this one
/// doesn't: layouts are shared across games.
#[derive(Clone, Debug, Default, PartialEq)]
struct Aside {
    /// Each tab's column, its pane there and its id.
    tabs: Vec<(usize, usize, String)>,
    hidden: Vec<String>,
}

impl Default for SidebarState {
    fn default() -> Self {
        SidebarState {
            hidden: HashSet::new(),
            collapsed: HashSet::new(),
            grid: GridState::new([LEFT_DEFAULT_WIDTH, DEFAULT_WIDTH]),
            layout_pick: LayoutPick::default(),
            pending_layout: None,
            aside: Aside::default(),
        }
    }
}

impl SidebarState {
    pub fn is_hidden(&self, card: CardId) -> bool {
        self.hidden.contains(&card)
    }

    pub fn set_hidden(&mut self, card: CardId, hidden: bool) {
        set_hidden(&mut self.hidden, card, hidden);
    }

    /// The panes and the hidden cards, as a saved layout keeps them, with
    /// what the layout applied kept for other games put back.
    pub(in crate::app) fn saved_layout(&self) -> Arrangement {
        let mut hidden: Vec<String> = self.hidden.iter().map(|card| card.0.to_owned()).chain(self.aside.hidden.iter().cloned()).collect();
        hidden.sort_unstable();
        let mut saved = self.grid.save(hidden);
        for (column, pane, tab) in &self.aside.tabs {
            let panes = &mut saved.columns[*column].panes;
            match panes.get_mut(*pane) {
                Some(pane) => pane.tabs.push(tab.clone()),
                None => panes.push(SavedPane { tabs: vec![tab.clone()], current: None, share: 1.0 }),
            }
        }
        saved
    }

    /// Whether the panes and hidden cards are as `saved` has them.
    pub(in crate::app) fn matches_layout(&self, saved: &Arrangement) -> bool {
        let hidden = || saved.hidden.iter().filter(|name| !self.aside.hidden.contains(name));
        self.grid.matches(saved)
            && self.hidden.len() == hidden().count()
            && hidden().all(|name| self.hidden.iter().any(|card| card.0 == name))
    }

    /// Lays out `change` among `game`'s tabs: Standard is the panes as they
    /// start, every card shown.
    fn apply_layout(&mut self, change: LayoutChange, registry: &[CardDef], game: Option<GameId>) {
        let fresh = Self::default();
        match change {
            LayoutChange::Standard => (self.hidden, self.grid, self.aside) = (fresh.hidden, fresh.grid, fresh.aside),
            LayoutChange::Apply(saved) => {
                let tabs = self.grid_tabs(registry, game);
                self.grid = GridState::restore(&saved, &tabs);
                self.hidden = registry.iter().map(|card| card.id).filter(|card| saved.hidden.iter().any(|name| name == card.0)).collect();
                // Every tab this game can have, hidden ones too.
                let known = tabs_of(registry, game);
                let tabs = saved.columns.iter().enumerate().flat_map(|(column, held)| {
                    held.panes.iter().enumerate().flat_map(move |(pane, held)| held.tabs.iter().map(move |tab| (column, pane, tab)))
                });
                self.aside = Aside {
                    tabs: tabs.filter(|(_, _, tab)| !known.iter().any(|known| known.id == tab.as_str())).map(|(column, pane, tab)| (column, pane, tab.clone())).collect(),
                    hidden: saved.hidden.iter().filter(|name| !registry.iter().any(|card| card.id.0 == name.as_str())).cloned().collect(),
                };
            }
        }
    }

    /// Whether the sidebar is folded to its tabs on a page `page_width` wide.
    pub fn rail_on(&self, page_width: f32) -> bool {
        self.grid.folded(&GRID, Side::Right, page_width)
    }

    /// Every tab with every card `game` has, hidden ones included, in the
    /// panes' order (the left column's, then the right's): what the Windows
    /// menu and a tab's right-click menu list.
    pub fn every_tab<'r>(&self, registry: &'r [CardDef], game: Option<GameId>) -> Vec<SidebarTab<'r>> {
        let mut tabs = tabs_of(registry, game);
        tabs.sort_by_key(|tab| {
            let (side, pane, index) = self.grid.place(tab.id).unwrap_or((home(tab), 0, usize::MAX));
            (side as usize, pane, index)
        });
        tabs
    }

    /// `game`'s tabs as the panes hold them: one whose cards are all hidden
    /// isn't shown.
    fn grid_tabs(&self, registry: &[CardDef], game: Option<GameId>) -> Vec<GridTab> {
        tabs_of(registry, game)
            .iter()
            .map(|tab| {
                let shown = tab.cards.iter().any(|card| !self.is_hidden(card.id));
                GridTab { id: tab.id, title: tab.title, icon: RailIcon::Button(tab.icon), home: home(tab), shown, least_width: 0.0 }
            })
            .collect()
    }

    /// Picks `tab` in its pane, its column unfolded on a page `page_width`
    /// wide.
    pub fn show_tab(&mut self, registry: &[CardDef], game: Option<GameId>, tab: &'static str, page_width: f32) {
        let tabs = self.grid_tabs(registry, game);
        self.grid.show(&tabs, tab, &GRID, page_width);
    }

    /// Moves `tab` to where it was dropped.
    #[cfg(test)]
    pub(in crate::app) fn move_tab(&mut self, registry: &[CardDef], game: Option<GameId>, tab: &'static str, to: crate::app::ui_kit::pane_grid::TabDrop) {
        let tabs = self.grid_tabs(registry, game);
        self.grid.move_tab(&tabs, tab, to);
    }
}

/// The column `tab` starts in: the left for the Hierarchy, as layers sit
/// beside a canvas.
fn home(tab: &SidebarTab<'_>) -> Side {
    if tab.id == LEFT_CARD.0 { Side::Left } else { Side::Right }
}

fn set_hidden(hidden: &mut HashSet<CardId>, card: CardId, hide: bool) {
    if hide {
        hidden.insert(card);
    } else {
        hidden.remove(&card);
    }
}

/// The cards `game` has as tabs, in the registry's order: each group's
/// together where its first card is, the rest a tab each.
fn tabs_of(registry: &[CardDef], game: Option<GameId>) -> Vec<SidebarTab<'_>> {
    let mut tabs: Vec<SidebarTab<'_>> = Vec::new();
    for card in registry.iter().filter(|card| card.games.admits(game)) {
        let group = TAB_GROUPS.iter().find(|group| group.cards.contains(&card.id));
        let (id, title, icon) = group.map_or((card.id.0, card.title, card.icon), |group| (group.id, group.title, group.icon));
        match tabs.iter_mut().find(|tab| tab.id == id) {
            Some(tab) => tab.cards.push(card),
            None => tabs.push(SidebarTab { id, title, icon, cards: vec![card] }),
        }
    }
    tabs
}

/// A checkbox per card of `tab` that shows or hides it (`hidden` is
/// [`SidebarState::hidden`]): the Windows menu's rows, and a tab's
/// right-click menu.
pub fn card_checkboxes(ui: &mut Ui, tab: &SidebarTab<'_>, hidden: &mut HashSet<CardId>) {
    for card in &tab.cards {
        let mut shown = !hidden.contains(&card.id);
        if ui.baboon_checkbox(&mut shown, card.title).changed() {
            set_hidden(hidden, card.id, !shown);
        }
    }
}

/// A tab's right-click menu: its cards, ticked while shown. From
/// [`SidebarState::every_tab`], so a card unticked here can be ticked
/// again.
fn tab_menu(ui: &mut Ui, every_tab: &[SidebarTab<'_>], id: &'static str, hidden: &mut HashSet<CardId>) {
    if let Some(tab) = every_tab.iter().find(|tab| tab.id == id) {
        menu_heading(ui, tab.title);
        card_checkboxes(ui, tab, hidden);
    }
}

/// A small muted heading over a run of menu rows.
pub fn menu_heading(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(subtle_dark()).small());
}

/// Splits `area` (the page) for `state`, its panes holding `registry`'s
/// cards for `game`.
pub(in crate::app) fn layout(state: &mut SidebarState, area: Rect, registry: &[CardDef], game: Option<GameId>) -> GridLayout {
    let tabs = state.grid_tabs(registry, game);
    state.grid.layout(&GRID, area, &tabs)
}

/// What the sidebar drew: each card's rect, for the tests and the reveal.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SidebarOutput {
    pub cards: Vec<(CardId, Rect)>,
}

/// What a card's own menu asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CardAction {
    Hide,
}

/// The panes of `registry`'s cards (`ui_kit::pane_grid`), a tab per group
/// of them, in `layout`, for `cx`'s tab, whose layout changes are kept.
pub(in crate::app) fn draw_sidebar(ui: &mut Ui, layout: &GridLayout, registry: &[CardDef], cx: &mut CardCx<'_, '_>) -> SidebarOutput {
    let ctx = cx.ctx.clone();
    let (tab_key, game) = (cx.tab_key, cx.game);
    let mut state = with_tab_state::<SidebarState, _>(&ctx, tab_key, |state| state.clone());
    let before = state.clone();
    // A new tab opens on the kind's default layout; one laid out last pass
    // is the layout as picked.
    if let Some(change) = state.layout_pick.start(&ctx, LayoutKind::Level) {
        state.pending_layout = Some(change);
    }
    if state.pending_layout.is_none() {
        let saved = state.saved_layout();
        state.layout_pick.settle(|| saved);
    }
    let pending = with_tab_state::<PendingReveal, _>(&ctx, tab_key, std::mem::take);
    let every_tab = state.every_tab(registry, game);
    let revealed = pending.card.filter(|card| every_tab.iter().any(|tab| tab.cards.iter().any(|held| held.id == *card)));
    if let Some(card) = revealed
        && let Some(tab) = every_tab.iter().find(|tab| tab.cards.iter().any(|held| held.id == card))
    {
        state.set_hidden(card, false);
        state.collapsed.remove(&card);
        state.show_tab(registry, game, tab.id, layout.page_width);
    }
    let grid_tabs = state.grid_tabs(registry, game);
    let mut out = SidebarOutput::default();
    let mut action = None;
    let SidebarState { hidden, collapsed, grid, .. } = &mut state;
    let shown: Vec<SidebarTab<'_>> = every_tab
        .iter()
        .map(|tab| SidebarTab { cards: tab.cards.iter().copied().filter(|card| !hidden.contains(&card.id)).collect(), ..*tab })
        .collect();
    grid.draw(
        ui,
        tab_key,
        &GRID,
        layout,
        &grid_tabs,
        &mut |ui, picked| {
            if let Some(tab) = shown.iter().find(|tab| tab.id == picked.id) {
                draw_tab_content(ui, tab, collapsed, revealed, cx, &mut out, &mut action);
            }
        },
        &mut |ui, id| tab_menu(ui, &every_tab, id, hidden),
    );
    // A card just unhidden or unfolded has its place from the next pass.
    if let Some(card) = revealed
        && !pending.again
        && !out.cards.iter().any(|(drawn, _)| *drawn == card)
    {
        with_tab_state::<PendingReveal, _>(&ctx, tab_key, |pending| *pending = PendingReveal { card: Some(card), again: true });
        ctx.request_repaint();
    }

    if let Some((card, act)) = action {
        apply_action(&mut state, card, act);
    }
    // Laid out from the next pass.
    if let Some(change) = state.pending_layout.take() {
        state.apply_layout(change, registry, game);
        ctx.request_repaint();
    }
    if state != before {
        with_tab_state::<SidebarState, _>(&ctx, tab_key, |kept| *kept = state);
    }
    out
}

/// `tab` filling `ui`: a lone card filling it, or cards stacked.
fn draw_tab_content(
    ui: &mut Ui,
    tab: &SidebarTab<'_>,
    collapsed: &mut HashSet<CardId>,
    revealed: Option<CardId>,
    cx: &mut CardCx<'_, '_>,
    out: &mut SidebarOutput,
    action: &mut Option<(CardId, CardAction)>,
) {
    let &[card] = tab.cards.as_slice() else {
        draw_stacked_cards(ui, tab, collapsed, revealed, cx, out, action);
        return;
    };
    let rect = draw_filled_card(ui, card, revealed == Some(card.id), cx, action);
    out.cards.push((card.id, rect));
}

fn apply_action(state: &mut SidebarState, card: CardId, action: CardAction) {
    match action {
        CardAction::Hide => state.set_hidden(card, true),
    }
}

/// A tab of several cards: each a box that folds, one under another, the
/// whole scrolling.
fn draw_stacked_cards(
    ui: &mut Ui,
    tab: &SidebarTab<'_>,
    collapsed: &mut HashSet<CardId>,
    revealed: Option<CardId>,
    cx: &mut CardCx<'_, '_>,
    out: &mut SidebarOutput,
    action: &mut Option<(CardId, CardAction)>,
) {
    crate::app::ScrollArea::vertical()
        .id_salt(("scenario_tab_scroll", cx.tab_key.to_owned(), tab.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { right: CARD_GUTTER, ..Default::default() }).show(ui, |ui| {
                // A card leaves 8 points above it for what came before;
                // the first has nothing before it.
                ui.add_space(-(8.0 - ui.spacing().item_spacing.y).max(0.0));
                for card in &tab.cards {
                    let reveal_now = revealed == Some(card.id);
                    cx.revealed = reveal_now;
                    let salt = ("scenario_sidebar_card", cx.tab_key.to_owned(), card.id.0);
                    let was_open = !collapsed.contains(&card.id);
                    let scope = ui.scope(|ui| {
                        draw_foundation_box_opened(ui, card.title, salt, Some(was_open), |ui, part| match part {
                            BoxPart::Trailing => {
                                card_menu(ui, card, action);
                                if let Some(header) = card.header {
                                    header(ui, cx);
                                }
                            }
                            BoxPart::Controls => {}
                            BoxPart::Body => draw_card_body(ui, card, cx),
                        })
                    });
                    cx.revealed = false;
                    if scope.inner {
                        collapsed.remove(&card.id);
                    } else {
                        collapsed.insert(card.id);
                    }
                    out.cards.push((card.id, scope.response.rect));
                    if reveal_now {
                        ui.scroll_to_rect(scope.response.rect, Some(egui::Align::TOP));
                    }
                }
            });
        });
}

/// One card, always open, filling the rest of `ui`'s height: its body
/// scrolls inside it. Where it was drawn.
fn draw_filled_card(
    ui: &mut Ui,
    card: &CardDef,
    revealed: bool,
    cx: &mut CardCx<'_, '_>,
    action: &mut Option<(CardId, CardAction)>,
) -> Rect {
    cx.revealed = revealed;
    let bottom = ui.max_rect().bottom();
    // Flush with the pane's top: the card leaves a gap above itself for
    // the card before it.
    ui.add_space(-(8.0 - ui.spacing().item_spacing.y).max(0.0));
    let salt = ("scenario_sidebar_card", cx.tab_key.to_owned(), card.id.0);
    let scope = ui.scope(|ui| {
        draw_foundation_card(ui, card.title, salt, |ui, part| match part {
            BoxPart::Trailing => {
                // Right to left: the card's own menu at the far right.
                card_menu(ui, card, action);
                if let Some(header) = card.header {
                    header(ui, cx);
                }
            }
            BoxPart::Controls => {}
            // The left pane's card lays out its own scrolling, to fill
            // the pane: it gets the height left.
            BoxPart::Body if card.id == LEFT_CARD => {
                let height = (bottom - ui.cursor().top() - 8.0).max(40.0);
                let width = ui.available_width();
                ui.allocate_ui(egui::vec2(width, height), |ui| {
                    ui.set_min_height(height);
                    draw_card_body(ui, card, cx);
                });
            }
            BoxPart::Body => {
                let height = (bottom - ui.cursor().top() - 8.0).max(40.0);
                crate::app::ScrollArea::vertical()
                    .id_salt(("scenario_card_body", cx.tab_key.to_owned(), card.id.0))
                    .auto_shrink([false, false])
                    .max_height(height)
                    .min_scrolled_height(height)
                    .show(ui, |ui| {
                        if revealed {
                            ui.scroll_to_cursor(Some(egui::Align::TOP));
                        }
                        draw_card_body(ui, card, cx);
                    });
            }
        });
    });
    cx.revealed = false;
    scope.response.rect
}

fn draw_card_body(ui: &mut Ui, card: &CardDef, cx: &mut CardCx<'_, '_>) {
    if card.needs_level && cx.loaded.is_none() {
        let text = match &cx.view.error {
            Some(_) => "The level did not load.",
            None => "Waiting for the level…",
        };
        ui.label(egui::RichText::new(text).color(subtle_dark()));
        return;
    }
    (card.body)(ui, cx);
}

/// The menu at the right of every card's header: hide it.
fn card_menu(ui: &mut Ui, card: &CardDef, action: &mut Option<(CardId, CardAction)>) {
    icon_menu_button(ui, ButtonIcon::Other, "Card", |ui| {
        if ui.button("Hide card").on_hover_text("View shows it again.").clicked() {
            *action = Some((card.id, CardAction::Hide));
            close_menu(ui);
        }
    });
}

#[cfg(test)]
mod tests;
