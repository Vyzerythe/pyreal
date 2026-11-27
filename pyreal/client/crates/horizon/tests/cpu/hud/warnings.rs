//! The interface's warnings, such as a shop's refusal, are drawn over the open windows at every
//! interface scale and in gamepad mode, and a press on one reaches the window under it.

use std::sync::{Arc, OnceLock};

use pyreal_client_contract::view::ShopView;
use pyreal_horizon::art::Art;
use pyreal_horizon::draw::{Quad, Rect};
use pyreal_horizon::options::HorizonOptions;
use pyreal_horizon::pieces::Pieces;
use pyreal_horizon::ui::game::{ChatLine, GameState};
use pyreal_horizon::ui::input::PadHints;
use pyreal_horizon::ui::panels::WindowId;
use pyreal_horizon::ui::HorizonUi;

use crate::Harness;

const REFUSAL: &str = "That item cannot be sold here";

/// The colour of the warnings' letters, without its alpha.
const WARNING_RGB: u32 = 0x00FF_6A5A;

/// In the world at a shop, the game's refusal arriving this frame when `refused`.
fn at_a_shop(refused: bool) -> GameState {
    let mut state = GameState {
        in_world: true,
        name: "Tester".into(),
        shop: Some(ShopView {
            open: true,
            ..ShopView::default()
        }),
        ..GameState::default()
    };
    if refused {
        state.new_chat = vec![ChatLine {
            chat_type: 0x1A,
            text: REFUSAL.into(),
            window: 0,
        }];
    }
    state
}

/// The pieces and fonts the client carries, made once for every harness.
fn art() -> Arc<Art> {
    static ART: OnceLock<Arc<Art>> = OnceLock::new();
    Arc::clone(ART.get_or_init(|| Arc::new(Art::new(Arc::new(Pieces::built_in())))))
}

/// The interface at `step`, on a screen that offers it, in gamepad mode when `pad`.
fn harness(step: f32, pad: bool) -> Harness {
    let mut h = Harness::new(HorizonOptions::default());
    h.ui = HorizonUi::new(art(), HorizonOptions::default());
    h.ui.options.scale = Some(step);
    h.screen = (1920.0 * step, 1080.0 * step);
    if pad {
        h.input.pad.mode = Some(PadHints::World);
    }
    h
}

fn rect_of(h: &Harness, id: WindowId, k: f32) -> Rect {
    h.ui.windows
        .rects(k)
        .into_iter()
        .find(|(w, _)| *w == id)
        .map(|(_, r)| r)
        .unwrap_or_else(|| panic!("{id:?} is open"))
}

/// Put window `id` with its top at `top`, across the middle of the screen at `left` of its width.
fn place(h: &mut Harness, id: WindowId, k: f32, left: f32, top: f32) {
    let r = rect_of(h, id, k);
    let mut s = h.ui.windows.state(id);
    s.pos = Some((h.screen.0 / 2.0 - r.w * left, top));
    h.ui.windows.set_state(id, s);
}

fn is_warning(q: &Quad) -> bool {
    q.colour & 0x00FF_FFFF == WARNING_RGB
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.intersect(b).is_some_and(|i| i.w > 0.0 && i.h > 0.0)
}

#[test]
fn a_warning_is_drawn_over_the_vendor_and_inventory_at_every_scale_and_in_gamepad_mode() {
    for pad in [false, true] {
        for step in pyreal_horizon::scale::STEPS {
            let what = format!("at {}%, gamepad mode {pad}", step * 100.0);
            let mut h = harness(step, pad);
            h.ui.windows.open(WindowId::Inventory, -1.0);
            h.frame(&at_a_shop(false));
            assert!(h.ui.windows.is_open(WindowId::Vendor), "{what}");
            // Both windows across the middle of the screen, over the warnings' line.
            place(&mut h, WindowId::Inventory, step, 0.8, 60.0 * step);
            place(&mut h, WindowId::Vendor, step, 0.3, 90.0 * step);
            h.frame(&at_a_shop(true));
            assert_eq!(h.ui.hud.notice_lines(), [REFUSAL], "{what}");
            let quads = &h.list.quads;
            let first = quads
                .iter()
                .position(is_warning)
                .unwrap_or_else(|| panic!("the warning is drawn {what}"));
            let letters: Vec<Rect> = quads
                .iter()
                .filter(|q| is_warning(q))
                .map(|q| q.dst)
                .collect();
            let under = |id| {
                let window = rect_of(&h, id, step);
                quads[..first]
                    .iter()
                    .filter(|q| overlaps(&q.dst, &window))
                    .any(|q| letters.iter().any(|l| overlaps(&q.dst, l)))
            };
            assert!(
                under(WindowId::Vendor),
                "the vendor is under the warning {what}"
            );
            assert!(
                under(WindowId::Inventory),
                "the inventory is under the warning {what}"
            );
            // Nothing drawn after the warning starts covers its letters but the warning itself.
            let over = quads[first..]
                .iter()
                .filter(|q| !is_warning(q) && q.colour & 0x00FF_FFFF != 0x0020_0000)
                .filter(|q| letters.iter().any(|l| overlaps(&q.dst, l)))
                .count();
            assert_eq!(over, 0, "{over} quads drawn over the warning {what}");
        }
    }
}

#[test]
fn a_press_on_a_warning_reaches_the_window_under_it() {
    let mut h = harness(1.0, false);
    h.frame(&at_a_shop(false));
    place(&mut h, WindowId::Vendor, 1.0, 0.5, 90.0);
    // The inventory opened over the vendor, away from the warnings' line.
    h.ui.windows.open(WindowId::Inventory, -1.0);
    h.frame(&at_a_shop(false));
    let mut s = h.ui.windows.state(WindowId::Inventory);
    s.pos = Some((20.0, 500.0));
    h.ui.windows.set_state(WindowId::Inventory, s);
    h.frame(&at_a_shop(true));
    let top = |h: &Harness| h.ui.windows.rects(1.0).last().map(|(w, _)| *w);
    assert_eq!(top(&h), Some(WindowId::Inventory));
    let letter = h
        .list
        .quads
        .iter()
        .find(|q| is_warning(q))
        .map(|q| q.dst)
        .expect("the warning is drawn");
    assert!(
        overlaps(&letter, &rect_of(&h, WindowId::Vendor, 1.0)),
        "the warning stands over the vendor"
    );
    h.move_to(letter.x + letter.w / 2.0, letter.y + letter.h / 2.0);
    h.press();
    h.frame(&at_a_shop(false));
    h.release();
    h.frame(&at_a_shop(false));
    assert_eq!(
        top(&h),
        Some(WindowId::Vendor),
        "the press raised the vendor"
    );
}
