//! Paste to Chat: an Alt-click on an item, or the item menu's row, puts its line on the chat
//! line at the caret and sends nothing.

use pyreal_client_contract::chat::entry::EntryAction;
use pyreal_client_contract::view::{AppraisalView, DropTarget, WeaponView};
use pyreal_client_contract::UiRequest;
use pyreal_horizon::draw::Rect;
use pyreal_horizon::ui::appraisals::Appraised;
use pyreal_horizon::ui::game::{Examined, GameState, Item};
use pyreal_horizon::ui::input::vk;
use pyreal_horizon::ui::kit::Drop;
use pyreal_horizon::ui::panels::pad_items::{self, ItemAct, Situation};
use pyreal_horizon::ui::panels::WindowId;
use pyreal_primitives::ObjectId;
use pyreal_rules::weenie::item_type;

use crate::Harness;

const ME: ObjectId = ObjectId(0x5000_0001);
const SWORD: ObjectId = ObjectId(0x8000_0401);
const SWORD_LINE: &str = "Steel Yaoji, damage 22 to 44, speed Fast (30), attack +5%, workmanship 7";

fn carrying(draft: &str) -> GameState {
    GameState {
        in_world: true,
        name: "Tester".into(),
        player_id: Some(ME),
        chat_draft: draft.into(),
        pack: vec![Item {
            id: SWORD,
            name: "Steel Yaoji".into(),
            ..Item::default()
        }],
        ..GameState::default()
    }
}

fn assessed(state: &mut GameState) {
    let view = AppraisalView {
        success: true,
        delivery: 1,
        obj_type: item_type::MELEE_WEAPON,
        valid_locations: pyreal_presentation::appraisal::equip::SPEED_SHOWN,
        weapon: Some(WeaponView {
            weapon_damage: 44,
            damage_variance: 0.5,
            weapon_time: 30,
            weapon_offense: 1.05,
            ..WeaponView::default()
        }),
        workmanship: Some(7),
        ..AppraisalView::default()
    };
    state.appraised = vec![Appraised::of(SWORD, &view, Examined::default())];
}

fn open(h: &mut Harness, state: &GameState) -> Rect {
    h.ui.windows.open(WindowId::Inventory, -1.0);
    h.frame(state);
    h.frame(state);
    let r =
        h.ui.drops
            .iter()
            .rev()
            .find(|(_, t)| {
                matches!(t, Some(Drop::Target(DropTarget::ItemListSlot { index: 0, container, .. }))
                if *container == ME)
            })
            .map(|(r, _)| *r)
            .expect("the sword's slot is on screen");
    h.move_to(r.x + r.w / 2.0, r.y + r.w / 2.0);
    h.frame(state);
    r
}

/// Alt held, a click where the pointer is, and every request of the frames after.
fn alt_click(h: &mut Harness, state: &GameState) -> Vec<UiRequest> {
    h.input.alt = true;
    h.press();
    let mut requests = h.frame(state).requests;
    h.release();
    h.input.alt = false;
    for _ in 0..3 {
        requests.extend(h.frame(state).requests);
    }
    requests
}

/// The last draft told to the game.
fn draft(requests: &[UiRequest]) -> Option<String> {
    requests.iter().rev().find_map(|r| match r {
        UiRequest::ChatEntry {
            text,
            action: EntryAction::Draft,
            ..
        } => Some(text.clone()),
        _ => None,
    })
}

fn nothing_sent(requests: &[UiRequest]) {
    assert!(
        !requests
            .iter()
            .any(|r| matches!(r, UiRequest::ChatLine { .. })),
        "{requests:?}"
    );
}

#[test]
fn an_alt_click_on_an_assessed_item_opens_the_chat_line_with_its_line_and_sends_nothing() {
    let mut state = carrying("");
    assessed(&mut state);
    let mut h = Harness::new(Default::default());
    open(&mut h, &state);
    let requests = alt_click(&mut h, &state);
    assert!(h.ui.hud.log.typing(), "the chat line opened");
    assert_eq!(draft(&requests).as_deref(), Some(SWORD_LINE));
    nothing_sent(&requests);
    assert!(
        !requests.iter().any(|r| matches!(r, UiRequest::Select(_))),
        "the click does not select it: {requests:?}"
    );
    // On a closed line the game's draft comes first.
    let mut state = carrying("look at this");
    assessed(&mut state);
    let mut h = Harness::new(Default::default());
    open(&mut h, &state);
    let requests = alt_click(&mut h, &state);
    assert_eq!(draft(&requests), Some(format!("look at this {SWORD_LINE}")));
}

#[test]
fn on_an_open_chat_line_the_item_goes_in_at_the_caret_and_the_line_stays_open() {
    let mut state = carrying("see here");
    assessed(&mut state);
    let mut h = Harness::new(Default::default());
    let at = open(&mut h, &state);
    h.input.keys.push(vk::ENTER);
    h.input
        .actions
        .push(pyreal_client_contract::actions::chat_entry::BEGIN_CHAT_MODE.0);
    h.frame(&state);
    assert!(h.ui.hud.log.typing());
    h.input
        .keys
        .extend([vk::HOME, vk::RIGHT, vk::RIGHT, vk::RIGHT]);
    h.frame(&state);
    h.move_to(at.x + at.w / 2.0, at.y + at.w / 2.0);
    h.frame(&state);
    let requests = alt_click(&mut h, &state);
    assert!(h.ui.hud.log.typing(), "the Alt-click leaves the line open");
    assert_eq!(draft(&requests), Some(format!("see {SWORD_LINE} here")));
    nothing_sent(&requests);
}

