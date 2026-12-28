//! Falling Trees Physics by Phillip (MIT), standalone Horizon native mod connecting to `physblock::api`.

mod find;

use find::{Cell, Found, Look, Rules};
use mod_api::{
    self, BlockShapeKind, BlockState, BlockUpdateFlags, Hooks, Host, LevelRef, Registrar,
    RegistrationContext, ServerHost,
};
use physblock::api::{self, State as BlockProps, bodies};
use std::collections::{HashMap, HashSet};
use std::ops::{Add, Sub};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct IVec3 {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl IVec3 {
    pub const ZERO: Self = Self::new(0, 0, 0);
    pub const Y: Self = Self::new(0, 1, 0);
    pub const NEG_Y: Self = Self::new(0, -1, 0);
    pub const X: Self = Self::new(1, 0, 0);
    pub const NEG_X: Self = Self::new(-1, 0, 0);
    pub const Z: Self = Self::new(0, 0, 1);
    pub const NEG_Z: Self = Self::new(0, 0, -1);

    pub const fn new(x: i32, y: i32, z: i32) -> Self { Self { x, y, z } }
    pub const fn from_array(a: [i32; 3]) -> Self { Self { x: a[0], y: a[1], z: a[2] } }
    pub const fn to_array(self) -> [i32; 3] { [self.x, self.y, self.z] }
    pub const fn abs(self) -> Self { Self::new(self.x.abs(), self.y.abs(), self.z.abs()) }
    pub const fn element_sum(self) -> i32 { self.x + self.y + self.z }
}

impl Add for IVec3 {
    type Output = Self;
    fn add(self, r: Self) -> Self { Self::new(self.x + r.x, self.y + r.y, self.z + r.z) }
}
impl Sub for IVec3 {
    type Output = Self;
    fn sub(self, r: Self) -> Self { Self::new(self.x - r.x, self.y - r.y, self.z - r.z) }
}

enum Job {
    Broken { pos: IVec3, before: BlockState, from: [f64; 3], mushroom: bool },
}

struct Push {
    body: u64,
    linear: [f64; 3],
    angular: [f64; 3],
    ticks: u32,
}

static JOBS: Mutex<Vec<(String, Job)>> = Mutex::new(Vec::new());
static PUSHES: Mutex<Vec<(String, Push)>> = Mutex::new(Vec::new());
static ANY: AtomicBool = AtomicBool::new(false);

fn jobs() -> std::sync::MutexGuard<'static, Vec<(String, Job)>> { JOBS.lock().unwrap_or_else(|e| e.into_inner()) }
fn pushes() -> std::sync::MutexGuard<'static, Vec<(String, Push)>> { PUSHES.lock().unwrap_or_else(|e| e.into_inner()) }

fn default_rules(mushroom: bool) -> Rules {
    Rules {
        max: if mushroom { 200 } else { 2000 },
        destroy_leaves: false,
        one_block_break: false,
        corners: true,
        diagonal_leaves: true,
        corner_leaves: false,
        count_leaves: true,
        diagonal_stems: true,
        corner_stems: false,
        diagonal_caps: true,
        corner_caps: false,
    }
}

struct World<'a> {
    host: &'a dyn Host,
    level: LevelRef,
    known: HashMap<BlockState, Cell>,
}

impl<'a> World<'a> {
    fn new(host: &'a dyn Host, level: LevelRef) -> Self {
        Self { host, level, known: HashMap::new() }
    }
}

fn cell_of(host: &dyn Host, state: BlockState) -> Cell {
    let tag = |t: &str| host.block_in_tag(state.block(), t).unwrap_or(false);
    let text = host.block_state_string(state).unwrap_or_default();
    let st = BlockProps::new(&text);
    Cell {
        log: tag("fallingtrees:logs"),
        leaf: tag("fallingtrees:leaves"),
        side_attach: tag("fallingtrees:side_attached"),
        top_attach: tag("fallingtrees:top_attached"),
        side_hang: tag("fallingtrees:side_hanging"),
        stem: tag("fallingtrees:mushroom_stems"),
        cap: tag("fallingtrees:mushroom_caps"),
        breaks: tag("fallingtrees:break_on_fall"),
        air: tag("minecraft:air") || matches!(st.id(), "" | "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"),
        persistent: st.is("persistent"),
        distance: st.number("distance").and_then(|n| u8::try_from(n).ok()),
    }
}

impl Look for World<'_> {
    fn cell(&mut self, p: IVec3) -> Cell {
        let Some(state) = self.level.block_state(self.host, p.to_array()) else {
            return Cell { air: true, ..Cell::default() };
        };
        let host = self.host;
        *self.known.entry(state).or_insert_with(|| cell_of(host, state))
    }

    fn solid(&mut self, p: IVec3) -> bool {
        let Some(state) = self.level.block_state(self.host, p.to_array()) else { return false };
        self.level.block_shape(self.host, state, p.to_array(), BlockShapeKind::Collision).is_some_and(|b| !b.is_empty())
    }
}

