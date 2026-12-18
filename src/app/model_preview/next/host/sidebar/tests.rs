//! The card framework, headless: a tab per card and per scenario tab,
//! cards a game lacks are absent, the left pane, folding to the tab strip,
//! the order and hide actions, and the game sets.

use super::*;
use crate::app::ui_kit::dock::TAB_RAIL_WIDTH;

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
    ) -> (egui::FullOutput, SidebarOutput, SidebarLayout) {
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
                    let state = with_tab_state::<SidebarState, _>(ui.ctx(), key, |state| state.clone());
                    let layout = layout_for(&state, page, registry, game);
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
    let beta_tab = egui::pos2(layout.side.left() + TAB_RAIL_WIDTH * 0.5, layout.side.top() + 43.0 + 34.0 + 15.0);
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
    let (pane, _) = layout.left.expect("a left pane");
    assert!(pane.right() < layout.main.left() && layout.main.right() < layout.side.left(), "left pane, view, sidebar");
    let left = out.cards.iter().find(|(id, _)| *id == CardId::HIERARCHY).map(|(_, rect)| *rect).expect("drawn");
    assert!(pane.contains(left.center()) && left.left() >= pane.left() && left.right() <= pane.right(), "in its pane");
    assert_eq!(h.state("a").tabs(registry, H3).iter().map(|tab| tab.id).collect::<Vec<_>>(), [ALPHA.id.0, BETA.id.0], "not a tab");
    // Control: hidden, the pane goes and the view takes the room.
    with_tab_state::<SidebarState, _>(&h.ctx, "a", |state| state.set_hidden(CardId::HIERARCHY, true));
    let (_, _, hidden) = h.frame("a", H3, registry, WIDE, Vec::new());
    assert!(hidden.left.is_none() && hidden.main.left() < layout.main.left());
}

#[test]
fn a_card_the_game_lacks_is_absent() {
    let ids = |game| SidebarState::default().tabs(REGISTRY_UNDER_TEST, game).iter().map(|tab| tab.id).collect::<Vec<_>>();
    assert_eq!(ids(H3), [ALPHA.id.0, BETA.id.0], "absent on Halo 3, not greyed");
    // Control: Halo 4 and H2AMP have it, and draw it on its tab.
    let mut h = Harness::new();
    for game in [GameId::Halo4, GameId::Halo2Amp] {
        assert!(ids(Some(game)).contains(&HALO4_ONLY.id.0), "{game:?} has it");
        let key = format!("{game:?}");
        with_tab_state::<SidebarState, _>(&h.ctx, &key, |state| state.tab = Some(HALO4_ONLY.id.0));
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
    with_tab_state::<SidebarState, _>(&h.ctx, "a", |state| state.tab = Some(ALPHA.id.0));
    let output = h.settle("a", H3, &[WAITS, ALPHA], WIDE);
    assert!(painted(&output, "alpha body"));
}

#[test]
fn a_narrow_page_folds_to_the_tab_strip_unless_the_tab_says_otherwise() {
    let area = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(NARROW, 600.0));
    let wide = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0));
    let mut state = SidebarState::default();
    let narrow = layout(&state, area);
    assert!(narrow.rail);
    assert_eq!(narrow.side.width(), TAB_RAIL_WIDTH);
    assert_eq!(narrow.main.right(), narrow.handle.left());
    // Control: a wide page has the sidebar at its width.
    let split = layout(&state, wide);
    assert!(!split.rail);
    assert_eq!(split.side.width(), DEFAULT_WIDTH);
    // The tab's choice overrides the width, both ways.
    state.rail = Some(false);
    assert!(!layout(&state, area).rail);
    state.rail = Some(true);
    assert!(layout(&state, wide).rail);
}

#[test]
fn a_folded_sidebar_shows_no_card_and_a_revealed_one_unfolds_it() {
    let mut h = Harness::new();
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, NARROW);
    assert!(!painted(&output, "Alpha") && !painted(&output, "alpha body"), "only the tab strip");
    reveal(&h.ctx, "a", BETA.id);
    let output = h.settle("a", H3, REGISTRY_UNDER_TEST, NARROW);
    assert!(painted(&output, "beta body"), "unfolded on its tab");
    assert_eq!((h.state("a").rail, h.state("a").tab), (Some(false), Some(BETA.id.0)));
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
    let tabs = state.tabs(registry, H3);
    let ids: Vec<_> = tabs.iter().map(|tab| (tab.id, tab.cards.iter().map(|card| card.id.0).collect::<Vec<_>>())).collect();
    assert_eq!(ids, [("view", vec!["level", "layers"]), ("alpha", vec!["alpha"]), ("log", vec!["log"])]);
    assert_eq!(tabs[0].title, "View");
    // A hidden card leaves its group's tab to the rest.
    state.set_hidden(CardId::LEVEL, true);
    let tabs = state.tabs(registry, H3);
    let view = tabs.iter().find(|tab| tab.id == "view").expect("the View tab");
    assert_eq!(view.cards.iter().map(|card| card.id).collect::<Vec<_>>(), [CardId::LAYERS]);
    assert_eq!(tabs[0].id, "alpha", "the tab moves to where its first shown card is");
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
    let [left, right] = state.sides(registry, H3);
    assert_eq!((ids(&left), ids(&right)), (vec!["hierarchy"], vec!["alpha", "beta"]), "the Hierarchy starts on the left");
    // Reordered in its strip.
    state.move_tab(registry, H3, "beta", Side::Right, 0);
    assert_eq!(ids(&state.sides(registry, H3)[1]), ["beta", "alpha"]);
    // Moved to the left pane, where it shows.
    state.move_tab(registry, H3, "alpha", Side::Left, 1);
    let [left, right] = state.sides(registry, H3);
    assert_eq!((ids(&left), ids(&right)), (vec!["hierarchy", "alpha"], vec!["beta"]));
    assert_eq!(state.left_tab, Some("alpha"));
    // Down its own strip: before the tab now past its end.
    state.move_tab(registry, H3, "hierarchy", Side::Left, 2);
    assert_eq!(ids(&state.sides(registry, H3)[0]), ["alpha", "hierarchy"]);
    // The Hierarchy to the right, after the rest.
    state.move_tab(registry, H3, "hierarchy", Side::Right, 9);
    let [left, right] = state.sides(registry, H3);
    assert_eq!((ids(&left), ids(&right)), (vec!["alpha"], vec!["beta", "hierarchy"]));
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
    assert!(state.tabs(registry, H3).iter().all(|tab| tab.id != "view"), "every View card hidden: its tab goes");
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
    state.move_tab(registry, H3, "alpha", Side::Left, 0);
    assert_eq!(ids(&state.every_tab(registry, H3)), ["alpha", "hierarchy", "view"]);
}

