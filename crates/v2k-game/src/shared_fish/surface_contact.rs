//! Fish `11AD0 -> D7F0/D860 -> 141D0` terrain and water phases.
//!
//! A fish keeps state `0x10000`, so the late walk runs both phases on it as on
//! any body: the oriented model against terrain (`D7F0`: style `+10`, then
//! `141D0(..., 0x7FFFFFFF, 2, 1)`), then `129B0`'s whole-body classifier,
//! whose above-to-intersecting edge runs `D860` (style `+14`, then
//! `141D0(..., 0, 5, 0)`) and its entry burst. Every style a fish holds has a
//! null `+14`, and a null `+10` except Shark Attack's (`4C7D20`), which is
//! `C690`: `AC60`'s reselection, as a hit's `+28` runs it. The living
//! (`4C7930`, `4C79C0`, `4C7DF8`, `4C7E40`, `4C7A50`, `4C7A98`, `4C7618`,
//! `4C7660`, `4C7E88`), quiet-death (`4C7420`), class12 (`4C7ED0`) and
//! class1/class63 (`4C7150`/`4C7198`) styles were read from the exe.

use super::death::SharedFishDeathBlock;
use crate::{
    class49_terminal::{Class49TerminalFrame, Class49WorldContext},
    entity_collision_state::{active_model_slot_from_state_flags, RetailRuntimeValue},
    flying_surface_contact::{
        resolve_null_hook_flying_surface, surface_bits, FlyingSurfaceContactBlock,
        FlyingSurfaceContactOutcome,
    },
    intro2_contacts::Intro2ContactFrame,
    live_actor_checked_damage::LiveActorDeathResult,
    native_actor_capture::pair::PlayingPlayerContact,
};

/// A fish death's scheduler suffix: a dying shark's class12 keeps ticking under
/// its fresh owner; any other death retires the fish's owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SharedFishSurfaceDeath {
    pub(crate) dying_shark: Option<super::SharedFishOwner>,
}

pub type SharedFishSurfaceContactBlock =
    FlyingSurfaceContactBlock<SharedFishDeathBlock, SharedFishSurfaceDeath>;
pub type SharedFishSurfaceContactOutcome =
    FlyingSurfaceContactOutcome<SharedFishDeathBlock, SharedFishSurfaceDeath>;

const LIVING_NULL_HOOK_STYLES: [u32; 9] = [
    0x004c_7930,
    0x004c_79c0,
    0x004c_7df8,
    0x004c_7e40,
    0x004c_7a50,
    0x004c_7a98,
    0x004c_7618,
    0x004c_7660,
    0x004c_7e88,
];
pub(crate) const SHARK_ATTACK_STYLE: u32 = 0x004c_7d20;

pub fn resolve_shared_fish_surface_contact(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    playing: Option<PlayingPlayerContact<'_>>,
) -> SharedFishSurfaceContactOutcome {
    let mut committed = false;
    match resolve(frame, id, playing, &mut committed) {
        Ok(outcome) => outcome,
        Err(reason) => {
            if committed {
                frame
                    .actor_tasks
                    .park_native_contact_prefix(frame.entities, id);
            }
            FlyingSurfaceContactOutcome::Blocked {
                reason,
                committed_prefix: committed,
            }
        }
    }
}

/// The fish's whole 11AD0: the solid/water phases, then 12CF0's static scan.
/// An admitted surface keeps its entry model for the static phase, as the
/// flyers' does; an ineligible one leaves the scan its own admission.
pub fn resolve_shared_fish_contacts(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    mut playing: Option<PlayingPlayerContact<'_>>,
) -> (
    SharedFishSurfaceContactOutcome,
    Option<crate::native_ground_actor::contact::NativeGroundContactOutcome>,
) {
    use crate::native_ground_actor::contact::{
        resolve_shared_fish_static_contact_continuation_with_playing,
        resolve_shared_fish_static_contact_with_playing,
    };
    let entry_model_id = frame
        .entities
        .iter_all()
        .find(|e| e.id == id)
        .and_then(|e| match e.collision.state_flags_at_0x08.masked(0x6000) {
            RetailRuntimeValue::Known(bits) => {
                e.model_in_slot(active_model_slot_from_state_flags(bits))
            }
            RetailRuntimeValue::Unresolved => None,
        });
    let surface = resolve_shared_fish_surface_contact(
        frame,
        id,
        playing.as_mut().map(PlayingPlayerContact::reborrow),
    );
    let static_contact = match &surface {
        FlyingSurfaceContactOutcome::Blocked { .. } => None,
        FlyingSurfaceContactOutcome::Ineligible => Some(
            resolve_shared_fish_static_contact_with_playing(frame, id, playing),
        ),
        FlyingSurfaceContactOutcome::Applied { .. } => Some(
            resolve_shared_fish_static_contact_continuation_with_playing(
                frame,
                id,
                entry_model_id.expect("admitted fish entry model"),
                playing,
            ),
        ),
    };
    (surface, static_contact)
}