fn away(tree: IVec3, from: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let dx = f64::from(tree.x) + 0.5 - from[0];
    let dz = f64::from(tree.z) + 0.5 - from[2];
    let len = (dx * dx + dz * dz).sqrt();
    let dir = if len > 1e-6 { [dx / len, 0.0, dz / len] } else { [1.0, 0.0, 0.0] };
    (dir, [dir[2], 0.0, -dir[0]])
}

fn fell(host: &mut dyn ServerHost, dim: &str, level: LevelRef, start: IVec3, gone: &[IVec3], mushroom: bool) -> Option<u64> {
    let Found { blocks, breaking } = {
        let mut w = World::new(&*host, level);
        let search = if mushroom { find::mushroom } else { find::tree };
        search(&mut w, start, gone, default_rules(mushroom))?
    };
    let every = (breaking.len() / 20).max(8);
    let air = host.block_state_id("minecraft:air")?;
    for (i, p) in breaking.iter().enumerate() {
        for stack in level.block_drops(host, p.to_array(), None, None).ok().flatten().unwrap_or_default() {
            let _ = level.pop_resource(host, p.to_array(), stack);
        }
        if i % every == 0 {
            let _ = level.destroy_block(host, p.to_array(), false, None, false);
        } else {
            let _ = level.set_block(host, p.to_array(), air, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::SUPPRESS_DROPS);
        }
    }
    let cells: Vec<[i32; 3]> = blocks.iter().map(|p| p.to_array()).collect();
    let body = bodies::assemble(host, dim, &cells)?;
    let leaves: HashSet<[i32; 3]> = bodies::body_cells(dim, body)
        .into_iter()
        .filter(|(_, s)| host.block_in_tag(s.block(), "fallingtrees:leaves").unwrap_or(false))
        .map(|(c, _)| c)
        .collect();
    if !leaves.is_empty() {
        bodies::make_brittle(dim, body, |c| leaves.contains(&c));
    }
    Some(body)
}

#[derive(Default)]
struct FallingTrees;

#[mod_api::horizon_mod]
impl Hooks for FallingTrees {
    fn register(&self, _r: &mut dyn Registrar, _cx: &RegistrationContext) {
        bodies::on_tick(|_host, b| {
            let dim = b.dimension;
            pushes().retain_mut(|(d, p)| {
                if d != dim {
                    return true;
                }
                let (mass, Some(center)) = (b.mass(p.body).max(0.0).sqrt(), b.center_of_mass(p.body)) else {
                    return false;
                };
                let linear = [p.linear[0] * mass, p.linear[1] * mass, p.linear[2] * mass];
                let angular = [p.angular[0] * mass, p.angular[1] * mass, p.angular[2] * mass];
                b.push(p.body, linear, center);
                b.twist(p.body, angular);
                p.ticks -= 1;
                p.ticks > 0
            });
        });
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut mod_api::BreakBlockEvent<'_>) -> mod_api::Flow {
        let pos = IVec3::from_array(event.pos);
        if bodies::in_plot(pos.x, pos.z) {
            return mod_api::Flow::Continue;
        }
        let Some(player) = host.players().acting_player() else { return mod_api::Flow::Continue };
        if player.entity().is_shift_key_down(&*host) == Some(true) {
            return mod_api::Flow::Continue;
        }
        let (Some(level), Some(from)) = (player.level(host), player.entity().position(&*host)) else {
            return mod_api::Flow::Continue;
        };
        let Some(dim) = level.dimension().id(&*host).map(|d| d.to_string()) else {
            return mod_api::Flow::Continue;
        };
        let Some(before) = level.block_state(&*host, pos.to_array()) else {
            return mod_api::Flow::Continue;
        };
        let mut w = World::new(&*host, level);
        let c = w.cell(pos + IVec3::Y);
        if c.log || c.stem {
            jobs().push((dim, Job::Broken { pos, before, from, mushroom: c.stem && !c.log }));
            ANY.store(true, Relaxed);
        }
        mod_api::Flow::Continue
    }

    fn level_tick_pre(&self, host: mod_api::HostSide, _event: &mut mod_api::LevelTickPreEvent) {
        let mod_api::HostSide::Server(host) = host else { return };
        if !ANY.load(Relaxed) {
            return;
        }
        let dim = host.dimension().to_owned();
        let Some(level) = api::level_of(&*host, &dim) else { return };
        let mine: Vec<Job> = {
            let mut all = jobs();
            let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|(d, _)| *d == dim);
            *all = rest;
            mine.into_iter().map(|(_, j)| j).collect()
        };
        for job in mine {
            let Job::Broken { pos, before, from, mushroom } = job;
            if level.block_state(&*host, pos.to_array()) == Some(before) {
                continue;
            }
            let start = pos + IVec3::Y;
            if let Some(body) = fell(host, &dim, level, start, &[pos], mushroom) {
                let (dir, spin) = away(start, from);
                let force = 2.0;
                pushes().push((dim.clone(), Push {
                    body,
                    linear: [dir[0] * force, dir[1] * force, dir[2] * force],
                    angular: [spin[0] * force, spin[1] * force, spin[2] * force],
                    ticks: 2,
                }));
            }
        }
        if jobs().is_empty() && pushes().is_empty() {
            ANY.store(false, Relaxed);
        }
    }
}
