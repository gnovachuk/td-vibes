//! The enemy catalog: kinds, their base stats, and their durability-layer
//! templates. Pure data.

use serde::Deserialize;

/// One durability layer wrapped around an enemy's body. Outer layers absorb
/// all damage until they break; overflow never carries through. This is the
/// per-wave difficulty ramp: later waves add layers instead of inflating HP,
/// and coins only drop on final death, so tougher enemies never pay more.
#[derive(Clone, Copy)]
pub enum Layer {
    /// Balloon-style casing: popping it reveals a faster core (see
    /// `systems::SHELL_POP_SURGE`).
    Shell { hp: i32 },
    /// Armor: every non-piercing hit is reduced by `mitigation` (min 1
    /// damage). Piercing shots (snipers, the coin strike) ignore it.
    Plate { hp: i32, mitigation: i32 },
}

impl Layer {
    pub fn hp(self) -> i32 {
        match self {
            Layer::Shell { hp } | Layer::Plate { hp, .. } => hp,
        }
    }
}

/// Boss armor soaks a little off every non-piercing hit. Kept low because
/// base towers do small per-hit damage (so higher values floor most shots to
/// 1 and wall a sniper-less board); piercing shots still ignore it entirely.
const BOSS_PLATE_MITIGATION: i32 = 1;

/// The boss's multi-phase stack, distributed from its per-level HP: `plates`
/// armor plates (15% each) that reward piercing damage form the outer rings,
/// then two shells (10% each) whose pops surge its speed, then the body keeps
/// the rest. Fewer plates means fewer rings and a bigger (unmitigated) body,
/// so a level can dial the boss's armor wall down. Returns `(body_hp,
/// layers)` with layers ordered innermost first (outermost is popped last).
pub fn boss_layers(total_hp: i32, plates: usize) -> (i32, Vec<Layer>) {
    let plate_hp = (total_hp as f32 * 0.15) as i32;
    let shell_hp = (total_hp as f32 * 0.10) as i32;
    let body_hp = total_hp - plates as i32 * plate_hp - 2 * shell_hp;
    let mut layers = vec![
        Layer::Shell { hp: shell_hp },
        Layer::Shell { hp: shell_hp },
    ];
    for _ in 0..plates {
        layers.push(Layer::Plate { hp: plate_hp, mitigation: BOSS_PLATE_MITIGATION });
    }
    (body_hp, layers)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
pub enum EnemyKind {
    Basic,
    Runner,
    Brute,
    /// A crystalline walker that shatters into two [`EnemyKind::Shard`]s on
    /// death (see `systems::start_death`). Debuts on Frozen Reach.
    Shardling,
    /// The fast splinters a Shardling leaves behind. Never in wave files.
    Shard,
    /// A 1-HP drone that marches in dense packs. One projectile kills
    /// exactly one; a Tesla chain deletes half the pack — the Neon
    /// District's whole economy of threat. Never gains wave layers.
    Mote,
    /// Flickers out of phase on a cycle (see `systems::phase_cycle`):
    /// while phased, towers won't target it and projectiles already in
    /// flight whiff. Tesla bolts always connect. Debuts in Neon District.
    Phase,
    /// Final-wave titan. HP/speed come from [`crate::gameplay::level::LevelDef`];
    /// the catalog values below are only fallbacks for size / nexus / coins.
    Boss,
}

#[derive(Clone, Copy)]
pub struct EnemySpec {
    pub hp: i32,
    pub speed: f32,
    pub size: f32,
    /// Damage dealt to the nexus when this enemy reaches the path end.
    pub nexus_damage: i32,
    /// Coins dropped on death.
    pub coins: usize,
}

const BASIC_ENEMY: EnemySpec = EnemySpec {
    hp: 3,
    speed: 80.0,
    size: 24.0,
    nexus_damage: 2,
    coins: 5,
};

const RUNNER_ENEMY: EnemySpec = EnemySpec {
    hp: 2,
    speed: 150.0,
    size: 18.0,
    nexus_damage: 1,
    coins: 3,
};

const BRUTE_ENEMY: EnemySpec = EnemySpec {
    hp: 12,
    speed: 45.0,
    size: 32.0,
    nexus_damage: 5,
    coins: 12,
};

// A Shardling is really "7 HP now, 2x2 HP on a delay": killing the walker is
// only two-thirds of the job, which punishes a single unsupported choke.
const SHARDLING_ENEMY: EnemySpec = EnemySpec {
    hp: 7,
    speed: 65.0,
    size: 27.0,
    nexus_damage: 3,
    coins: 6,
};

const SHARD_ENEMY: EnemySpec = EnemySpec {
    hp: 2,
    speed: 140.0,
    size: 14.0,
    nexus_damage: 1,
    coins: 2,
};

// One coin, one hit point, one bite of a chain: motes only matter in bulk,
// and the wave files send them in floods. Fast enough that thinning the
// pack per-shot (Basic towers) loses the race on long spawn trains.
const MOTE_ENEMY: EnemySpec = EnemySpec {
    hp: 1,
    speed: 95.0,
    size: 13.0,
    nexus_damage: 1,
    coins: 1,
};

// The phase cycle (1.2s solid, 0.8s gone) means projectile towers get ~60%
// uptime against it at best — and any shot mid-flight when it blinks is
// wasted. Tesla ignores the cycle entirely.
const PHASE_ENEMY: EnemySpec = EnemySpec {
    hp: 6,
    speed: 70.0,
    size: 23.0,
    nexus_damage: 2,
    coins: 7,
};

/// Defaults for size / loot. Per-level HP and speed are applied in
/// [`super::spawn_enemy`] from the selected
/// [`crate::gameplay::level::LevelDef`].
const BOSS_ENEMY: EnemySpec = EnemySpec {
    hp: 1,
    speed: 30.0,
    size: 52.0,
    // Unused: a boss reaching the nexus destroys it outright (`follow_path`).
    nexus_damage: 0,
    coins: 40,
};

impl EnemyKind {
    pub fn spec(self) -> &'static EnemySpec {
        match self {
            EnemyKind::Basic => &BASIC_ENEMY,
            EnemyKind::Runner => &RUNNER_ENEMY,
            EnemyKind::Brute => &BRUTE_ENEMY,
            EnemyKind::Shardling => &SHARDLING_ENEMY,
            EnemyKind::Shard => &SHARD_ENEMY,
            EnemyKind::Mote => &MOTE_ENEMY,
            EnemyKind::Phase => &PHASE_ENEMY,
            EnemyKind::Boss => &BOSS_ENEMY,
        }
    }

    /// The layer this kind gains per wave-scaling step: light kinds wrap in
    /// shells, the Brute bolts on armor. Shards stay plain (they already are
    /// the "inside" of a Shardling), and the boss carries its own fixed
    /// stack ([`boss_layers`]).
    pub fn wave_layer(self) -> Option<Layer> {
        match self {
            EnemyKind::Basic => Some(Layer::Shell { hp: 3 }),
            EnemyKind::Runner => Some(Layer::Shell { hp: 2 }),
            EnemyKind::Shardling => Some(Layer::Shell { hp: 4 }),
            EnemyKind::Brute => Some(Layer::Plate { hp: 6, mitigation: 2 }),
            EnemyKind::Phase => Some(Layer::Shell { hp: 2 }),
            // Motes must stay one-hit-kills or the chain math dies with them.
            EnemyKind::Mote | EnemyKind::Shard | EnemyKind::Boss => None,
        }
    }
}
