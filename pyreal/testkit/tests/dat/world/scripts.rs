use super::*;

// -------------------------------------------------------------------------------------------
// world.physics-script.* (the delayed call)
// -------------------------------------------------------------------------------------------

/// A shipped script that calls another one after a pause really plays it, after the delay it
/// rolled for itself.
///
/// The child's arrival is watched through the emitter **it** creates at its own start, not
/// through a counter: a counter can be incremented by wiring that schedules nothing.
pub fn a_delayed_script_call_plays_after_its_delay() {
    use pyreal_animation::AnimEvent;
    use pyreal_assets::{Decode, HookData, PhysicsScript};
    use pyreal_dat::DbType;
    use pyreal_primitives::ServerTime;

    let store = support::store();

    // The premise, asserted rather than assumed: the shipped script this drives creates an
    // emitter at its start and calls its neighbour half a second later, with a pause to roll
    // the delay over.
    let bytes = store
        .read_typed(DbType::PhysicsScript, world_support::RING_PARENT)
        .expect("the ring script is shipped");
    let script =
        PhysicsScript::decode_payload(world_support::RING_PARENT, &bytes).expect("it decodes");
    let shape: Vec<(f64, u32)> = script
        .script_data
        .iter()
        .map(|s| (s.start_time, s.hook.hook_type))
        .collect();
    let shaped = shape
        == vec![
            (0.0, world_support::CREATE_PARTICLE),
            (0.5, world_support::CALL_PES),
        ];
    let HookData::CallPes(pyreal_primitives::records::HookCallPes { pes, pause }) =
        script.script_data[1].hook.data
    else {
        panic!("the ring script's second step is not a call")
    };
    let names_the_child = pes == world_support::RING_CHILD && (pause - 0.5).abs() < 1e-6;

    let mut d = world_support::script_driver(&store);
    d.cur_time = ServerTime(0.0);
    assert!(
        d.play_script_internal(world_support::RING_PARENT),
        "the shipped parent script queues"
    );

    let dt = 1.0 / 30.0;
    let mut t = 0.0;
    let mut armed_at: Option<(f64, f32)> = None;
    let mut emitters: Vec<f64> = Vec::new();
    for _ in 0..60 {
        for e in world_support::script_tick(&mut d, t) {
            match e {
                AnimEvent::CallPes { script, pause } => {
                    if armed_at.is_none() && script == world_support::RING_CHILD {
                        armed_at = Some((t, pause));
                    }
                }
                AnimEvent::CreateParticleEmitter { .. } => emitters.push(t),
                _ => {}
            }
        }
        t += dt;
    }

    let (arm_t, delay) = armed_at.expect("the parent's call step never executed at all");
    println!("effect delay: armed at t={arm_t:.4}s for {delay}s; emitters at {emitters:?}");
    let rolled = delay > 0.0 && delay <= 0.5;
    let armed_on_its_own_step = (arm_t - 0.5).abs() < dt;
    let parents_own_emitter = emitters.first().copied().is_some_and(|x| x < dt);
    let after: Vec<f64> = emitters.iter().copied().filter(|x| *x > arm_t).collect();
    let due = arm_t + f64::from(delay);
    let child_played = after
        .first()
        .copied()
        .is_some_and(|fired| fired >= due - 1e-9 && fired <= due + 3.0 * dt);

    let mut client = HeadlessClient::model();
    client.assert_behaviour(
        "world.physics-script.a-delayed-call-plays-the-script-it-names-after-the-delay-it-rolled",
        move |_| {
            shaped
                && names_the_child
                && rolled
                && armed_on_its_own_step
                && parents_own_emitter
                && child_played
        },
    );
}

