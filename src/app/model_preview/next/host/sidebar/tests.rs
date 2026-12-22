//! The card framework, headless: a tab per card and per scenario tab,
//! cards a game lacks are absent, the left pane, folding to the tab strip,
//! the order and hide actions, and the game sets.

use super::*;
use crate::app::ui_kit::dock::TAB_RAIL_WIDTH;
use crate::app::ui_kit::pane_grid::TabDrop;

fn alpha_body(ui: &mut Ui, _cx: &mut CardCx<'_, '_>) {
    ui.label("alpha body");
}

fn beta_body(ui: &mut Ui, _cx: &mut CardCx<'_, '_>) {
    ui.label("beta body");
}

fn halo4_body(ui: &mut Ui, _cx: &mut CardCx<'_, '_>) {
    ui.label("halo 4 body");
}

const ALPHA: CardDef = CardDef {
    id: CardId("alpha"),
    title: "Alpha",
    icon: ButtonIcon::Home,
    games: GameSet::ALL,
    needs_level: false,
    header: None,
    body: alpha_body,
    menu: None,
};

const BETA: CardDef = CardDef {
    id: CardId("beta"),
    title: "Beta",
    icon: ButtonIcon::View,
    games: GameSet::ALL,
    needs_level: false,
    header: None,
    body: beta_body,
    menu: None,
};

/// A card only Halo 4's Sapien (and H2AMP's, which is Halo 4's) has.
const HALO4_ONLY: CardDef = CardDef {
    id: CardId("halo4-only"),
    title: "Halo 4 only",
    icon: ButtonIcon::Tag,
    games: GameSet::H4,
    needs_level: false,
    header: None,
    body: halo4_body,
    menu: None,
};

/// A card that waits for the level.
const WAITS: CardDef = CardDef {
    id: CardId("waits"),
    title: "Waits",
    icon: ButtonIcon::Recent,
    games: GameSet::ALL,
    needs_level: true,
    header: None,
    body: beta_body,
    menu: None,
};

fn left_body(ui: &mut Ui, _cx: &mut CardCx<'_, '_>) {
    ui.label("left body");
}

/// A stand-in for the Hierarchy: the left pane's card.
const LEFT: CardDef = CardDef {
    id: CardId::HIERARCHY,
    title: "Left",
    icon: ButtonIcon::Group,
    games: GameSet::ALL,
    needs_level: false,
    header: None,
    body: left_body,
    menu: None,
};

const REGISTRY_UNDER_TEST: &[CardDef] = &[ALPHA, BETA, HALO4_ONLY];

fn scenario() -> TagFile {
    TagFile::new(crate::core::bundled::locate_definitions_root().join("halo3_mcc").join("scenario.json")).unwrap()
}

/// A headless sidebar for one tab, its clock and its document.
struct Harness {
    ctx: egui::Context,
    time: f64,
    tag: TagFile,
}

impl Harness {
    fn new() -> Self {
        Harness { ctx: egui::Context::default(), time: 0.0, tag: scenario() }
    }

