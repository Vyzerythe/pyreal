//! A burst of spell landings, as wielding an item with many item spells sends them: every spell's
//! target effect resolved through the wielder's script table, the scripts queued back to back on
//! their object as the client queues them, and each script's sound hooks played through the
//! enhanced sound at their times. The mix must stay under a ceiling.
//! Fixture: the shipped retail DAT records; the 148 item spells of a local server's custom staff.
//! `PYREAL_BURST_WAV=<dir>` also writes the mix as `spell-burst.wav` there.

use std::collections::BTreeMap;

use pyreal_assets::audio::{SoundTable, Wave};
use pyreal_assets::hook::HookData;
use pyreal_assets::motion::{PhysicsScript, PhysicsScriptTable};
use pyreal_assets::{Decode, SpellTable};
use pyreal_audio::prefs::SoundStyle;
use pyreal_audio::{AudioAssets, AudioSystem, Emitter, Listener, Prefs};
use pyreal_dat::RetailDatStore;
use pyreal_primitives::num::math::log10;
use pyreal_primitives::{DataId, LocalTime, Vec3};

/// The staff's item spells: 3679-3744, 5025, 5026, 5436, 5903-5911 odd, 6039-6085, 6087-6107, 6125.
fn staff_spells() -> Vec<u32> {
    let mut v: Vec<u32> = (3679..=3744).collect();
    v.extend([5025, 5026, 5436, 5903, 5905, 5907, 5909, 5911]);
    v.extend(6039..=6085);
    v.extend(6087..=6107);
    v.push(6125);
    v
}

/// A human man's script and sound tables (his heritage's, as character creation sets them) and
/// the staff's own script table.
const PLAYER_SCRIPTS: DataId = DataId(0x3400_0004);
const PLAYER_SOUNDS: DataId = DataId(0x2000_0001);
const STAFF_SCRIPTS: DataId = DataId(0x3400_002B);
const PLAYER: u32 = 0x5000_0001;
const STAFF: u32 = 0x8000_0001;
const RATE: u32 = 48_000;
const BLOCK: usize = 256;
/// The device clips at full scale; the mix is judged against it.
const CEILING: f32 = 1.0;

#[derive(Default)]
struct DatAssets {
    waves: BTreeMap<DataId, (Wave, Vec<u8>)>,
    tables: BTreeMap<DataId, SoundTable>,
}

impl AudioAssets for DatAssets {
    fn wave(&self, id: DataId) -> Option<(&Wave, &[u8])> {
        self.waves.get(&id).map(|(w, r)| (w, r.as_slice()))
    }

    fn sound_table(&self, id: DataId) -> Option<&SoundTable> {
        self.tables.get(&id)
    }

    fn ambient_desc(&self, _index: usize) -> Option<&pyreal_audio::AmbientSoundDescriptor> {
        None
    }
}

/// A sound a script hook starts: when, on which object, and what.
#[derive(Debug, Clone, Copy)]
enum Hook {
    Wave(DataId),
    Tweaked(DataId, f32, f32),
    Table(u32),
}

/// The scarab scale the server sends as the script's intensity.
fn intensity(comps: &[u32]) -> f32 {
    for c in comps {
        match c {
            1 => return 0.05,
            2 => return 0.2,
            3 => return 0.4,
            4 => return 0.5,
            5 => return 0.6,
            6 | 110 | 112 | 192 | 193 => return 1.0,
            _ => {}
        }
    }
    1.0
}

fn script_for(table: &PhysicsScriptTable, kind: u32, at: f32) -> Option<DataId> {
    table
        .script_table
        .get(&kind)?
        .iter()
        .find(|r| at <= r.modifier)
        .map(|r| r.script_id)
}

