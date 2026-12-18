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
//! - **Two panes.** Each tab sits in the left pane or the right sidebar;
//!   a pane of several tabs has a tab strip, a pane of one shows it bare.
//!   A tab drags (by its strip button, or a bare pane's header) to another
//!   place in its strip, onto the other pane, or to an edge of the view with
//!   no pane, which makes one; a pane left with no tabs goes
//!   ([`SidebarState::move_tab`], [`drop_target`]).
//! - **What a card draws from** is a [`CardCx`]: the tab's key, game,
//!   document, loaded level, level view, field-edit context, and per-tab
//!   state of the card's own type ([`CardCx::tab_state`]).
//! - **The layout is the tab's** ([`SidebarState`], in egui memory by the
//!   tab's key): which tab shows, which cards the View menu hides, the tabs'
//!   order, the panes' widths, and whether the sidebar is folded to its tab
//!   strip.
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
pub use super::toolbar::{ToolMode, ToolbarMenu};
pub use self::log::LogLevel;
use crate::app::editor::FieldEditContext;
use crate::app::editor::fields::{BoxPart, draw_foundation_box_opened, draw_foundation_card};
use blam_render::main::main_game::LoadedLevel;
use crate::app::ui_kit::button_icons::{ButtonIcon, close_menu, icon_menu_button, menu_config};
use crate::app::ui_kit::dock::{
    RailIcon, RailTab, SidebarLimits, SidebarSplit, TAB_RAIL_WIDTH, draw_sidebar_resize_handle, draw_tab_rail,
    split_left_sidebar, split_tabbed_sidebar, tab_rail_tab_rect,
};
use crate::app::ui_kit::CheckboxUi as _;
use crate::app::ui_kit::style::subtle_dark;

/// The sidebar's width when the tab first shows.
pub const DEFAULT_WIDTH: f32 = 320.0;
/// How wide the sidebar is dragged, and what it leaves the view.
pub const LIMITS: SidebarLimits = SidebarLimits { min: 260.0, max: 640.0, min_main: 320.0, gap: 8.0 };
/// The left pane's card: Hierarchy, as layers sit beside a canvas.
pub const LEFT_CARD: CardId = CardId::HIERARCHY;
/// The left pane's width when the tab first shows.
pub const LEFT_DEFAULT_WIDTH: f32 = 280.0;
/// How wide the left pane is dragged, and what it leaves the view and the
/// sidebar.
pub const LEFT_LIMITS: SidebarLimits = SidebarLimits { min: 200.0, max: 480.0, min_main: 640.0, gap: 8.0 };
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
    TabGroup { id: "ai", title: "AI", icon: ButtonIcon::NavigationPane, cards: &[ov::CARD_AI, ov::CARD_AI_OBJECTIVES] },
];

/// Which of the page's two panes a tab is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left = 0,
    Right = 1,
}

/// How far into the view, from an edge with no pane, a dragged tab is
/// dropped to make a pane there.
pub const NEW_PANE_ZONE: f32 = 96.0;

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
/// The room between the sidebar's border and its cards, as the Model Setup
/// sidebar's.
const PANEL_PADDING: i8 = 8;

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

/// A card [`reveal`] asked for, until the sidebar draws next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PendingReveal(Option<CardId>);

/// Show and scroll to `card` in `tab_key`'s sidebar next pass (picking its
/// tab, and unfolding the sidebar): for keyboard bindings and menu items
/// outside a card.
pub fn reveal(ctx: &egui::Context, tab_key: &str, card: CardId) {
    with_tab_state::<PendingReveal, _>(ctx, tab_key, |pending| pending.0 = Some(card));
    ctx.request_repaint();
}