    /// One pass of `key`'s sidebar of `registry` for `game` on a page
    /// `width` wide, with `events`.
    fn frame(
        &mut self,
        key: &str,
        game: Option<GameId>,
        registry: &[CardDef],
        width: f32,
        events: Vec<egui::Event>,
    ) -> (egui::FullOutput, SidebarOutput, GridLayout) {
        self.time += 1.0 / 60.0;
        let mut out = SidebarOutput::default();
        let mut layout_out = None;
        let mut view = LevelViewInner::default();
        let mut requests = PanelRequests::default();
        let tag = &self.tag;
        let output = crate::app::run_ui_test(
            &self.ctx,
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 700.0))),
                time: Some(self.time),
                focused: true,
                events,
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let page = ui.max_rect();
                    let layout = with_tab_state::<SidebarState, _>(ui.ctx(), key, |state| layout(state, page, registry, game));
                    let mut cx = CardCx {
                        ctx: ui.ctx().clone(),
                        tab_key: key,
                        game,
                        tag,
                        loaded: None,
                        view: &mut view,
                        edit: None,
                        revealed: false,
                        requests: &mut requests,
                    };
                    out = draw_sidebar(ui, &layout, registry, &mut cx);
                    layout_out = Some(layout);
                });
            },
        );
        (output, out, layout_out.expect("the sidebar drew"))
    }

    /// A drag with the left button from `from` to `to`, a step a pass.
    fn drag(&mut self, key: &str, game: Option<GameId>, registry: &[CardDef], width: f32, from: egui::Pos2, to: egui::Pos2) {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(key, game, registry, width, vec![egui::Event::PointerMoved(from)]);
        self.frame(key, game, registry, width, vec![button(from, true)]);
        for step in 1..=10 {
            let at = from.lerp(to, step as f32 / 10.0);
            self.frame(key, game, registry, width, vec![egui::Event::PointerMoved(at)]);
        }
        self.frame(key, game, registry, width, vec![button(to, false)]);
        self.frame(key, game, registry, width, Vec::new());
    }

    /// A left click at `at`: moved, pressed and released over three passes.
    fn click(&mut self, key: &str, game: Option<GameId>, registry: &[CardDef], width: f32, at: egui::Pos2) {
        self.frame(key, game, registry, width, vec![egui::Event::PointerMoved(at)]);
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(key, game, registry, width, vec![press(true)]);
        self.frame(key, game, registry, width, vec![press(false)]);
    }

    /// Passes enough for a collapse's animation and an area's first sizing
    /// pass to finish.
    fn settle(&mut self, key: &str, game: Option<GameId>, registry: &[CardDef], width: f32) -> egui::FullOutput {
        for _ in 0..30 {
            self.frame(key, game, registry, width, Vec::new());
        }
        self.frame(key, game, registry, width, Vec::new()).0
    }

    fn state(&self, key: &str) -> SidebarState {
        with_tab_state::<SidebarState, _>(&self.ctx, key, |state| state.clone())
    }
}

/// The right column, and the left.
fn right(layout: &GridLayout) -> &crate::app::ui_kit::pane_grid::ColumnLayout {
    layout.column(Side::Right).expect("a right column")
}

fn left(layout: &GridLayout) -> &crate::app::ui_kit::pane_grid::ColumnLayout {
    layout.column(Side::Left).expect("a left column")
}

/// Into the first pane of `side`, before its `index`th tab.
fn into(side: Side, index: usize) -> TabDrop {
    TabDrop::Into { side, pane: 0, index }
}

fn painted(output: &egui::FullOutput, text: &str) -> bool {
    crate::app::painted_texts(output).iter().any(|(painted, _)| painted == text)
}

const WIDE: f32 = 1400.0;
const NARROW: f32 = 800.0;
const H3: Option<GameId> = Some(GameId::Halo3);

#[test]
fn one_tab_shows_at_a_time_and_each_scenario_tab_keeps_its_own() {
    let mut h = Harness::new();
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, WIDE);
    assert!(painted(&output, "alpha body"), "the first tab shows to start");
    assert!(!painted(&output, "beta body"), "one card at a time");
    // The strip's second tab, under the fold button and its rule.
    let (_, _, layout) = h.frame("a", H3, REGISTRY_UNDER_TEST, WIDE, Vec::new());
    let beta_tab = egui::pos2(right(&layout).rect.left() + TAB_RAIL_WIDTH * 0.5, right(&layout).rect.top() + 43.0 + 34.0 + 15.0);
    h.click("a", H3, REGISTRY_UNDER_TEST, WIDE, beta_tab);
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, WIDE);
    assert!(painted(&output, "beta body") && !painted(&output, "alpha body"), "its tab picked it");
    // Control: another scenario tab keeps its own, still on the first.
    let output = h.settle("b", H3, REGISTRY_UNDER_TEST, WIDE);
    assert!(painted(&output, "alpha body"), "tab b keeps its own");
    // Back on tab a, across frames: still Beta.
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, WIDE);
    assert!(painted(&output, "beta body"));
}

