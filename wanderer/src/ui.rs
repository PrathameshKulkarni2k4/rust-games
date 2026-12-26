//! The mission state and the HUD: title card, live HUD, pause, and the two end
//! cards.

use bevy::prelude::*;
use bevy::text::FontSize;

use crate::car::Car;
use crate::config::*;
use crate::perf::Perf;
use crate::police::Wanted;
use crate::shared::{GameSet, Mode};

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum RunState {
    Title,
    Playing,
    Paused,
    Won,
    Lost,
    /// Out of attempts: the session is over.
    Summary,
}

#[derive(Resource)]
pub struct Progress {
    pub collected: u32,
    pub total: u32,
    pub message: String,
    pub time_left: f32,
    /// Seconds since the run started. Shown instead of a countdown.
    pub elapsed: f32,
    pub state: RunState,
    pub best_time: f32,
    /// Attempts left in this session.
    pub attempts_left: u32,
    /// Runs finished this session.
    pub runs_played: u32,
    /// Shards collected across the whole session.
    pub shards_session: u32,
    /// Best single run this session.
    pub best_run: u32,
    /// Set once a finished run has had its consequences applied.
    pub run_settled: bool,
    /// Cash banked this session.
    pub cash: u32,
    /// Rank of the last finished run.
    pub rank: char,
    /// Best rank ever, from the save file.
    pub best_rank: char,
}

impl Progress {
    pub fn new() -> Self {
        Progress {
            collected: 0,
            total: MAX_SHARDS as u32,
            message: String::from("Five shards, somewhere in the city. There is a car."),
            time_left: MISSION_TIME,
            elapsed: 0.0,
            state: RunState::Title,
            best_time: crate::save::load().best_time,
            best_rank: crate::save::load().best_rank,
            attempts_left: ATTEMPTS,
            runs_played: 0,
            shards_session: 0,
            best_run: 0,
            run_settled: false,
            cash: 0,
            rank: 'D',
        }
    }
}

#[derive(Component)]
pub struct Hud;

pub fn playing(progress: Res<Progress>) -> bool {
    progress.state == RunState::Playing
}

/// Applies the consequences of a finished run exactly once: attempts spent,
/// shards banked, best time recorded, and the session ended if that was the last
/// attempt. One authority, so no system can double-count.
pub fn settle_run(mut progress: ResMut<Progress>) {
    if progress.run_settled {
        return;
    }
    if !matches!(progress.state, RunState::Won | RunState::Lost) {
        return;
    }

    progress.run_settled = true;
    progress.runs_played += 1;
    progress.shards_session += progress.collected;
    progress.best_run = progress.best_run.max(progress.collected);
    progress.attempts_left = progress.attempts_left.saturating_sub(1);

    progress.cash += progress.collected * CASH_PER_SHARD;
    progress.rank = crate::save::rank_for(
        progress.collected,
        progress.total,
        progress.time_left,
    );

    // a finished run can set two records: fastest clean time, and best rank
    let mut record = crate::save::load();
    let mut changed = false;

    if progress.state == RunState::Won && progress.time_left > record.best_time {
        record.best_time = progress.time_left;
        progress.best_time = record.best_time;
        changed = true;
    }
    if crate::save::rank_value(progress.rank) > crate::save::rank_value(record.best_rank) {
        record.best_rank = progress.rank;
        progress.best_rank = record.best_rank;
        changed = true;
    }
    if changed {
        crate::save::store(record);
    }

    if progress.attempts_left == 0 {
        progress.state = RunState::Summary;
    }
}

/// The clock still runs - the rank is partly a speed score - but running out of
/// time no longer ends a run. Wandering is the point; a countdown punishes it.
pub fn tick_mission(time: Res<Time>, mut progress: ResMut<Progress>) {
    if progress.state != RunState::Playing {
        return;
    }
    progress.elapsed += time.delta_secs();
    progress.time_left = (progress.time_left - time.delta_secs()).max(0.0);
}

pub fn update_hud(
    mode: Res<Mode>,
    progress: Res<Progress>,
    wanted: Res<Wanted>,
    perf: Res<Perf>,
    cars: Query<&Car>,
    mut texts: Query<&mut Text, With<Hud>>,
) {
    let speed = cars
        .single()
        .map(|car| (car.speed.abs() * 3.6) as i32)
        .unwrap_or(0);

    let record = if progress.best_time > 0.0 {
        format!("best {:.0}s", progress.best_time)
    } else {
        String::from("no clean run yet")
    };

    let body = match progress.state {
        RunState::Title => format!(
            "WANDERER v{}\n\n\
             A city, a car, five shards, and {:.0} seconds.\n\
             Speed builds heat. Heat brings patrols. Being caught costs {}s.\n\n\
             WASD      walk / drive\n\
             SPACE     jump\n\
             F         enter or leave the car\n\
             ESC       pause\n\
             M         mute everything\n\n\
             {record}\n\n\
             PRESS SPACE TO START",
            env!("CARGO_PKG_VERSION"),
            MISSION_TIME,
            BUST_PENALTY as i32
        ),
        RunState::Playing => {
            let line = match *mode {
                Mode::OnFoot => String::from("on foot — F to enter the car"),
                Mode::Driving => format!("driving — {speed} km/h — F to get out"),
            };
            let stars = match wanted.level() {
                0 => String::from("none"),
                level => "*".repeat(level as usize),
            };
            format!(
                "WANDERER v{}   {}/{} shards   wanted: {}   attempts {}   ${}   rank {}\n{:.0} fps  {:.1} ms  {}   {}\n{}\n{}\nWASD   SPACE jump   F car   M map   F1 quality   ESC pause   N mute",
                env!("CARGO_PKG_VERSION"),
                progress.collected,
                progress.total,
                stars,
                progress.attempts_left,
                progress.cash,
                progress.rank,
                perf.fps,
                perf.frame_ms,
                perf.grade(),
                record,
                line,
                progress.message
            )
        }
        RunState::Paused => format!("PAUSED\n\n{}\n\nESC to resume", progress.message),
        RunState::Won => format!(
            "ALL FIVE SHARDS\n\nRank {}   +${}\nFound in {:.0}s.\n\nAttempts left: {}\nPRESS R FOR ANOTHER RUN",
            progress.rank,
            progress.collected * CASH_PER_SHARD,
            progress.elapsed,
            progress.attempts_left
        ),
        RunState::Lost => format!(
            "TIME UP\n\nThe city wins.\n\nAttempts left: {}\nPRESS R FOR ANOTHER RUN",
            progress.attempts_left
        ),
        RunState::Summary => format!(
            "SESSION OVER\n\n\
             Runs played      {}\n\
             Shards collected {}\n\
             Best single run  {}/{}\n\
             Cash banked      ${}\n\
             Best clean time  {:.0}s   best rank {}\n\n\
             PRESS R TO START A NEW SESSION",
            progress.runs_played,
            progress.shards_session,
            progress.best_run,
            progress.total,
            progress.cash,
            progress.best_time,
            progress.best_rank
        ),
    };

    for mut text in &mut texts {
        *text = Text::new(body.clone());
    }
}

pub fn hud_font(size: f32) -> TextFont {
    TextFont {
        font_size: FontSize::Px(size),
        ..default()
    }
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Progress::new())
            .add_systems(
                Update,
                (tick_mission, settle_run).chain().in_set(GameSet::Rules),
            )
            .add_systems(Update, update_hud.in_set(GameSet::Ui));
    }
}