/// The tab's sidebar layout.
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarState {
    /// Cards the View menu hides.
    pub hidden: HashSet<CardId>,
    pub width: f32,
    /// The left pane's width.
    pub left_width: f32,
    /// Folded to its tab strip: `None` by the page's width
    /// ([`AUTO_RAIL_BELOW`]).
    pub rail: Option<bool>,
    /// The tab shown ([`SidebarTab::id`]): `None` for the first.
    pub tab: Option<&'static str>,
    /// The tab the left pane shows, while it has several.
    pub left_tab: Option<&'static str>,
    /// The left pane folded to its tab strip, while it has several tabs.
    pub left_folded: bool,
    /// Where the user dragged the tabs: each side's in order. A tab not
    /// named takes its own side ([`Side::Left`] for the Hierarchy), after
    /// the named ones.
    pub placement: Vec<(&'static str, Side)>,
    /// Cards folded in a tab of several.
    pub collapsed: HashSet<CardId>,
}

impl Default for SidebarState {
    fn default() -> Self {
        SidebarState {
            hidden: HashSet::new(),
            width: DEFAULT_WIDTH,
            left_width: LEFT_DEFAULT_WIDTH,
            rail: None,
            tab: None,
            left_tab: None,
            left_folded: false,
            placement: Vec::new(),
            collapsed: HashSet::new(),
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

    /// Whether the sidebar is folded to its tabs on a page `page_width` wide.
    pub fn rail_on(&self, page_width: f32) -> bool {
        self.rail.unwrap_or(page_width < AUTO_RAIL_BELOW)
    }

    /// The side `tab` is on.
    pub fn side_of(&self, tab: &str) -> Side {
        match self.placement.iter().find(|(id, _)| *id == tab) {
            Some((_, side)) => *side,
            None if tab == LEFT_CARD.0 => Side::Left,
            None => Side::Right,
        }
    }

    /// The cards `game` has, in the registry's order, hidden ones included.
    pub fn arranged<'r>(&self, registry: &'r [CardDef], game: Option<GameId>) -> Vec<&'r CardDef> {
        registry.iter().filter(|card| card.games.admits(game)).collect()
    }

    /// The cards the sidebar shows for `game`, in the tab's order.
    pub fn shown<'r>(&self, registry: &'r [CardDef], game: Option<GameId>) -> Vec<&'r CardDef> {
        let mut cards = self.arranged(registry, game);
        cards.retain(|card| !self.is_hidden(card.id));
        cards
    }

    /// The right sidebar's tabs.
    #[cfg(test)]
    pub fn tabs<'r>(&self, registry: &'r [CardDef], game: Option<GameId>) -> Vec<SidebarTab<'r>> {
        let [_, right] = self.sides(registry, game);
        right
    }

    /// Each side's tabs, `[left, right]`, in the order the user dragged
    /// them to, the rest in the cards' order.
    pub fn sides<'r>(&self, registry: &'r [CardDef], game: Option<GameId>) -> [Vec<SidebarTab<'r>>; 2] {
        let mut sides: [Vec<SidebarTab<'r>>; 2] = [Vec::new(), Vec::new()];
        for tab in self.all_tabs(registry, game) {
            sides[self.side_of(tab.id) as usize].push(tab);
        }
        for side in &mut sides {
            side.sort_by_key(|tab| self.placement.iter().position(|(id, _)| *id == tab.id).unwrap_or(usize::MAX));
        }
        sides
    }

    /// Every tab, each group's cards together where its first card is.
    fn all_tabs<'r>(&self, registry: &'r [CardDef], game: Option<GameId>) -> Vec<SidebarTab<'r>> {
        tabs_of(self.shown(registry, game))
    }

    /// Every tab with every card `game` has, hidden ones included, in the
    /// panes' order (the left pane's, then the right's): what the Windows
    /// menu and a tab's right-click menu list.
    pub fn every_tab<'r>(&self, registry: &'r [CardDef], game: Option<GameId>) -> Vec<SidebarTab<'r>> {
        let mut tabs = tabs_of(self.arranged(registry, game));
        tabs.sort_by_key(|tab| (self.side_of(tab.id) as usize, self.placement.iter().position(|(id, _)| *id == tab.id).unwrap_or(usize::MAX)));
        tabs
    }

    /// The tab shown among the right sidebar's `tabs`: the one picked, or
    /// the first.
    pub fn current<'t, 'r>(&self, tabs: &'t [SidebarTab<'r>]) -> Option<&'t SidebarTab<'r>> {
        self.current_on(Side::Right, tabs)
    }

    /// The tab shown among `side`'s `tabs`.
    pub fn current_on<'t, 'r>(&self, side: Side, tabs: &'t [SidebarTab<'r>]) -> Option<&'t SidebarTab<'r>> {
        let picked = match side {
            Side::Left => self.left_tab,
            Side::Right => self.tab,
        };
        tabs.iter().find(|tab| Some(tab.id) == picked).or_else(|| tabs.first())
    }

    /// Moves `tab` to `side`, before the tab now `index`th there (its
    /// end past the last), and shows it there.
    pub fn move_tab(&mut self, registry: &[CardDef], game: Option<GameId>, tab: &'static str, side: Side, mut index: usize) {
        let [left, right] = self.sides(registry, game);
        let mut lists: [Vec<&'static str>; 2] = [left.iter().map(|tab| tab.id).collect(), right.iter().map(|tab| tab.id).collect()];
        for (at, list) in lists.iter_mut().enumerate() {
            if let Some(i) = list.iter().position(|id| *id == tab) {
                list.remove(i);
                if at == side as usize && i < index {
                    index -= 1;
                }
            }
        }
        let list = &mut lists[side as usize];
        list.insert(index.min(list.len()), tab);
        let mut placement: Vec<(&'static str, Side)> = lists[0]
            .iter()
            .map(|id| (*id, Side::Left))
            .chain(lists[1].iter().map(|id| (*id, Side::Right)))
            .collect();
        // Tabs this game doesn't have keep where they were put.
        for kept in &self.placement {
            if !placement.iter().any(|(id, _)| *id == kept.0) {
                placement.push(*kept);
            }
        }
        self.placement = placement;
        match side {
            Side::Left => {
                self.left_tab = Some(tab);
                self.left_folded = false;
            }
            Side::Right => self.tab = Some(tab),
        }
    }
}

fn set_hidden(hidden: &mut HashSet<CardId>, card: CardId, hide: bool) {
    if hide {
        hidden.insert(card);
    } else {
        hidden.remove(&card);
    }
}

/// `cards` as tabs: each group's together where its first card is, the
/// rest a tab each.
fn tabs_of(cards: Vec<&CardDef>) -> Vec<SidebarTab<'_>> {
    let mut tabs: Vec<SidebarTab<'_>> = Vec::new();
    for card in cards {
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

/// Where the left pane, the view's column and the sidebar go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarLayout {
    /// The view's column: the toolbar, the level view and its status strip.
    pub main: Rect,
    pub handle: Rect,
    /// The sidebar, or only its tab strip while folded.
    pub side: Rect,
    /// Folded to its tab strip.
    pub rail: bool,
    pub page_width: f32,
    /// The left pane and its handle, while it shows.
    pub left: Option<(Rect, Rect)>,
    /// The left pane has a tab strip: it holds several tabs.
    pub left_rail: bool,
    /// The left pane is folded to its tab strip.
    pub left_folded: bool,
    /// The right sidebar shows: a tab is there.
    pub right: bool,
}

/// Splits `area` (the page) for the tab's `state`.
pub fn layout(state: &SidebarState, area: Rect) -> SidebarLayout {
    layout_for(state, area, REGISTRY, None)
}

/// Splits `area` for `state`, its panes holding `registry`'s cards for
/// `game`.
pub fn layout_for(state: &SidebarState, area: Rect, registry: &[CardDef], game: Option<GameId>) -> SidebarLayout {
    let page_width = area.width();
    let [left_tabs, right_tabs] = state.sides(registry, game);
    let left_rail = left_tabs.len() > 1;
    let left_folded = left_rail && state.left_folded;
    let (left, rest) = if left_tabs.is_empty() {
        (None, area)
    } else {
        let split = if left_folded {
            split_left_sidebar(area, TAB_RAIL_WIDTH, SidebarLimits { min: TAB_RAIL_WIDTH, max: TAB_RAIL_WIDTH, ..LEFT_LIMITS })
        } else {
            split_left_sidebar(area, state.left_width, LEFT_LIMITS)
        };
        (Some((split.sidebar, split.handle)), split.main)
    };
    let rail = state.rail_on(page_width);
    let right = !right_tabs.is_empty();
    let (main, handle, side) = if right {
        let split = split_tabbed_sidebar(rest, state.width, LIMITS, rail);
        (split.main, split.handle, split.sidebar)
    } else {
        let edge = Rect::from_min_max(egui::pos2(rest.right(), rest.top()), rest.max);
        (rest, edge, edge)
    };
    SidebarLayout { main, handle, side, rail, page_width, left, left_rail, left_folded, right }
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

/// The left pane and the right sidebar, each a tab per group of
/// `registry`'s cards (a pane of one tab shows it with no tab strip), in
/// `layout`, for `cx`'s tab. A tab drags to another place in its strip, to
/// the other pane, or to an edge of the view with no pane to make one
/// there. The tab's layout changes are kept.
pub fn draw_sidebar(ui: &mut Ui, layout: &SidebarLayout, registry: &[CardDef], cx: &mut CardCx<'_, '_>) -> SidebarOutput {
    let ctx = cx.ctx.clone();
    let mut state = with_tab_state::<SidebarState, _>(&ctx, cx.tab_key, |state| state.clone());
    let before = state.clone();
    let revealed = with_tab_state::<PendingReveal, _>(&ctx, cx.tab_key, |pending| pending.0.take());
    if let Some(card) = revealed {
        state.set_hidden(card, false);
        state.collapsed.remove(&card);
        let sides = state.sides(registry, cx.game);
        let found = [Side::Left, Side::Right].into_iter().find_map(|side| {
            sides[side as usize].iter().find(|tab| tab.cards.iter().any(|shown| shown.id == card)).map(|tab| (side, tab.id))
        });
        match found {
            Some((Side::Left, id)) => {
                state.left_tab = Some(id);
                state.left_folded = false;
            }
            Some((Side::Right, id)) => {
                state.tab = Some(id);
                if layout.rail {
                    state.rail = Some(false);
                }
            }
            None => {}
        }
    }
    let [left_tabs, right_tabs] = state.sides(registry, cx.game);
    let every_tab = state.every_tab(registry, cx.game);
    let mut out = SidebarOutput::default();
    let mut action = None;
    // Where each tab's drag starts: a tab in a strip, or the header of a
    // pane's only tab.
    let mut handles: Vec<(&'static str, Rect)> = Vec::new();

    // The left pane.
    if let Some((pane, handle)) = layout.left {
        if !layout.left_folded {
            let split = SidebarSplit { main: layout.main, handle, sidebar: pane };
            draw_sidebar_resize_handle(ui, &split, layout.page_width, &mut state.left_width, LEFT_LIMITS, "scenario_left_resize");
        }
        if layout.left_rail {
            let mut current = state.current_on(Side::Left, &left_tabs).map_or("", |tab| tab.id);
            let mut folded = layout.left_folded;
            let content = draw_tab_rail(ui, pane, &format!("scenario_left_rail_{}", cx.tab_key), &rail_tabs(&left_tabs), &mut current, &mut folded);
            state.left_folded = folded;
            if left_tabs.iter().any(|tab| tab.id == current) {
                state.left_tab = Some(current);
            }
            handles.extend(left_tabs.iter().enumerate().map(|(i, tab)| (tab.id, tab_rail_tab_rect(pane, i))));
            if let Some(content) = content {
                let tab = left_tabs.iter().find(|tab| tab.id == current);
                draw_tab_content(ui, padded(content), ("scenario_left_pane", cx.tab_key), tab, &mut state.collapsed, revealed, cx, &mut out, &mut action);
            }
        } else if let Some(tab) = left_tabs.first() {
            // One tab: it fills the pane, its header the drag's handle.
            let drawn = draw_tab_content(ui, pane, ("scenario_left_pane", cx.tab_key), Some(tab), &mut state.collapsed, revealed, cx, &mut out, &mut action);
            if let Some(card) = drawn {
                handles.push((tab.id, header_handle(card)));
            }
        }
    }

    // The right sidebar.
    if layout.right {
        let mut current = state.current(&right_tabs).map_or("", |tab| tab.id);
        let mut folded = layout.rail;
        if !folded {
            let split = SidebarSplit { main: layout.main, handle: layout.handle, sidebar: layout.side };
            draw_sidebar_resize_handle(ui, &split, layout.page_width, &mut state.width, LIMITS, "scenario_sidebar_resize");
        }
        let content = draw_tab_rail(ui, layout.side, &format!("scenario_rail_{}", cx.tab_key), &rail_tabs(&right_tabs), &mut current, &mut folded);
        if folded != layout.rail {
            state.rail = Some(folded);
        }
        if right_tabs.iter().any(|tab| tab.id == current) && state.current(&right_tabs).map(|tab| tab.id) != Some(current) {
            state.tab = Some(current);
        }
        handles.extend(right_tabs.iter().enumerate().map(|(i, tab)| (tab.id, tab_rail_tab_rect(layout.side, i))));
        if let Some(content) = content {
            let tab = right_tabs.iter().find(|tab| tab.id == current);
            draw_tab_content(ui, padded(content), ("scenario_sidebar", cx.tab_key), tab, &mut state.collapsed, revealed, cx, &mut out, &mut action);
        }
    }

    // Dragging a tab somewhere else, or right-clicking it for its menu.
    let counts = [left_tabs.len(), right_tabs.len()];
    let icons: Vec<(&'static str, ButtonIcon)> = left_tabs.iter().chain(&right_tabs).map(|tab| (tab.id, tab.icon)).collect();
    let menu = &mut |ui: &mut Ui, id| tab_menu(ui, &every_tab, id, &mut state.hidden);
    if let Some((tab, side, index)) = drag_tabs(ui, cx.tab_key, layout, counts, &handles, &icons, menu) {
        state.move_tab(registry, cx.game, tab, side, index);
    }

    if let Some((card, act)) = action {
        apply_action(&mut state, card, act);
    }
    if state != before {
        with_tab_state::<SidebarState, _>(&ctx, cx.tab_key, |kept| *kept = state);
    }
    out
}

/// The tab strip's buttons for `tabs`.
fn rail_tabs(tabs: &[SidebarTab<'_>]) -> Vec<RailTab<&'static str>> {
    tabs.iter().map(|tab| RailTab { tab: tab.id, icon: RailIcon::Button(tab.icon), name: tab.title }).collect()
}

/// A tab's content inside a tabbed pane's border.
fn padded(content: Rect) -> Rect {
    let padding = f32::from(PANEL_PADDING);
    Rect::from_min_max(content.min + egui::vec2(padding, padding), content.max - egui::vec2(padding, padding))
}

/// Where a pane's only card is dragged by: its header's title, left of
/// the header's own controls.
fn header_handle(card: Rect) -> Rect {
    Rect::from_min_max(card.min, egui::pos2(card.center().x, card.top() + 36.0))
}

/// `tab` in `rect`: a lone card filling it, cards stacked, or a note when
/// every card is hidden. The lone card's rect.
#[allow(clippy::too_many_arguments)]
fn draw_tab_content(
    ui: &mut Ui,
    rect: Rect,
    salt: (&str, &str),
    tab: Option<&SidebarTab<'_>>,
    collapsed: &mut HashSet<CardId>,
    revealed: Option<CardId>,
    cx: &mut CardCx<'_, '_>,
    out: &mut SidebarOutput,
    action: &mut Option<(CardId, CardAction)>,
) -> Option<Rect> {
    let mut drawn = None;
    in_pane(ui, rect, salt, |ui| match tab {
        // A tab of one card: it fills the tab.
        Some(SidebarTab { cards, .. }) if cards.len() == 1 => {
            let card = cards[0];
            let rect = draw_filled_card(ui, card, revealed == Some(card.id), cx, action);
            out.cards.push((card.id, rect));
            drawn = Some(rect);
        }
        Some(tab) => draw_stacked_cards(ui, tab, collapsed, revealed, cx, out, action),
        None => {
            ui.label(egui::RichText::new("Every card is hidden: View > Reset layout shows them again.").color(subtle_dark()));
        }
    });
    drawn
}

/// Where a tab dropped at `at` goes: a side and the place in its strip,
/// for panes holding `counts` (`[left, right]`) tabs in `layout`.
pub fn drop_target(layout: &SidebarLayout, counts: [usize; 2], at: egui::Pos2) -> Option<(Side, usize)> {
    // Before the first tab whose middle is below the pointer.
    let place = |pane: Rect, count: usize| (0..count).find(|&i| tab_rail_tab_rect(pane, i).center().y > at.y).unwrap_or(count);
    if layout.right && layout.side.contains(at) {
        return Some((Side::Right, place(layout.side, counts[1])));
    }
    if let Some((pane, _)) = layout.left
        && pane.contains(at)
    {
        return Some((Side::Left, if layout.left_rail { place(pane, counts[0]) } else { counts[0] }));
    }
    if !layout.main.contains(at) {
        return None;
    }
    if layout.left.is_none() && at.x < layout.main.left() + NEW_PANE_ZONE {
        return Some((Side::Left, 0));
    }
    if !layout.right && at.x > layout.main.right() - NEW_PANE_ZONE {
        return Some((Side::Right, 0));
    }
    None
}

/// The tab being dragged, by the page's tab.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct TabDrag(Option<&'static str>);

/// Lets each tab's `handles` drag it: while one drags, where it would go
/// shows, and a drop there is returned.
fn drag_tabs(
    ui: &mut Ui,
    tab_key: &str,
    layout: &SidebarLayout,
    counts: [usize; 2],
    handles: &[(&'static str, Rect)],
    icons: &[(&'static str, ButtonIcon)],
    menu: &mut dyn FnMut(&mut Ui, &'static str),
) -> Option<(&'static str, Side, usize)> {
    let mut dropped = None;
    let mut dragging = with_tab_state::<TabDrag, _>(ui.ctx(), tab_key, |drag| drag.0);
    for (tab, rect) in handles {
        // Drag only, by the primary button: a click drops the tab where it
        // is, which picks it. Being on top, the handle hides the tab's own
        // button from clicks, so it opens the tab's right-click menu too.
        let response = ui.interact(*rect, ui.scope_id().with(("scenario_tab_drag", tab_key, *tab)), egui::Sense::drag());
        if response.drag_started_by(egui::PointerButton::Primary) {
            dragging = Some(tab);
        }
        let right_clicked = response.hovered() && ui.input(|input| input.pointer.button_clicked(egui::PointerButton::Secondary));
        egui::Popup::menu(&response)
            .open_memory(right_clicked.then_some(egui::SetOpenCommand::Bool(true)))
            .at_pointer_fixed()
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .style(menu_config().style)
            .show(|ui| menu(ui, tab));
        if response.drag_stopped() && dragging == Some(tab) {
            if let Some(at) = response.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos()) {
                dropped = drop_target(layout, counts, at).map(|(side, index)| (*tab, side, index));
            }
            dragging = None;
        }
    }
    if dragging.is_some() && !ui.input(|input| input.pointer.any_down()) {
        dragging = None;
    }
    with_tab_state::<TabDrag, _>(ui.ctx(), tab_key, |drag| drag.0 = dragging);
    let (Some(tab), Some(at)) = (dragging, ui.ctx().pointer_latest_pos()) else {
        return dropped;
    };
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    // Where it would go, on top of everything.
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, ui.scope_id().with(("scenario_tab_drop", tab_key))));
    let accent = ui.visuals().selection.stroke.color;
    let wash = ui.visuals().selection.bg_fill.gamma_multiply(0.35);
    match drop_target(layout, counts, at) {
        Some((side, index)) => {
            let pane = match side {
                Side::Left => layout.left.map(|(pane, _)| pane),
                Side::Right => layout.right.then_some(layout.side),
            };
            match pane {
                // An existing pane: lit, with a line where the tab goes in
                // its strip.
                Some(pane) => {
                    painter.rect_stroke(pane.shrink(1.0), 5.0, egui::Stroke::new(2.0, accent), egui::StrokeKind::Inside);
                    let strip = match side {
                        Side::Left => layout.left_rail,
                        Side::Right => true,
                    };
                    if strip {
                        let slot = tab_rail_tab_rect(pane, index);
                        let y = slot.top() - 2.0;
                        painter.hline(slot.left()..=slot.right() - 2.0, y, egui::Stroke::new(2.0, accent));
                    }
                }
                // A new pane at the view's edge.
                None => {
                    let zone = match side {
                        Side::Left => Rect::from_min_max(layout.main.min, egui::pos2(layout.main.left() + NEW_PANE_ZONE, layout.main.bottom())),
                        Side::Right => Rect::from_min_max(egui::pos2(layout.main.right() - NEW_PANE_ZONE, layout.main.top()), layout.main.max),
                    };
                    painter.rect_filled(zone, 5.0, wash);
                    painter.rect_stroke(zone.shrink(1.0), 5.0, egui::Stroke::new(2.0, accent), egui::StrokeKind::Inside);
                }
            }
        }
        // Nowhere: dropping leaves it where it was.
        None => {
            // The view's edges with no pane, to show where a new one can go.
            if layout.left.is_none() {
                let zone = Rect::from_min_max(layout.main.min, egui::pos2(layout.main.left() + NEW_PANE_ZONE, layout.main.bottom()));
                painter.rect_stroke(zone.shrink(1.0), 5.0, egui::Stroke::new(1.0, accent), egui::StrokeKind::Inside);
            }
            if !layout.right {
                let zone = Rect::from_min_max(egui::pos2(layout.main.right() - NEW_PANE_ZONE, layout.main.top()), layout.main.max);
                painter.rect_stroke(zone.shrink(1.0), 5.0, egui::Stroke::new(1.0, accent), egui::StrokeKind::Inside);
            }
        }
    }
    // The tab's icon, under the pointer.
    if let Some((_, icon)) = icons.iter().find(|(id, _)| *id == tab) {
        let ghost = Rect::from_center_size(at + egui::vec2(14.0, 14.0), egui::vec2(28.0, 28.0));
        painter.rect_filled(ghost, 5.0, crate::app::ui_kit::style::foundation_section_bar());
        painter.rect_stroke(ghost, 5.0, egui::Stroke::new(1.0, accent), egui::StrokeKind::Inside);
        let glyph = Rect::from_center_size(ghost.center(), egui::Vec2::splat(16.0));
        let child = ui.new_child(egui::UiBuilder::new().layer_id(painter.layer_id()).max_rect(glyph));
        crate::app::ui_kit::paint_button_icon_at(&child, *icon, glyph, crate::app::ui_kit::text_dark());
    }
    ui.ctx().request_repaint();
    dropped
}

/// Draws `contents` inside `rect`, which the page has laid out.
fn in_pane(ui: &mut Ui, rect: Rect, salt: impl std::hash::Hash + std::fmt::Debug, contents: impl FnOnce(&mut Ui)) {
    let mut child = ui.new_child(
        egui::UiBuilder::new().id_salt(salt).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)),
    );
    contents(&mut child);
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
    let gutter = f32::from(PANEL_PADDING);
    crate::app::ScrollArea::vertical()
        .id_salt(("scenario_tab_scroll", cx.tab_key.to_owned(), tab.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE.inner_margin(egui::Margin { right: gutter as i8, ..Default::default() }).show(ui, |ui| {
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