#[test]
fn the_hierarchy_sits_in_the_left_pane_beside_the_tabs() {
    let mut h = Harness::new();
    let registry = &[ALPHA, LEFT, BETA];
    let output = h.settle("a", H3, registry, WIDE);
    let (_, out, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    assert!(painted(&output, "left body") && painted(&output, "alpha body"), "the left pane and the first tab both show");
    let pane = left(&layout).rect;
    assert!(pane.right() < layout.main.left() && layout.main.right() < right(&layout).rect.left(), "left pane, view, sidebar");
    let left = out.cards.iter().find(|(id, _)| *id == CardId::HIERARCHY).map(|(_, rect)| *rect).expect("drawn");
    assert!(pane.contains(left.center()) && left.left() >= pane.left() && left.right() <= pane.right(), "in its pane");
    let names: Vec<_> = right(&layout).panes[0].tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(names, [ALPHA.id.0, BETA.id.0], "not a tab of the right column");
    // Control: hidden, the pane goes and the view takes the room.
    with_tab_state::<SidebarState, _>(&h.ctx, "a", |state| state.set_hidden(CardId::HIERARCHY, true));
    let (_, _, hidden) = h.frame("a", H3, registry, WIDE, Vec::new());
    assert!(hidden.column(Side::Left).is_none() && hidden.main.left() < layout.main.left());
}

#[test]
fn a_card_the_game_lacks_is_absent() {
    let ids = |game| SidebarState::default().every_tab(REGISTRY_UNDER_TEST, game).iter().map(|tab| tab.id).collect::<Vec<_>>();
    assert_eq!(ids(H3), [ALPHA.id.0, BETA.id.0], "absent on Halo 3, not greyed");
    // Control: Halo 4 and H2AMP have it, and draw it on its tab.
    let mut h = Harness::new();
    for game in [GameId::Halo4, GameId::Halo2Amp] {
        assert!(ids(Some(game)).contains(&HALO4_ONLY.id.0), "{game:?} has it");
        let key = format!("{game:?}");
        with_tab_state::<SidebarState, _>(&h.ctx, &key, |state| state.show_tab(REGISTRY_UNDER_TEST, Some(game), HALO4_ONLY.id.0, WIDE));
        let output = h.settle(&key, Some(game), REGISTRY_UNDER_TEST, WIDE);
        assert!(painted(&output, "Halo 4 only") && painted(&output, "halo 4 body"), "{game:?} shows it");
    }
    // A tab whose game is unknown has only the cards every game has.
    assert_eq!(ids(None), [ALPHA.id.0, BETA.id.0]);
}

#[test]
fn a_card_that_needs_the_level_waits_for_it() {
    let mut h = Harness::new();
    let output = h.settle("a", H3, &[WAITS, ALPHA], WIDE);
    assert!(painted(&output, "Waiting for the level…"));
    assert!(!painted(&output, "beta body"), "its body waits");
    // Control: the card that does not need the level draws its body.
    with_tab_state::<SidebarState, _>(&h.ctx, "a", |state| state.show_tab(&[WAITS, ALPHA], H3, ALPHA.id.0, WIDE));
    let output = h.settle("a", H3, &[WAITS, ALPHA], WIDE);
    assert!(painted(&output, "alpha body"));
}

#[test]
fn a_narrow_page_folds_to_the_tab_strip_unless_the_tab_says_otherwise() {
    let area = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(NARROW, 600.0));
    let wide = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0));
    let mut state = SidebarState::default();
    let layout = |state: &mut SidebarState, page| super::layout(state, page, REGISTRY, H3);
    let narrow = layout(&mut state, area);
    assert!(right(&narrow).folded);
    assert_eq!(right(&narrow).rect.width(), TAB_RAIL_WIDTH);
    assert_eq!(narrow.main.right(), right(&narrow).handle.left());
    // Control: a wide page has the sidebar at its width.
    let split = layout(&mut state, wide);
    assert!(!right(&split).folded);
    assert_eq!(right(&split).rect.width(), DEFAULT_WIDTH);
    // The tab's choice overrides the width, both ways.
    state.grid.set_folded(Side::Right, false);
    assert!(!right(&layout(&mut state, area)).folded);
    state.grid.set_folded(Side::Right, true);
    assert!(right(&layout(&mut state, wide)).folded);
}