#[test]
fn a_pane_with_no_tabs_goes_and_one_with_several_gets_a_strip() {
    let registry = &[LEFT, ALPHA, BETA];
    let area = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0));
    let mut state = SidebarState::default();
    let start = layout_for(&state, area, registry, H3);
    assert!(start.left.is_some() && !start.left_rail && start.right, "the Hierarchy alone on the left: no strip");
    state.move_tab(registry, H3, "alpha", Side::Left, 1);
    assert!(layout_for(&state, area, registry, H3).left_rail, "two tabs on the left: a strip");
    // Every tab on the right: no left pane.
    for tab in ["alpha", "hierarchy"] {
        state.move_tab(registry, H3, tab, Side::Right, 9);
    }
    let right_only = layout_for(&state, area, registry, H3);
    assert!(right_only.left.is_none() && right_only.main.left() == area.left());
    // Control: every tab on the left, and the view reaches the right edge.
    for tab in ["alpha", "beta", "hierarchy"] {
        state.move_tab(registry, H3, tab, Side::Left, 9);
    }
    let left_only = layout_for(&state, area, registry, H3);
    assert!(!left_only.right && left_only.main.right() == area.right());
}

#[test]
fn a_drop_lands_by_where_it_is_let_go() {
    let registry = &[LEFT, ALPHA, BETA];
    let area = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(WIDE, 600.0));
    let mut state = SidebarState::default();
    let layout = layout_for(&state, area, registry, H3);
    let counts = [1, 2];
    // On the right's strip: before the tab under the pointer's lower half.
    let second = crate::app::ui_kit::dock::tab_rail_tab_rect(layout.side, 1);
    assert_eq!(drop_target(&layout, counts, second.center() + egui::vec2(0.0, -4.0)), Some((Side::Right, 1)));
    assert_eq!(drop_target(&layout, counts, second.center() + egui::vec2(0.0, 4.0)), Some((Side::Right, 2)));
    // Anywhere on the left pane of one tab: after it.
    let (pane, _) = layout.left.expect("a left pane");
    assert_eq!(drop_target(&layout, counts, pane.center()), Some((Side::Left, 1)));
    // The view: nowhere, while both panes are there.
    assert_eq!(drop_target(&layout, counts, layout.main.center()), None);
    assert_eq!(drop_target(&layout, counts, layout.main.left_center() + egui::vec2(10.0, 0.0)), None);
    // With no left pane, the view's left edge makes one.
    state.move_tab(registry, H3, "hierarchy", Side::Right, 9);
    let layout = layout_for(&state, area, registry, H3);
    assert_eq!(drop_target(&layout, [0, 3], layout.main.left_center() + egui::vec2(10.0, 0.0)), Some((Side::Left, 0)));
    assert_eq!(drop_target(&layout, [0, 3], layout.main.center()), None);
}

#[test]
fn dragging_a_tab_onto_the_left_pane_moves_it_there() {
    let mut h = Harness::new();
    let registry = &[LEFT, ALPHA, BETA];
    h.settle("a", H3, registry, WIDE);
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    let beta = crate::app::ui_kit::dock::tab_rail_tab_rect(layout.side, 1).center();
    let (pane, _) = layout.left.expect("a left pane");
    h.drag("a", H3, registry, WIDE, beta, pane.center());
    let state = h.state("a");
    let [left, right] = state.sides(registry, H3);
    assert_eq!((ids(&left), ids(&right)), (vec!["hierarchy", "beta"], vec!["alpha"]));
    let (output, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    assert!(layout.left_rail, "the left pane has a strip now");
    assert!(painted(&output, "beta body"), "shown in the left pane");
    // Control: a click on a tab still only picks it.
    let (_, _, layout) = h.frame("a", H3, registry, WIDE, Vec::new());
    let first_left = crate::app::ui_kit::dock::tab_rail_tab_rect(layout.left.expect("pane").0, 0).center();
    h.click("a", H3, registry, WIDE, first_left);
    let state = h.state("a");
    assert_eq!(state.left_tab, Some("hierarchy"));
    assert_eq!(ids(&state.sides(registry, H3)[0]), ["hierarchy", "beta"], "not moved");
}
