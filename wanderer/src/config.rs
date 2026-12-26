//! Every tunable number in the game, in one place.
//! Change a value here and the whole game changes — nothing else to hunt down.

use bevy::prelude::*;

// ---- walking
/// Physics runs at a fixed 64 Hz, so behaviour does not change with frame rate.
pub const FIXED_HZ: f64 = 64.0;

/// Walking speed in metres per second. This is the number that decides whether
/// the walk cycle looks human: at 171 steps/min the legs can carry 2.0 m/s with
/// no foot slip, and anything faster starts to skate.
pub const WALK_SPEED: f32 = 1.4;
/// Holding shift. 4.0 m/s is a real run - the reference calls 5.0 a full run and
/// 3.0 a jog.
pub const RUN_SPEED: f32 = 4.0;
pub const JUMP_SPEED: f32 = 8.5;
pub const GRAVITY: f32 = -24.0;
/// How fast the body can pivot to face its movement, radians per second.
pub const TURN_RATE: f32 = 9.0;

// ---- movement feel, values taken from open-source character controllers
/// How quickly the body reaches walking speed, m/s^2.
pub const GROUND_ACCEL: f32 = 12.0;
/// How quickly it slows to a stop, m/s^2. Lower than acceleration on purpose:
/// stopping should feel like it costs something.
pub const GROUND_FRICTION: f32 = 10.0;
/// Steering while airborne is deliberately weak.
pub const AIR_ACCEL: f32 = 4.0;
/// Grace period to still jump after walking off a ledge, seconds.
pub const COYOTE_TIME: f32 = 0.15;
/// A jump pressed this long before landing still counts, seconds.
pub const JUMP_BUFFER: f32 = 0.10;
/// Releasing the jump key early scales the rise, for a variable-height jump.
pub const JUMP_CUT: f32 = 0.45;
pub const PLAYER_HALF: f32 = 0.45;
pub const PLAYER_HEIGHT: f32 = 1.8;

// ---- camera
/// Over-the-shoulder rig, in the spirit of a mobile battle-royale TPP: close
/// enough that you are playing the character rather than watching them.
pub const CAM_BACK_TPP: f32 = 3.4;
pub const CAM_UP_TPP: f32 = 1.85;
/// How far to the right the camera sits, so the character is off-centre.
pub const CAM_SHOULDER: f32 = 0.62;
/// The arm never gets shorter than this, or the camera ends up inside the
/// character's head. Obstructions lift it instead.
pub const CAM_MIN_ARM: f32 = 2.1;
/// Height on the body the camera looks at: chest, not feet.
pub const CAM_FOCUS_HEIGHT: f32 = 1.42;
pub const CAM_LAG_WALK: f32 = 6.0;
pub const CAM_BACK_DRIVE: f32 = 14.5;
pub const CAM_UP_DRIVE: f32 = 6.0;
pub const CAM_LAG_DRIVE: f32 = 3.5;

// ---- pickups and entering the car
pub const PICKUP_RADIUS: f32 = 1.8;
pub const ENTER_RADIUS: f32 = 3.5;

// ---- driving
pub const CAR_ACCEL: f32 = 16.0;
pub const CAR_BRAKE: f32 = 26.0;
pub const CAR_DRAG: f32 = 3.2;
pub const CAR_MAX_FORWARD: f32 = 31.0;
pub const CAR_MAX_REVERSE: f32 = 9.0;
pub const CAR_TURN: f32 = 1.9;
/// Below this fraction of top speed the car turns in tightly; above it, less.
pub const CAR_TURN_FALLOFF: f32 = 0.55;

// ---- the wanted level
pub const HEAT_GAIN: f32 = 14.0;
pub const HEAT_COOL: f32 = 4.0;
pub const HEAT_MAX: f32 = 160.0;
pub const SPEEDING: f32 = 16.0;
pub const COP_TOP_SPEED: f32 = 18.0;
pub const COP_ACCEL: f32 = 14.0;
pub const COP_TURN: f32 = 2.4;
pub const COP_CATCH: f32 = 3.2;

// ---- the city
pub const BLOCKS_PER_SIDE: i32 = 15;
pub const BLOCK: f32 = 22.0;
pub const ROAD: f32 = 9.0;
pub const PITCH: f32 = BLOCK + ROAD;
pub const WORLD_HALF: f32 = 232.5;
/// Big enough that the ground meets the horizon instead of ending in a line.
pub const GROUND_SIZE: f32 = 480.0;
pub const SEED: u64 = 0x9E37_79B9_7F4A_7C15;

// ---- road centre lines, used by cop navigation
/// Road centre lines, 16 of them for a 15-block grid. Symmetric about zero, so
/// every system that indexes this (shards, police waypoints, lamps, paint) keeps
/// working unchanged.
pub const ROAD_LINES: [f32; 16] = [
    -232.5, -201.5, -170.5, -139.5, -108.5, -77.5, -46.5, -15.5, 15.5, 46.5, 77.5, 108.5, 139.5,
    170.5, 201.5, 232.5,
];
/// Blocks along one axis in each direction, so a district is 5 blocks wide.
pub const BLOCKS_PER_DISTRICT: i32 = 5;
/// Hard cap on street lamps that actually cast light. The world is 15x15 blocks
/// now; one light per lamp would be hundreds.
pub const MAX_LAMP_LIGHTS: i32 = 14;

// ---- the mission
pub const MISSION_TIME: f32 = 150.0;
/// Attempts per session. Lose them all and the session is over.
pub const ATTEMPTS: u32 = 3;
/// Cash per shard, and the ranks that pay out.
pub const CASH_PER_SHARD: u32 = 100;
/// Seconds the clock loses when a patrol catches you. Being busted has to hurt.
pub const BUST_PENALTY: f32 = 15.0;

// ---- day and night
pub const DAY_LENGTH: f32 = 180.0;

// ---- skid marks
pub const SKID_SPEED: f32 = 13.0;
pub const SKID_INTERVAL: f32 = 0.09;
pub const SKID_LIFETIME: f32 = 7.0;
pub const MAX_SKIDS: usize = 220;

// ---- minimap
pub const MINIMAP_SIZE: f32 = 160.0;
pub const MINIMAP_MARGIN: f32 = 14.0;
/// How much of the world the minimap shows, in world units, centred on you.
pub const MAX_COPS: usize = 3;
pub const MAX_PEDS: usize = 30;
pub const MAX_SHARDS: usize = 5;

// ---- starting positions
/// At the foot of the approach, where the Lohagadwadi steps begin.
pub const PLAYER_START: Vec3 = Vec3::new(40.0, 4.0, 205.0);
pub const CAR_START: Vec3 = Vec3::new(15.5, 1.0, 7.0);

/// Road points a patrol car can appear at. The spawner picks the one furthest
/// from the player, so nobody materialises in your face.
pub const COP_SPAWNS: [Vec3; 5] = [
    Vec3::new(15.5, 1.0, -46.5),
    Vec3::new(46.5, 1.0, 15.5),
    Vec3::new(-15.5, 1.0, 46.5),
    Vec3::new(-46.5, 1.0, -15.5),
    Vec3::new(46.5, 1.0, -46.5),
];