#[test]
fn a_folded_sidebar_shows_no_card_and_a_revealed_one_unfolds_it() {
    let mut h = Harness::new();
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, NARROW);
    assert!(!painted(&output, "Alpha") && !painted(&output, "alpha body"), "only the tab strip");
    reveal(&h.ctx, "a", BETA.id);
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, NARROW);
    assert!(painted(&output, "beta body"), "unfolded on its tab");
    assert!(!h.state("a").rail_on(NARROW));
    assert_eq!(h.state("a").grid.picked_beside(BETA.id.0), Some(BETA.id.0));
}

#[test]
fn a_revealed_card_is_shown_on_its_tab() {
    let mut h = Harness::new();
    with_tab_state::<SidebarState, _>(&h.ctx, "a", |state| state.set_hidden(BETA.id, true));
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, WIDE);
    assert!(!painted(&output, "Beta") && painted(&output, "alpha body"));
    reveal(&h.ctx, "a", BETA.id);
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, WIDE);
    assert!(painted(&output, "beta body"), "a hidden card comes back when revealed, on its tab");
    assert!(!painted(&output, "alpha body"));
    reveal(&h.ctx, "a", ALPHA.id);
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, WIDE);
    assert!(painted(&output, "alpha body"));
}

#[test]
fn a_groups_cards_share_one_tab_where_its_first_card_is() {
    fn body(ui: &mut Ui, cx: &mut CardCx<'_, '_>) {
        ui.label(format!("{} body", cx.tab_key));
    }
    let card = |id: CardId, title: &'static str| CardDef { id, title, body, ..ALPHA };
    let registry =
        &[card(CardId::LEVEL, "Level"), ALPHA, card(CardId::LAYERS, "Layers"), card(CardId::LOG, "Log")];
    let mut state = SidebarState::default();
    let tabs = state.every_tab(registry, H3);
    let ids: Vec<_> = tabs.iter().map(|tab| (tab.id, tab.cards.iter().map(|card| card.id.0).collect::<Vec<_>>())).collect();
    assert_eq!(ids, [("view", vec!["level", "layers"]), ("alpha", vec!["alpha"]), ("log", vec!["log"])]);
    assert_eq!(tabs[0].title, "View");
    // A hidden card leaves its group's tab to the rest, where it was.
    state.set_hidden(CardId::LEVEL, true);
    let layout = layout(&mut state, Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0)), registry, H3);
    assert_eq!(right(&layout).panes[0].tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(), ["view", "alpha", "log"]);
    // Both draw, stacked, in the one tab.
    let mut h = Harness::new();
    let output = h.settle("a", H3, registry, WIDE);
    assert!(painted(&output, "Level") && painted(&output, "Layers"), "both cards in the View tab");
}

#[test]
fn game_sets_hold_the_plans_columns() {
    let mcc = [
        GameId::HaloCe,
        GameId::Halo2,
        GameId::Halo2Amp,
        GameId::Halo3,
        GameId::Halo3Odst,
        GameId::HaloReach,
        GameId::Halo4,
    ];
    assert!(mcc.iter().all(|&game| GameSet::ALL.contains(game)));
    assert!(!GameSet::ALL.contains(GameId::CampaignEvolved) && !GameSet::ALL.contains(GameId::Halo5));
    assert!(GameSet::H4.contains(GameId::Halo4) && GameSet::H4.contains(GameId::Halo2Amp));
    assert!(!GameSet::H4.contains(GameId::Halo3) && !GameSet::H4.contains(GameId::HaloReach));
    assert!(!GameSet::H2_ON.contains(GameId::HaloCe) && GameSet::H2_ON.contains(GameId::Halo2));
    assert!(!GameSet::H3_ON.contains(GameId::Halo2) && GameSet::H3_ON.contains(GameId::Halo3Odst));
    assert!(GameSet::ALL.admits(None) && !GameSet::H4.admits(None));
    assert!(!GameSet::NONE.admits(Some(GameId::Halo3)));
    assert_eq!(GameSet::NONE.with(GameId::Halo3), GameSet::from_games(&[GameId::Halo3]));
}