#[test]
fn an_item_not_assessed_is_asked_about_and_pasted_when_the_answer_comes() {
    let mut state = carrying("");
    let mut h = Harness::new(Default::default());
    // Only this ask is counted, so looted items are not assessed on their own.
    h.ui.options.assess_looted = false;
    open(&mut h, &state);
    // Clicked at once, before resting on it has asked.
    let requests = alt_click(&mut h, &state);
    assert!(
        requests.contains(&UiRequest::Appraise(SWORD)),
        "{requests:?}"
    );
    assert!(!h.ui.hud.log.typing(), "it waits for the answer");
    assessed(&mut state);
    let mut requests = Vec::new();
    for _ in 0..3 {
        requests.extend(h.frame(&state).requests);
    }
    assert_eq!(draft(&requests).as_deref(), Some(SWORD_LINE));
}

#[test]
fn an_item_not_assessed_is_pasted_by_name_when_no_answer_comes_or_asking_is_off() {
    let state = carrying("");
    let mut h = Harness::new(Default::default());
    open(&mut h, &state);
    let mut requests = alt_click(&mut h, &state);
    for _ in 0..120 {
        requests.extend(h.frame(&state).requests);
    }
    assert_eq!(draft(&requests).as_deref(), Some("Steel Yaoji"));

    let mut h = Harness::new(pyreal_horizon::options::HorizonOptions {
        assess_on_hover: false,
        assess_looted: false,
        ..Default::default()
    });
    open(&mut h, &state);
    let requests = alt_click(&mut h, &state);
    assert!(
        !requests.iter().any(|r| matches!(r, UiRequest::Appraise(_))),
        "{requests:?}"
    );
    assert_eq!(draft(&requests).as_deref(), Some("Steel Yaoji"));
}

#[test]
fn the_item_menu_s_paste_to_chat_row_pastes_the_item() {
    let mut state = carrying("");
    assessed(&mut state);
    let mut h = Harness::new(Default::default());
    open(&mut h, &state);
    h.input.down[1] = true;
    h.input.pressed[1] = true;
    h.frame(&state);
    h.input.down[1] = false;
    h.input.released[1] = true;
    h.frame(&state);
    let menu = h.ui.windows.item_menu.clone().expect("the menu is open");
    // The menu's rows, top to bottom, as the pad's stops in its layer.
    let snap = h.input.nav.last.clone();
    let top = snap.layers.len();
    let mut rows: Vec<Rect> = snap
        .targets
        .iter()
        .filter(|t| t.layer == top && t.rect.w > 100.0)
        .map(|t| t.rect)
        .collect();
    rows.sort_by(|a, b| a.y.total_cmp(&b.y));
    let index = pad_items::acts(&state, &menu.item, Situation::default())
        .iter()
        .position(|(act, _)| *act == ItemAct::PasteToChat)
        .expect("the menu offers Paste to Chat");
    let row = rows[index];
    h.move_to(row.x + row.w / 2.0, row.y + row.h / 2.0);
    h.frame(&state);
    h.press();
    let mut requests = h.frame(&state).requests;
    h.release();
    for _ in 0..3 {
        requests.extend(h.frame(&state).requests);
    }
    assert!(h.ui.windows.item_menu.is_none(), "the menu closed");
    assert_eq!(draft(&requests).as_deref(), Some(SWORD_LINE));
    nothing_sent(&requests);
}

#[test]
fn an_alt_click_on_a_row_of_a_vendor_s_stock_pastes_its_item() {
    use pyreal_client_contract::view::{ShopRow, ShopView};
    let mut state = carrying("");
    assessed(&mut state);
    let stock = |item: ObjectId, name: &str| ShopRow {
        item,
        name: name.into(),
        amount: 1,
        price: 10,
        ..ShopRow::default()
    };
    state.shop = Some(ShopView {
        open: true,
        stock: vec![
            stock(ObjectId(0x8000_0402), "Bread"),
            stock(SWORD, "Steel Yaoji"),
        ],
        ..ShopView::default()
    });
    let mut h = Harness::new(Default::default());
    h.frame(&state);
    h.frame(&state);
    let window =
        h.ui.windows
            .rects(1.0)
            .into_iter()
            .find(|(w, _)| *w == WindowId::Vendor)
            .map(|(_, r)| r)
            .expect("the vendor window is open");
    let mut rows: Vec<Rect> = h
        .input
        .nav
        .last
        .targets
        .iter()
        .map(|t| t.rect)
        .filter(|r| window.contains(r.x + 1.0, r.y + 1.0) && (r.h - 34.0).abs() < 0.5)
        .collect();
    rows.sort_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
    let row = rows[1];
    h.move_to(row.x + row.w / 2.0, row.y + row.h / 2.0);
    h.frame(&state);
    let requests = alt_click(&mut h, &state);
    assert_eq!(draft(&requests).as_deref(), Some(SWORD_LINE));
    nothing_sent(&requests);
}