fn current_style(frame: &Intro2ContactFrame<'_>, id: u32) -> Option<u32> {
    let entity = frame.entities.iter_all().find(|e| e.id == id)?;
    match entity.current_behavior_context {
        RetailRuntimeValue::Known(Some(context)) => Some(context.active_style().style_address()),
        _ => None,
    }
}

fn resolve(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    playing: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<SharedFishSurfaceContactOutcome, SharedFishSurfaceContactBlock> {
    use FlyingSurfaceContactBlock as Block;
    let entity = frame
        .entities
        .iter_all()
        .find(|e| e.id == id)
        .ok_or(Block::Runtime("allocation"))?;
    if !entity.active || !super::is_shared_fish_type(entity.entity_type) {
        return Ok(FlyingSurfaceContactOutcome::Ineligible);
    }
    let entity_type = entity.entity_type;
    // 11AD0's entry gates precede any custody.
    if surface_bits(entity, 0x8000)? == 0 || surface_bits(entity, 0x1000)? != 0 {
        return Ok(FlyingSurfaceContactOutcome::Ineligible);
    }
    match entity.collision.subject_scan_gate_at_0x70 {
        RetailRuntimeValue::Known(0) => {}
        RetailRuntimeValue::Known(_) => return Ok(FlyingSurfaceContactOutcome::Ineligible),
        RetailRuntimeValue::Unresolved => return Err(Block::Runtime("subject +70")),
    }
    let model_id = entity
        .model_in_slot(active_model_slot_from_state_flags(surface_bits(
            entity, 0x6000,
        )?))
        .ok_or(Block::Runtime("entry model"))?;
    let model = frame
        .resources
        .global_model(model_id)
        .ok_or(Block::Runtime("entry model"))?;
    if model.collision_radius_raw == 0
        || surface_bits(entity, 0x8800_0000)? != 0
        || surface_bits(entity, 0x10000)? == 0
    {
        return Ok(FlyingSurfaceContactOutcome::Ineligible);
    }
    if frame.actor_tasks.shared_fish_has_pending_prefix(id) {
        return Err(Block::Runtime("pending actor/contact prefix"));
    }
    if !super::allocation_authenticates(frame.entities, id) {
        return Err(Block::Runtime("native fish allocation"));
    }
    let completed_death = super::death::completed_shared_fish_death(frame.entities, id);
    let finished_auto_pilot =
        crate::class49_death::finished_terminal_hit_authenticates(frame.entities, id);
    if !frame
        .actor_tasks
        .shared_fish_completed_owner(frame.entities, id)
        && !completed_death
        && !finished_auto_pilot
    {
        return Err(Block::Runtime("completed fish task custody"));
    }
    let style = current_style(frame, id).ok_or(Block::Runtime("current style"))?;
    let entity = frame.entities.iter_all().find(|e| e.id == id).unwrap();
    let audited = LIVING_NULL_HOOK_STYLES.contains(&style)
        || style == SHARK_ATTACK_STYLE
        || (completed_death && style == crate::entity_behavior::QUIET_DEATH_STYLE.frame_address)
        || (super::dying::dying_graph(entity)
            && style == crate::actor_death::COMMON_ACTOR_DYING_ACTIVE_STYLE.frame_address)
        || (finished_auto_pilot
            && (style == crate::class49_death::NativeExplosionPolicy::Class1.style_address()
                || style == crate::class49_death::NativeExplosionPolicy::Class63.style_address()));
    if !audited {
        return Err(Block::Runtime("unaudited fish solid/water style hooks"));
    }
    let record = frame
        .resources
        .global_entity_type(entity_type as usize)
        .ok_or(Block::Runtime("type record"))?;
    let solid_sound = u16::from_le_bytes([record.raw_header[0x86], record.raw_header[0x87]]);
    let water_sound = u16::from_le_bytes([record.raw_header[0x88], record.raw_header[0x89]]);
    resolve_null_hook_flying_surface(
        frame,
        id,
        model_id,
        solid_sound,
        water_sound,
        playing,
        committed,
        |death_frame| run_fish_death(death_frame, id, entity_type),
        |scheduler, death: SharedFishSurfaceDeath| {
            scheduler.retire_shared_fish_with(id, death.dying_shark)
        },
        // Every fish style's +14 is null.
        |_, _, _, _| Ok(()),
        |frame, id, _, _, committed| {
            if current_style(frame, id) != Some(SHARK_ATTACK_STYLE) {
                return Ok(());
            }
            // C690(h, ctx, &arg) = AC60(h, *ctx): the shark reselects.
            let metadata = frame
                .entities
                .type_runtime_metadata(entity_type)
                .cloned()
                .ok_or(SharedFishDeathBlock::Metadata)?;
            *committed = true;
            let world_fx = &mut *frame.world_fx;
            crate::shared_fish_tasks::reselect_behavior(
                frame.entities,
                id,
                &metadata,
                frame.retail_tick,
                &mut || u32::from(world_fx.next_shared_retail_random_u16()),
            )
            .map_err(|_| SharedFishDeathBlock::Runtime("Shark Attack C690 selection"))?;
            let owner = super::SharedFishOwner::adopt(frame.entities, id)
                .map_err(|_| SharedFishDeathBlock::Runtime("reselected shark graph"))?;
            frame.actor_tasks.register_shared_fish(owner);
            Ok(())
        },
    )
}

/// 15040's death for a collision packet: 10C10's quiet death, or BAF0's
/// class1/class63 terminal for the exploding swimmers.
pub(crate) fn run_fish_death(
    frame: Class49TerminalFrame<'_>,
    id: u32,
    entity_type: u32,
) -> Result<LiveActorDeathResult<SharedFishSurfaceDeath>, SharedFishDeathBlock> {
    let result = if super::explodes(entity_type) {
        super::death::run_exploding_fish_death(frame, id)?
    } else {
        let Class49WorldContext::Playing { scheduler, .. } = &frame.world else {
            return Err(SharedFishDeathBlock::Runtime("fish death scheduler"));
        };
        let result = super::death::begin_shared_fish_standard_death(
            frame.entities,
            id,
            frame.world_fx,
            scheduler,
        )?;
        let dying_shark = super::dying_shark_owner(frame.entities, id);
        return Ok(LiveActorDeathResult {
            returned_nonzero: result.returned_nonzero,
            publication: result
                .publication
                .map(|()| SharedFishSurfaceDeath { dying_shark }),
        });
    };
    Ok(LiveActorDeathResult {
        returned_nonzero: result.returned_nonzero,
        publication: result
            .publication
            .map(|()| SharedFishSurfaceDeath { dying_shark: None }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entity_collision_state::{FULLY_ABOVE_SURFACE_STATE_BIT, SURFACE_STATE_MASK},
        gameplay_notifications::GameplayNotifications,
        specialized_actor_task_production::SpecializedActorTaskScheduler,
        static_damage::StaticDamageScheduler,
        whole_body_surface::WholeBodySurfaceResponse,
    };

    /// Attract row 10's resting Zebrafish (world 24, level 36), built fully
    /// above a wave that already reaches it. Its first visit past the `+70`
    /// scan gate clears `0x400000` and 141D0 scatters four class-13 particles
    /// (lab `row10-pool`: pass 3056, slots 191-194); later visits stay wet.
    #[v2k_test_support::retail_test]
    fn resting_fish_takes_the_water_entry_on_its_first_open_visit() {
        let (mut session, mut manager, mut fx) = super::super::tests::fixture(36);
        // Steady 20 ms frames: DAT_004F72CC at full rate, four scatter attempts.
        for _ in 0..64 {
            fx.advance_frame_pacing(20_000);
        }
        let id = manager
            .iter_all()
            .find(|e| e.entity_type == 62 && e.position_raw() == [-22784, 1024, -32512])
            .unwrap()
            .id;
        let entity = manager.entity_mut(id).unwrap();
        entity.collision.subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(20000);
        entity
            .collision
            .state_flags_at_0x08
            .overwrite(SURFACE_STATE_MASK, FULLY_ABOVE_SURFACE_STATE_BIT);
        let mut tasks = SpecializedActorTaskScheduler::default();
        assert!(tasks.adopt_shared_fish(&manager) > 0);
        let mut static_damage = StaticDamageScheduler::new();
        let mut notifications = GameplayNotifications::new();
        let mut run = |manager: &mut crate::entity::EntityManager,
                       fx: &mut crate::world_fx::WorldFx| {
            resolve_shared_fish_surface_contact(
                &mut Intro2ContactFrame {
                    entities: manager,
                    resources: &mut session.cache,
                    world_fx: fx,
                    static_damage: &mut static_damage,
                    notifications: &mut notifications,
                    actor_tasks: &mut tasks,
                    retail_tick: 23,
                },
                id,
                None,
            )
        };
        let before = fx.particle_count();
        assert_eq!(
            run(&mut manager, &mut fx),
            FlyingSurfaceContactOutcome::Ineligible
        );
        manager
            .entity_mut(id)
            .unwrap()
            .collision
            .subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
        assert_eq!(
            run(&mut manager, &mut fx),
            FlyingSurfaceContactOutcome::Applied {
                solid_contact: false,
                collision_damage_raw: 0,
                water_entry: true,
                response: Some(WholeBodySurfaceResponse::SurfaceBurst {
                    response_selector: 6
                }),
                ring: None,
            }
        );
        assert_eq!(fx.particle_count(), before + 4);
        let fish = manager.iter_all().find(|e| e.id == id).unwrap();
        assert_eq!(
            fish.collision
                .state_flags_at_0x08
                .masked(SURFACE_STATE_MASK),
            RetailRuntimeValue::Known(0)
        );
        assert!(matches!(
            run(&mut manager, &mut fx),
            FlyingSurfaceContactOutcome::Applied {
                water_entry: false,
                ..
            }
        ));
        assert_eq!(fx.particle_count(), before + 4);
    }

    /// Attract row 10's warm demo (lab pass 10903): a Zebrafish inside a
    /// Section-10 model takes A8B0's 02CA0 on its Primary. 019C0 reverses
    /// the private record (2500-ms timer) and B/D/F's Sub-F through 424380.
    #[v2k_test_support::retail_test]
    fn a_fish_inside_a_static_model_takes_the_static_hook_and_reverses_sub_f() {
        use crate::{
            actor_task_dispatcher::ActorTaskRuntime,
            actor_task_owner::ActorTaskSlot,
            native_ground_actor::contact::{
                resolve_shared_fish_static_contact_with_playing, NativeGroundContactOutcome,
            },
        };
        let (mut session, mut manager, mut fx) = super::super::tests::fixture(36);
        let id = manager.iter_all().find(|e| e.entity_type == 62).unwrap().id;
        let mut tasks = SpecializedActorTaskScheduler::default();
        assert!(tasks.adopt_shared_fish(&manager) > 0);
        manager
            .entity_mut(id)
            .unwrap()
            .collision
            .subject_scan_gate_at_0x70 = RetailRuntimeValue::Known(0);
        let terrain = session.cache.terrain().unwrap();
        let centers: Vec<[i16; 3]> = terrain
            .cells
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.attribute != 0)
            .map(|(index, _)| {
                let x = ((index / 256) as u16 * 256 + 127) as i16;
                let z = ((index % 256) as u16 * 256 + 127) as i16;
                [x, terrain.bilinear_height_raw(x, z), z]
            })
            .collect();
        let mut static_damage = StaticDamageScheduler::new();
        let mut notifications = GameplayNotifications::new();
        let mut applied = false;
        for center in centers {
            manager.entity_mut(id).unwrap().set_position_raw(center);
            match resolve_shared_fish_static_contact_with_playing(
                &mut Intro2ContactFrame {
                    entities: &mut manager,
                    resources: &mut session.cache,
                    world_fx: &mut fx,
                    static_damage: &mut static_damage,
                    notifications: &mut notifications,
                    actor_tasks: &mut tasks,
                    retail_tick: 700,
                },
                id,
                None,
            ) {
                NativeGroundContactOutcome::Miss => {}
                NativeGroundContactOutcome::Applied(contact) => {
                    assert!(contact.crushing_damage.is_none());
                    applied = true;
                    break;
                }
                other => panic!("{center:?}: {other:?}"),
            }
        }
        assert!(applied, "world36 authors solid Section-10 models");
        let fish = manager.iter_all().find(|e| e.id == id).unwrap();
        let private = match fish.actor_task_state(ActorTaskSlot::Primary) {
            Some(ActorTaskRuntime::SharedRetarget(task)) => task.private_state(),
            Some(ActorTaskRuntime::OrdinaryType9Wander(task)) => task.private_state(),
            other => panic!("fish Primary: {other:?}"),
        };
        assert_eq!(private.direction, -1);
        assert_eq!(private.reversal_timer_ms, 2500);
        assert_eq!(
            fish.shared_fish_runtime
                .as_ref()
                .unwrap()
                .sub_f
                .reversal_raw,
            1
        );
        assert!(tasks.shared_fish_completed_owner(&manager, id));
    }
}