#[test]
fn the_registry_has_one_card_per_id_level_first_and_log_last() {
    let ids: Vec<&str> = REGISTRY.iter().map(|card| card.id.0).collect();
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
    assert_eq!(ids.first(), Some(&CardId::LEVEL.0));
    assert_eq!(ids.last(), Some(&CardId::LOG.0));
    for id in [CardId::LEVEL, CardId::LAYERS, CardId::HIERARCHY, CardId::PROPERTIES, CardId::CAMERA, CardId::LOG] {
        assert!(ids.contains(&id.0), "{id:?} is registered");
    }
}

fn ids(tabs: &[SidebarTab<'_>]) -> Vec<&'static str> {
    tabs.iter().map(|tab| tab.id).collect()
}

#[test]
fn tabs_move_within_a_pane_and_between_panes() {
    let registry = &[LEFT, ALPHA, BETA];
    let mut state = SidebarState::default();
    // Reordered in its strip; the Hierarchy starts on the left.
    state.move_tab(registry, H3, "beta", into(Side::Right, 0));
    assert_eq!(state.grid.ids(), [[["hierarchy"].as_slice()], [["beta", "alpha"].as_slice()]]);
    // Moved to the left pane, where it shows.
    state.move_tab(registry, H3, "alpha", into(Side::Left, 1));
    assert_eq!(state.grid.ids(), [[["hierarchy", "alpha"].as_slice()], [["beta"].as_slice()]]);
    assert_eq!(state.grid.picked_beside("alpha"), Some("alpha"));
    // Down its own strip: before the tab now past its end.
    state.move_tab(registry, H3, "hierarchy", into(Side::Left, 2));
    assert_eq!(state.grid.ids()[0], [["alpha", "hierarchy"]]);
    // The Hierarchy to the right, after the rest.
    state.move_tab(registry, H3, "hierarchy", into(Side::Right, 9));
    assert_eq!(state.grid.ids(), [[["alpha"].as_slice()], [["beta", "hierarchy"].as_slice()]]);
}

/// The Windows menu and a tab's right-click menu list every tab and every
/// card, hidden ones too, so a card unticked there can be ticked again.
#[test]
fn every_tab_keeps_its_hidden_cards_in_the_panes_order() {
    let card = |id: CardId, title: &'static str| CardDef { id, title, ..ALPHA };
    let registry = &[card(CardId::LEVEL, "Level"), LEFT, ALPHA, card(CardId::LAYERS, "Layers"), HALO4_ONLY];
    let mut state = SidebarState::default();
    state.set_hidden(CardId::LEVEL, true);
    state.set_hidden(CardId::LAYERS, true);
    let page = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0));
    let layout = layout(&mut state, page, registry, H3);
    assert!(right(&layout).panes[0].tabs.iter().all(|tab| tab.id != "view"), "every View card hidden: its tab goes");
    let every = state.every_tab(registry, H3);
    let cards = |tab: &SidebarTab<'_>| tab.cards.iter().map(|card| card.id.0).collect::<Vec<_>>();
    let listed: Vec<_> = every.iter().map(|tab| (tab.id, cards(tab))).collect();
    assert_eq!(
        listed,
        [("hierarchy", vec!["hierarchy"]), ("view", vec!["level", "layers"]), ("alpha", vec!["alpha"])],
        "the left pane first, the game's cards only"
    );
    assert_eq!(every[1].title, "View");
    // A tab dragged to the left pane is listed with it.
    state.move_tab(registry, H3, "alpha", into(Side::Left, 0));
    assert_eq!(ids(&state.every_tab(registry, H3)), ["alpha", "hierarchy", "view"]);
}

#[test]
fn a_column_with_no_tabs_goes() {
    let registry = &[LEFT, ALPHA, BETA];
    let area = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0));
    let mut state = SidebarState::default();
    // Every tab on the right: no left column.
    state.move_tab(registry, H3, "hierarchy", into(Side::Right, 9));
    let right_only = layout(&mut state, area, registry, H3);
    assert!(right_only.column(Side::Left).is_none() && right_only.main.left() == area.left());
    // Control: every tab on the left, and the view reaches the right edge.
    state.move_tab(registry, H3, "alpha", TabDrop::Column(Side::Left));
    for tab in ["beta", "hierarchy"] {
        state.move_tab(registry, H3, tab, into(Side::Left, 9));
    }
    let left_only = layout(&mut state, area, registry, H3);
    assert!(left_only.column(Side::Right).is_none() && left_only.main.right() == area.right());
}

