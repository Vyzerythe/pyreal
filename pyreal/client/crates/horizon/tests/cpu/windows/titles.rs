//! The Character window's Titles tab: a click chooses a title and only a double click or Show
//! This Title shows it; a world that turns the tab off keeps the Profile tab's list; the Shown tag
//! ends before the scrollbar and Show This Title stands inside the panel at every scale.

use std::sync::Arc;

use pyreal_client_contract::view::CharacterTitles;
use pyreal_client_contract::UiRequest;
use pyreal_horizon::art::Art;
use pyreal_horizon::draw::{DrawList, Rect};
use pyreal_horizon::options::HorizonOptions;
use pyreal_horizon::ui::game::GameState;
use pyreal_horizon::ui::input::InputFrame;
use pyreal_horizon::ui::panels::WindowId;
use pyreal_horizon::ui::HorizonUi;
use pyreal_plugin_api::{FeatureRule, WorldPolicy};

use crate::Harness;

fn held() -> GameState {
    GameState {
        in_world: true,
        name: "Tester".into(),
        titles: CharacterTitles {
            display: 2,
            titles: vec![
                (1, "Swordsman".into()),
                (2, "Drudge Slayer".into()),
                (3, "Adventurer".into()),
            ],
        },
        ..GameState::default()
    }
}

/// The Character window open at tab `tab`.
fn at_tab(state: &GameState, tab: i32) -> Harness {
    let mut h = Harness::new(Default::default());
    to_tab(&mut h, state, tab);
    h
}

/// Open the Character window at tab `tab`.
fn to_tab(h: &mut Harness, state: &GameState, tab: i32) {
    h.ui.windows.open(WindowId::Character, -1.0);
    h.frame(state);
    h.frame(state);
    let snap = h.input.nav.last.clone();
    let bar = snap.tabs_in(snap.layers.len()).expect("the tabs are noted");
    h.input.pad.tab_step = Some((bar, tab));
    for _ in 0..30 {
        h.frame(state);
    }
}

/// The page's list rows, top to bottom.
fn rows(h: &Harness) -> Vec<Rect> {
    let snap = &h.input.nav.last;
    let mut rows: Vec<Rect> = snap
        .targets
        .iter()
        .filter(|t| snap.list_of(t).is_some())
        .map(|t| t.rect)
        .collect();
    rows.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    rows.dedup_by(|b, a| (a.y - b.y).abs() < 1.0);
    rows
}

fn shows(requests: &[UiRequest]) -> Vec<u32> {
    requests
        .iter()
        .filter_map(|r| match r {
            UiRequest::SetDisplayCharacterTitle { title_id } => Some(*title_id),
            _ => None,
        })
        .collect()
}

#[test]
fn a_click_chooses_a_title_and_a_double_click_shows_it() {
    let state = held();
    let mut h = at_tab(&state, 3);
    let rows = rows(&h);
    assert_eq!(rows.len(), 3, "the three titles are the page's rows");
    // A to Z: Adventurer, Drudge Slayer, Swordsman.
    let swordsman = rows[2];
    h.move_to(swordsman.x + 20.0, swordsman.y + swordsman.h / 2.0);
    h.frame(&state);
    h.press();
    let out = h.frame(&state);
    h.release();
    h.frame(&state);
    assert!(shows(&out.requests).is_empty(), "one click only chooses");
    h.press();
    h.input.double = true;
    let out = h.frame(&state);
    assert_eq!(shows(&out.requests), [1]);
}

#[test]
fn a_world_that_turns_titles_off_keeps_the_profile_list_and_has_no_titles_tab() {
    let mut state = held();
    let mut policy = WorldPolicy::published(std::collections::BTreeMap::new());
    policy.features.insert("titles".into(), FeatureRule::Deny);
    state.world_policy = std::sync::Arc::new(policy);
    // The Profile tab is the last; its rows are the titles.
    let h = at_tab(&state, 2);
    assert_eq!(rows(&h).len(), 3, "the Profile tab lists the titles");
    let allowed = at_tab(&held(), 2);
    assert!(
        rows(&allowed).is_empty(),
        "with the Titles tab, Profile names the title and lists none"
    );
}

/// The shown title's tag, in gold, stays left of the list's scrollbar, and Show This Title stands
/// inside the sheet's panel, clear of its frame, at the default size and at a large scale.
#[test]
fn the_shown_tag_ends_before_the_scrollbar_and_the_button_sits_inside_the_panel() {
    let mut state = held();
    state
        .titles
        .titles
        .extend((0..60).map(|i| (100 + i, format!("Zealot of the {i:02} Order"))));
    let art = Arc::new(Art::new(Arc::new(
        pyreal_horizon::pieces::Pieces::built_in(),
    )));
    let bar = art
        .piece("scroll.track-top", 1.0)
        .expect("the scrollbar's art")
        .w;
    for (scale, screen) in [(None, (1920.0, 1080.0)), (Some(2.0), (3840.0, 2160.0))] {
        let mut h = Harness {
            ui: HorizonUi::new(
                Arc::clone(&art),
                HorizonOptions {
                    scale,
                    ..HorizonOptions::default()
                },
            ),
            list: DrawList::default(),
            input: InputFrame::default(),
            screen,
        };
        h.move_to(-50.0, -50.0);
        to_tab(&mut h, &state, 3);
        let k = h.ui.layout_scale(h.screen);
        let snap = h.input.nav.last.clone();
        let row = snap
            .targets
            .iter()
            .find(|t| snap.list_of(t).is_some())
            .expect("the titles' rows");
        let list = snap.list_of(row).expect("the titles' list").area;
        let bar_left = list.right() - bar * k;
        let rows = rows(&h);
        assert!(rows.len() < 63, "the list scrolls at {k}");
        for r in &rows {
            assert!(
                r.right() <= bar_left + 0.5,
                "a row {r:?} runs under the bar at {k}"
            );
        }
        let tag: Vec<Rect> = h
            .list
            .quads
            .iter()
            .filter(|q| q.tex.is_some() && q.colour == 0xFFFF_CF6A && q.clip == Some(list))
            .map(|q| q.dst)
            .collect();
        assert!(!tag.is_empty(), "the Shown tag is drawn at {k}");
        let tag_right = tag.iter().map(Rect::right).fold(f32::MIN, f32::max);
        assert!(
            tag_right <= bar_left - 4.0 * k,
            "the Shown tag ends at {tag_right}, the bar starts at {bar_left} at {k}"
        );
        // The sheet's panel is the least backdrop round the list.
        let panel = h
            .list
            .backdrops
            .iter()
            .map(|(r, _)| *r)
            .filter(|r| r.x <= list.x && r.y <= list.y && list.bottom() <= r.bottom())
            .min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)))
            .expect("the sheet's panel");
        let button = snap
            .targets
            .iter()
            .filter(|t| t.layer == row.layer && t.rect.y >= list.bottom())
            .map(|t| t.rect)
            .next()
            .expect("Show This Title");
        assert!(
            (button.h - 24.0 * k).abs() < 0.5,
            "Show This Title is {} tall at {k}, the window's buttons 24",
            button.h / k
        );
        assert!(
            button.bottom() <= panel.bottom() - 8.0 * k
                && button.right() <= panel.right() - 20.0 * k,
            "Show This Title {button:?} reaches the frame of {panel:?} at {k}"
        );
        assert!(
            (button.right() - (list.right() - 10.0 * k)).abs() < 0.5,
            "Show This Title ends with the header at {k}"
        );
    }
}
