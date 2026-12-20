//! Every tunable number in the cellar, in one place.

pub const MAP_W: i32 = 45;
pub const MAP_H: i32 = 31;
pub const TILE: f32 = 20.0;

pub const START_OIL: i32 = 80;
pub const OIL_PER_JAR: i32 = 25;
pub const LAMP_COST: i32 = 20;
pub const WIDE_LAMP_COST: i32 = 35;
pub const WIDE_LAMP_RADIUS: i32 = 5;
/// Every third cellar hides a vault: one cache worth much more than a jar.
pub const VAULT_OIL: i32 = 60;
pub const VAULT_EVERY: u32 = 3;
pub const LAMP_RADIUS: i32 = 3;
pub const RELIC_STEP_COST: i32 = 2;

pub const SHADOW_INTERVAL: f32 = 0.30;
pub const SHADOW_HP: i32 = 3;
pub const HUNTER_HP: i32 = 2;
/// Starting oil for easy / normal / hard, chosen on the title screen.
pub const DIFFICULTY_OIL: [i32; 3] = [100, 80, 60];

pub const ROOM_COUNT: i32 = 9;
pub const MAX_JARS: usize = 5;
pub const MAX_SHADOWS: usize = 3;

pub const SEED: u64 = 0x5EED_1234_ABCD_9876;