#[test]
fn a_drop_lands_by_where_it_is_let_go() {
    let registry = &[LEFT, ALPHA, BETA];
    let area = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0));
    let mut state = SidebarState::default();
    let start = layout(&mut state, area, registry, H3);
    let drop = |state: &SidebarState, layout: &GridLayout, at| state.grid.drop_target(layout, "alpha", at);
    // On the right's strip: before the tab under the pointer's lower half.
    let second = right(&start).panes[0].tab_rect(1).center();
    assert_eq!(drop(&state, &start, second + egui::vec2(0.0, -4.0)), Some(into(Side::Right, 1)));
    assert_eq!(drop(&state, &start, second + egui::vec2(0.0, 4.0)), Some(into(Side::Right, 2)));
    // The middle of the left pane of one tab: after it.
    assert_eq!(drop(&state, &start, left(&start).rect.center()), Some(into(Side::Left, 1)));
    // The view: nowhere, while both columns are there.
    assert_eq!(drop(&state, &start, start.main.center()), None);
    assert_eq!(drop(&state, &start, start.main.left_center() + egui::vec2(10.0, 0.0)), None);
    // With no left column, the view's left edge makes one.
    state.move_tab(registry, H3, "hierarchy", into(Side::Right, 9));
    let no_left = layout(&mut state, area, registry, H3);
    assert_eq!(drop(&state, &no_left, no_left.main.left_center() + egui::vec2(10.0, 0.0)), Some(TabDrop::Column(Side::Left)));
    assert_eq!(drop(&state, &no_left, no_left.main.center()), None);
}