/// An object that leaves the world before its delayed call is due plays nothing, and coming back
/// does not resurrect the timer it spent.
pub fn an_object_that_leaves_before_the_delay_plays_nothing() {
    use pyreal_animation::AnimEvent;
    use pyreal_primitives::ServerTime;

    let store = support::store();
    let mut d = world_support::script_driver(&store);
    d.cur_time = ServerTime(0.0);
    assert!(
        d.play_script_internal(world_support::RING_PARENT),
        "the shipped parent script queues"
    );

    let dt = 1.0 / 30.0;
    let mut t = 0.0;
    let mut armed: Option<(f64, f32)> = None;
    while armed.is_none() && t < 3.0 {
        for e in world_support::script_tick(&mut d, t) {
            if let AnimEvent::CallPes { pause, .. } = e {
                armed = Some((t, pause));
            }
        }
        t += dt;
    }
    let (arm_t, delay) = armed.expect("the call step never executed");
    let timer_armed = !d.fp_hooks.is_empty();

    // The object leaves its room before the timer is due. The room is read at the moment the
    // timer fires, not at the moment it was armed.
    d.env.in_cell = false;
    let mut emitters = 0u32;
    for _ in 0..90 {
        for e in world_support::script_tick(&mut d, t) {
            if matches!(e, AnimEvent::CreateParticleEmitter { .. }) {
                emitters += 1;
            }
        }
        t += dt;
    }
    let nothing_played = emitters == 0;
    let timer_unlinked = d.fp_hooks.is_empty();

    // ...and it stays cancelled: coming back does not resurrect the timer that was spent.
    d.env.in_cell = true;
    let mut later = 0u32;
    for _ in 0..90 {
        for e in world_support::script_tick(&mut d, t) {
            if matches!(e, AnimEvent::CreateParticleEmitter { .. }) {
                later += 1;
            }
        }
        t += dt;
    }
    println!("effect delay cancel: armed at {arm_t:.4}s for {delay}s, {emitters} then {later}");

    let mut client = HeadlessClient::model();
    client.assert_behaviour(
        "world.physics-script.an-object-that-leaves-its-room-before-the-delay-is-up-plays-nothing",
        move |_| timer_armed && nothing_played && timer_unlinked && later == 0,
    );
}

/// A shipped call with no pause still plays the script it names on the spot.
pub fn a_script_call_with_no_delay_plays_on_the_spot() {
    use pyreal_animation::AnimEvent;
    use pyreal_assets::{Decode, HookData, PhysicsScript};
    use pyreal_dat::DbType;
    use pyreal_primitives::ServerTime;

    let store = support::store();

    // The first shipped script whose call has no pause and names another script that ships.
    // Searched rather than named, so that this arm is measured over whatever the data holds.
    let mut found = None;
    'outer: for id in &store.ids_of(DbType::PhysicsScript) {
        let Ok(bytes) = store.read_typed(DbType::PhysicsScript, *id) else {
            continue;
        };
        let Ok(s) = PhysicsScript::decode_payload(*id, &bytes) else {
            continue;
        };
        for step in &s.script_data {
            if let HookData::CallPes(pyreal_primitives::records::HookCallPes { pes, pause }) =
                step.hook.data
            {
                if pause < world_support::HOOK_EPSILON
                    && pes != *id
                    && store.read_typed(DbType::PhysicsScript, pes).is_ok()
                {
                    found = Some((*id, pes, step.start_time));
                    break 'outer;
                }
            }
        }
    }
    let (parent, child, at) =
        found.expect("some shipped script calls another one with no pause at all");
    println!(
        "effect delay immediate: {:#010X} calls {:#010X} at t={at:.3}",
        parent.0, child.0
    );

    let mut d = world_support::script_driver(&store);
    d.cur_time = ServerTime(0.0);
    assert!(
        d.play_script_internal(parent),
        "the shipped parent script queues"
    );

    let dt = 1.0 / 30.0;
    let mut t = 0.0;
    let mut on_the_spot = false;
    let mut early = false;
    let mut delayed = false;
    while t < at + 1.0 {
        for e in world_support::script_tick(&mut d, t) {
            if let AnimEvent::CallPes { script, pause } = e {
                if script == child {
                    on_the_spot = true;
                    delayed |= pause != 0.0;
                    early |= t < at - dt;
                }
            }
        }
        t += dt;
    }

    let mut client = HeadlessClient::model();
    client.assert_behaviour(
        "world.physics-script.a-call-with-no-delay-still-plays-on-the-spot",
        move |_| on_the_spot && !delayed && !early,
    );
}

// -------------------------------------------------------------------------------------------
// world.physics-script.* (the scale hook)
// -------------------------------------------------------------------------------------------

/// A shipped hook that makes an object bigger draws it bigger and leaves its collision body
/// the size the server sent: every shipped scale hook has no duration, and retail applies such
/// a hook to the part array alone. A ring projectile's default script doubles it this way.
pub fn a_scale_hook_resizes_the_drawing_and_not_the_collision_body() {
    let store = support::store();
    let (drawn, raised) = world_support::play_the_shipped_doubling_script(&store);
    let doubled = (drawn - 2.0).abs() < 1e-6;

    let mut client = HeadlessClient::model();
    client.assert_behaviour(
        "world.physics-script.a-scale-hook-with-no-duration-resizes-the-drawing-and-not-the-collision-body",
        move |_| doubled && !raised,
    );
}