/// The burst's sounds in time order: (seconds, object, hook).
fn burst(s: &RetailDatStore, assets: &mut DatAssets) -> (Vec<(f64, u32, Hook)>, DataId) {
    let read = |id: DataId| s.read_portal(id).expect("reads");
    let spells = SpellTable::decode_payload(DataId(0x0E00_000E), &read(DataId(0x0E00_000E)))
        .expect("spell table decodes");
    let player_scripts = PhysicsScriptTable::decode_payload(PLAYER_SCRIPTS, &read(PLAYER_SCRIPTS))
        .expect("player script table decodes");
    let staff_scripts = PhysicsScriptTable::decode_payload(STAFF_SCRIPTS, &read(STAFF_SCRIPTS))
        .expect("staff script table decodes");
    let stable = PLAYER_SOUNDS;
    let t = SoundTable::decode_payload(stable, &read(stable)).expect("sound table decodes");
    assets.tables.insert(stable, t);

    // Each object's queue: the next script starts when the last one's length has passed.
    let mut queue_end: BTreeMap<u32, f64> = BTreeMap::new();
    let mut out = Vec::new();
    for id in staff_spells() {
        let Some(sp) = spells.spells.get(&id) else {
            continue;
        };
        if sp.target_effect == 0 {
            continue;
        }
        let at = intensity(&sp.comps);
        let (object, script) = match script_for(&player_scripts, sp.target_effect, at) {
            Some(x) => (PLAYER, x),
            None => match script_for(&staff_scripts, sp.target_effect, at) {
                Some(x) => (STAFF, x),
                None => continue,
            },
        };
        let p = PhysicsScript::decode_payload(script, &read(script)).expect("script decodes");
        let mut steps: Vec<_> = p.script_data.iter().collect();
        steps.sort_by(|a, b| a.start_time.total_cmp(&b.start_time));
        let length = steps.last().map_or(0.0, |s| s.start_time);
        let start = *queue_end.get(&object).unwrap_or(&0.0);
        queue_end.insert(object, start + length);
        for step in steps {
            let hook = match step.hook.data {
                HookData::Sound { sound_id } => Hook::Wave(sound_id),
                HookData::SoundTweaked(h) => Hook::Tweaked(h.sound_id, h.probability, h.volume),
                HookData::SoundTable { sound_type } => Hook::Table(sound_type),
                _ => continue,
            };
            out.push((start + step.start_time, object, hook));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    (out, stable)
}

fn load_waves(s: &RetailDatStore, assets: &mut DatAssets, ids: impl IntoIterator<Item = DataId>) {
    for id in ids {
        if id.0 == 0 || assets.waves.contains_key(&id) {
            continue;
        }
        let bytes = s.read_portal(id).expect("wave reads");
        let w = Wave::decode_payload(id, &bytes).expect("wave decodes");
        assets.waves.insert(id, (w, bytes));
    }
}

/// Peak, the loudest 400 ms RMS (dBFS) and the share of samples past full scale.
fn measure(mix: &[f32]) -> (f32, f32, f64) {
    let peak = mix.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let win = (RATE as usize * 2 * 400) / 1000;
    let mut loudest = 0.0f64;
    for w in mix.chunks(win) {
        let ms = w.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>() / w.len() as f64;
        loudest = loudest.max(ms);
    }
    let over = mix.iter().filter(|v| v.abs() > 1.0).count() as f64 / mix.len().max(1) as f64;
    #[allow(clippy::cast_possible_truncation)]
    let db = (10.0 * log10(loudest.max(1e-12))) as f32;
    (peak, db, over)
}

fn write_wav(path: &std::path::Path, mix: &[f32]) {
    let data: Vec<u8> = mix
        .iter()
        .flat_map(|v| {
            #[allow(clippy::cast_possible_truncation)]
            let s = (v.clamp(-1.0, 1.0) * 32767.0) as i16;
            s.to_le_bytes()
        })
        .collect();
    let mut b = Vec::with_capacity(44 + data.len());
    let n = u32::try_from(data.len()).expect("fits");
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&n.to_le_bytes());
    b.extend_from_slice(&data);
    std::fs::write(path, b).expect("wav writes");
}

/// The burst through the enhanced sound, `seconds` long.
fn render(
    sounds: &[(f64, u32, Hook)],
    stable: DataId,
    assets: &DatAssets,
    only: Option<usize>,
    seconds: f64,
    style: SoundStyle,
) -> (Vec<f32>, pyreal_audio::StageStats) {
    let prefs = Prefs {
        style,
        ..Prefs::default()
    };
    let rate = if style == SoundStyle::Enhanced {
        RATE
    } else {
        pyreal_audio::MIX_RATE
    };
    let mut sys = AudioSystem::new(prefs, 1, 1);
    sys.set_output_rate(RATE);
    for id in assets.waves.keys() {
        sys.create_sound(*id, assets).expect("wave caches");
    }
    // The camera a few metres behind and above the player.
    sys.set_listener(Listener {
        pos: Vec3::new(0.0, -3.0, 2.0),
        heading: 0.0,
    });
    let body = Vec3::new(0.0, 0.0, 1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let frames = (seconds * f64::from(rate)) as usize;
    let mut mix = vec![0.0f32; frames * 2];
    let mut next = 0;
    let picked: Vec<_> = match only {
        Some(i) => vec![sounds[i]],
        None => sounds.to_vec(),
    };
    let mut f = 0;
    while f < frames {
        let now = f as f64 / f64::from(rate);
        while next < picked.len() && picked[next].0 <= now {
            let (_, object, hook) = picked[next];
            sys.set_emitter(if object == PLAYER {
                Emitter::own(Some(PLAYER))
            } else {
                Emitter::object(STAFF)
            });
            match hook {
                Hook::Wave(id) => sys.play_wave(id, body),
                Hook::Tweaked(id, p, v) => sys.play_wave_tweaked(id, body, p, 0.0, v),
                Hook::Table(stype) => sys.play_from_table(stable, stype, body, assets),
            }
            next += 1;
        }
        sys.update_stage(LocalTime(now));
        let n = BLOCK.min(frames - f);
        if style == SoundStyle::Enhanced {
            sys.mix_device(&mut mix[2 * f..2 * (f + n)], 2);
        } else {
            sys.mix(&mut mix[2 * f..2 * (f + n)]);
        }
        f += n;
    }
    (mix, sys.stage().stats)
}

/// Wielding the staff: its 148 spells land at once and their sounds stay under full scale.
#[test]
fn a_burst_of_spell_landings_stays_under_full_scale() {
    let s = pyreal_dat::testing::open_store_or_fail();
    let mut assets = DatAssets::default();
    let (sounds, stable) = burst(&s, &mut assets);
    assert!(
        sounds.len() > 100,
        "the burst has its sounds: {}",
        sounds.len()
    );
    let table_waves: Vec<DataId> = assets
        .tables
        .values()
        .flat_map(|t| {
            t.nodes
                .iter()
                .flat_map(|n| n.data.iter().map(|r| r.sound_id))
        })
        .collect();
    let hook_waves: Vec<DataId> = sounds
        .iter()
        .filter_map(|(_, _, h)| match h {
            Hook::Wave(id) | Hook::Tweaked(id, _, _) => Some(*id),
            Hook::Table(_) => None,
        })
        .collect();
    load_waves(&s, &mut assets, table_waves.into_iter().chain(hook_waves));

    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for (_, o, h) in &sounds {
        let who = if *o == PLAYER { "player" } else { "staff" };
        *kinds.entry(format!("{who} {h:?}")).or_default() += 1;
    }
    let span = sounds.last().map_or(0.0, |x| x.0);
    println!("{} sounds over {span:.2} s: {kinds:?}", sounds.len());

    let seconds = span + 4.0;
    let (mix, stats) = render(
        &sounds,
        stable,
        &assets,
        None,
        seconds,
        SoundStyle::Enhanced,
    );
    let (peak, loudest, over) = measure(&mix);
    println!("{stats:?}");
    let (original, _) = render(
        &sounds,
        stable,
        &assets,
        None,
        seconds,
        SoundStyle::Original,
    );
    let (o_peak, o_loudest, o_over) = measure(&original);
    println!(
        "original: peak {o_peak:.3}, loudest 400 ms {o_loudest:.1} dBFS, {:.2}% past full scale",
        o_over * 100.0
    );
    println!(
        "burst: peak {peak:.3} ({:.1} dBFS), loudest 400 ms {loudest:.1} dBFS, {:.2}% of samples past full scale",
        20.0 * log10(f64::from(peak.max(1e-9))),
        over * 100.0
    );
    let (one, _) = render(&sounds, stable, &assets, Some(0), 4.0, SoundStyle::Enhanced);
    let (one_peak, one_loudest, _) = measure(&one);
    println!(
        "one sound: peak {one_peak:.3} ({:.1} dBFS), loudest 400 ms {one_loudest:.1} dBFS",
        20.0 * log10(f64::from(one_peak.max(1e-9)))
    );
    if let Some(dir) = std::env::var_os("PYREAL_BURST_WAV") {
        let dir = std::path::PathBuf::from(dir);
        write_wav(&dir.join("spell-burst.wav"), &mix);
        write_wav(&dir.join("one-sound.wav"), &one);
    }
    assert!(peak <= CEILING, "the burst peaked at {peak}");
    assert!(
        loudest < one_loudest + 12.0,
        "the burst ({loudest:.1} dBFS) is far louder than one of its sounds ({one_loudest:.1} dBFS)"
    );
}