#[test]
fn dragging_a_tab_onto_the_left_pane_moves_it_there() {
    let mut h = Harness::new();
    let registry = &[LEFT, ALPHA, BETA];
    h.settle("a", H3, registry, WIDE);
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    h.drag("a", H3, registry, WIDE, right(&layout).panes[0].tab_rect(1).center(), left(&layout).rect.center());
    assert_eq!(h.state("a").grid.ids(), [[["hierarchy", "beta"].as_slice()], [["alpha"].as_slice()]]);
    let (output, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    assert!(painted(&output, "beta body"), "shown in the left pane");
    // Control: a click on a tab still only picks it.
    h.click("a", H3, registry, WIDE, left(&layout).panes[0].tab_rect(0).center());
    let state = h.state("a");
    assert_eq!(state.grid.picked_beside("hierarchy"), Some("hierarchy"));
    assert_eq!(state.grid.ids()[0], [["hierarchy", "beta"]], "not moved");
}

/// A tab dropped low on the right column goes under it, both showing at
/// once; its icon drags it back, and the gap between the two drags their
/// heights.
#[test]
fn dragging_a_tab_to_the_bottom_of_a_column_stacks_it() {
    let mut h = Harness::new();
    let registry = &[LEFT, ALPHA, BETA];
    h.settle("a", H3, registry, WIDE);
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    let column = right(&layout).rect;
    h.drag("a", H3, registry, WIDE, right(&layout).panes[0].tab_rect(1).center(), egui::pos2(column.center().x, column.bottom() - 20.0));
    assert_eq!(h.state("a").grid.ids()[1], [["alpha"], ["beta"]]);
    let output = h.settle("a", H3, registry, WIDE);
    assert!(painted(&output, "alpha body") && painted(&output, "beta body"), "both show");
    // The gap, dragged down.
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    let [upper, lower] = [0, 1].map(|i| right(&layout).panes[i].rect);
    let gap = egui::pos2(column.center().x, (upper.bottom() + lower.top()) * 0.5);
    h.drag("a", H3, registry, WIDE, gap, gap + egui::vec2(0.0, 60.0));
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    let taller = right(&layout).panes[0].rect;
    assert!((taller.height() - upper.height() - 60.0).abs() < 8.0, "{} from {}", taller.height(), upper.height());
    assert_eq!(right(&layout).panes[1].rect.bottom(), column.bottom());
    // Back by its icon, onto the first pane.
    h.drag("a", H3, registry, WIDE, right(&layout).panes[1].tab_rect(0).center(), taller.center());
    assert_eq!(h.state("a").grid.ids()[1], [["alpha", "beta"]]);
}

/// Every stacked pane of a side goes with its one collapse button, and
/// comes back, whichever side and however few tabs the panes have.
#[test]
fn the_fold_button_collapses_every_pane_stacked_on_its_side() {
    let mut h = Harness::new();
    let registry = &[LEFT, ALPHA, BETA];
    let under_the_hierarchy = TabDrop::Split { side: Side::Left, pane: 0, below: true };
    with_tab_state::<SidebarState, _>(&h.ctx, "a", |state| state.move_tab(registry, H3, "alpha", under_the_hierarchy));
    let output = h.settle("a", H3, registry, WIDE);
    assert!(painted(&output, "left body") && painted(&output, "alpha body"), "two panes of one tab on the left");
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    // Its strip runs down its inner edge, toward the picture.
    let button = left(&layout).rect.right_top() + egui::vec2(-TAB_RAIL_WIDTH * 0.5, 20.0);
    h.click("a", H3, registry, WIDE, button);
    let output = h.settle("a", H3, registry, WIDE);
    assert!(!painted(&output, "left body") && !painted(&output, "alpha body"), "both collapsed");
    assert!(painted(&output, "beta body"), "the other side stays");
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    assert_eq!(left(&layout).rect.width(), TAB_RAIL_WIDTH);
    // A tab in the lower strip slides out over the view alone, the side
    // still folded.
    h.click("a", H3, registry, WIDE, left(&layout).panes[1].tab_rect(0).center());
    let output = h.settle("a", H3, registry, WIDE);
    assert!(painted(&output, "alpha body") && !painted(&output, "left body"), "alpha slid out");
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    assert_eq!(left(&layout).rect.width(), TAB_RAIL_WIDTH);
    // The folded strip's fold button opens the whole side again.
    h.click("a", H3, registry, WIDE, left(&layout).rect.min + egui::vec2(TAB_RAIL_WIDTH * 0.5, 20.0));
    let output = h.settle("a", H3, registry, WIDE);
    assert!(painted(&output, "left body") && painted(&output, "alpha body"), "both back");
}

/// A level layout saved on one game and applied on another keeps the
/// tabs and hidden cards that game lacks: it still matches, and saved
/// again it has them where they were.
#[test]
fn a_level_layout_keeps_another_games_tabs() {
    let page = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0));
    let halo4 = Some(GameId::Halo4);
    let mut on_halo4 = SidebarState::default();
    super::layout(&mut on_halo4, page, REGISTRY_UNDER_TEST, halo4);
    let mut saved = on_halo4.saved_layout();
    saved.hidden.push("another_builds_card".to_owned());
    let named = |arrangement: &Arrangement| arrangement.columns.iter().flat_map(|column| &column.panes).flat_map(|pane| pane.tabs.clone()).collect::<Vec<_>>();
    assert!(named(&saved).iter().any(|tab| tab == HALO4_ONLY.id.0), "Halo 4's tab saved: {saved:?}");

    let mut on_halo3 = SidebarState::default();
    on_halo3.apply_layout(LayoutChange::Apply(saved.clone()), REGISTRY_UNDER_TEST, H3);
    super::layout(&mut on_halo3, page, REGISTRY_UNDER_TEST, H3);
    assert!(on_halo3.matches_layout(&saved), "as applied");
    let mut again = on_halo3.saved_layout();
    again.hidden.sort_unstable();
    saved.hidden.sort_unstable();
    assert_eq!(again, saved, "saved again, nothing lost");
    // Control: Standard lets them go.
    on_halo3.apply_layout(LayoutChange::Standard, REGISTRY_UNDER_TEST, H3);
    super::layout(&mut on_halo3, page, REGISTRY_UNDER_TEST, H3);
    assert!(!named(&on_halo3.saved_layout()).iter().any(|tab| tab == HALO4_ONLY.id.0));
}
