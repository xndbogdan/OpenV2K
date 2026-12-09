//! Native Type15/87 11AD0 surface admission and task custody.
//! Their null Search hooks run the same shared 141D0 phases as other flyers.

use crate::{
    entity::Entity,
    entity_collision_state::{active_model_slot_from_state_flags, RetailRuntimeValue},
    flying_surface_contact::resolve_null_hook_flying_surface,
    intro2_contacts::Intro2ContactFrame,
    intro2_flyers_live::Intro2FlyerSchedulerOwner,
    native_actor_capture::pair::PlayingPlayerContact,
    native_ground_actor::contact::NativeGroundContactOutcome,
};
#[cfg(test)]
use crate::{
    type60_exploding_ring::Type60ConstructionOutcome, whole_body_surface::WholeBodySurfaceResponse,
};

pub type Intro2FlyerContactBlock =
    crate::native_flying_surface_contact::NativeFlyingSurfaceContactBlock;
pub type Intro2FlyerContactOutcome =
    crate::native_flying_surface_contact::NativeFlyingSurfaceContactOutcome;

/// The complete surface/static prefix of the source 11AD0 visit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeFlyerContactOutcome {
    pub surface: Intro2FlyerContactOutcome,
    /// A Type10-family Class11 Tumble's own terrain/water/static walk.
    pub tumble: Option<crate::intro2_type10::contact::Intro2Type10ContactOutcome>,
    /// The same walk of a Type57's own Tumble.
    pub type57_tumble: Option<crate::intro2_type57::Intro2Type57ContactOutcome>,
    /// None means an earlier phase blocked or the Tumble walk owned static.
    pub static_contact: Option<NativeGroundContactOutcome>,
}

impl NativeFlyerContactOutcome {
    const INELIGIBLE: Self = Self {
        surface: Intro2FlyerContactOutcome::Ineligible,
        tumble: None,
        type57_tumble: None,
        static_contact: Some(NativeGroundContactOutcome::Ineligible),
    };

    /// A blocked source prefix cannot continue into the later active-pair scan.
    pub fn blocks_later_contacts(&self) -> bool {
        matches!(&self.surface, Intro2FlyerContactOutcome::Blocked { .. })
            || matches!(
                &self.tumble,
                Some(crate::intro2_type10::contact::Intro2Type10ContactOutcome::Blocked { .. })
            )
            || matches!(
                &self.type57_tumble,
                Some(crate::intro2_type57::Intro2Type57ContactOutcome::Blocked { .. })
            )
            || matches!(
                &self.static_contact,
                Some(NativeGroundContactOutcome::Blocked { .. })
            )
    }
}

/// Share the existing Intro2 decision matrix with ordinary native Hive children
/// and receipt-bearing ordinary Type13 and Type10-family rows: retain the entry
/// model before surface callbacks; a blocked surface skips static/pairs, an
/// ineligible surface uses static's own admission, and an admitted surface uses
/// its retained-model suffix. A blocked static skips pairs. Type13 and the
/// Type10 family keep their own 13/10/57 surface kernel, and the latter's
/// Class11 Tumble its own walk; Intro2's allocations keep the cinematic walk.
pub fn resolve_native_flyer_contacts(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
) -> NativeFlyerContactOutcome {
    resolve_native_flyer_contacts_with_playing(frame, id, None)
}

/// Playing's late walk lends its player to the same phases' terminal radials.
pub fn resolve_native_flyer_contacts_with_playing(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    mut playing: Option<PlayingPlayerContact<'_>>,
) -> NativeFlyerContactOutcome {
    let Some(entity) = frame.entities.iter_all().find(|entity| entity.id == id) else {
        return NativeFlyerContactOutcome::INELIGIBLE;
    };
    let ordinary_type13 = entity.entity_type == 13 && entity.native_type13_allocation.is_some();
    let ordinary_type10_family =
        crate::intro2_type10::Type10Profile::from_entity_type(entity.entity_type).is_some()
            && entity
                .intro2_type10_runtime
                .is_some_and(|runtime| runtime.ordinary_allocation.is_some());
    let native_type57 = entity.entity_type == 57
        && entity
            .intro2_type57_runtime
            .is_some_and(|runtime| runtime.allocation.is_some());
    if !matches!(entity.entity_type, 14 | 15 | 39 | 41 | 87 | 108)
        && !entity.is_attract_craft()
        && !native_type57
        && !ordinary_type13
        && !ordinary_type10_family
    {
        return NativeFlyerContactOutcome::INELIGIBLE;
    }
    let entry_model_id = match entity.collision.state_flags_at_0x08.masked(0x6000) {
        RetailRuntimeValue::Known(bits) => {
            entity.model_in_slot(active_model_slot_from_state_flags(bits))
        }
        RetailRuntimeValue::Unresolved => None,
    };
    let surface = if ordinary_type13 || ordinary_type10_family || native_type57 {
        crate::native_flying_surface_contact::resolve_native_flying_surface_contact_with_playing(
            frame,
            id,
            playing.as_mut().map(PlayingPlayerContact::reborrow),
        )
    } else {
        resolve_flyer_surface_contact(
            frame,
            id,
            playing.as_mut().map(PlayingPlayerContact::reborrow),
        )
    };
    if native_type57 {
        return type57_suffix(frame, id, surface, entry_model_id, playing);
    }
    if ordinary_type10_family {
        return type10_family_suffix(frame, id, surface, entry_model_id, playing);
    }
    let static_contact = match &surface {
        Intro2FlyerContactOutcome::Blocked { .. } => None,
        Intro2FlyerContactOutcome::Ineligible => Some(
            crate::native_ground_actor::contact::resolve_flying_static_contact_with_playing(
                frame, id, playing,
            ),
        ),
        Intro2FlyerContactOutcome::Applied { .. } => Some(
            crate::native_ground_actor::contact::resolve_flying_static_contact_continuation_with_playing(
                frame,
                id,
                entry_model_id.expect("admitted flyer entry model"),
                playing,
            ),
        ),
    };
    NativeFlyerContactOutcome {
        surface,
        tumble: None,
        type57_tumble: None,
        static_contact,
    }
}

/// Intro2's own Type10 order: an admitted living surface continues into the
/// retained-model static suffix (the Tumble static suffix once a lethal hit
/// published class11); an ineligible surface hands Tumble its own walk, and a
/// still-living actor then takes static's own admission.
fn type10_family_suffix(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    surface: Intro2FlyerContactOutcome,
    entry_model_id: Option<usize>,
    mut playing: Option<PlayingPlayerContact<'_>>,
) -> NativeFlyerContactOutcome {
    use crate::intro2_type10::contact::{
        resolve_intro2_type10_tumble_contact_with_playing,
        resolve_intro2_type10_tumble_static_continuation_with_playing, Intro2Type10ContactOutcome,
    };
    use crate::native_ground_actor::contact::{
        resolve_flying_static_contact_continuation_with_playing,
        resolve_flying_static_contact_with_playing,
    };
    let (tumble, static_contact) = match &surface {
        Intro2FlyerContactOutcome::Blocked { .. } => (None, None),
        Intro2FlyerContactOutcome::Applied { .. } => {
            let entry_model_id = entry_model_id.expect("admitted flyer entry model");
            let tumbling = frame.entities.iter_all().any(|entity| {
                entity.id == id
                    && matches!(entity.current_behavior_context,
                        RetailRuntimeValue::Known(Some(context))
                            if matches!(context.active_style().style_address(), 0x4c7f60 | 0x4c7fa8))
            });
            if tumbling {
                (
                    Some(
                        resolve_intro2_type10_tumble_static_continuation_with_playing(
                            frame,
                            id,
                            entry_model_id,
                            playing,
                        ),
                    ),
                    None,
                )
            } else {
                (
                    None,
                    Some(resolve_flying_static_contact_continuation_with_playing(
                        frame,
                        id,
                        entry_model_id,
                        playing,
                    )),
                )
            }
        }
        Intro2FlyerContactOutcome::Ineligible => {
            let tumble = resolve_intro2_type10_tumble_contact_with_playing(
                frame,
                id,
                playing.as_mut().map(PlayingPlayerContact::reborrow),
            );
            let living = matches!(tumble, Intro2Type10ContactOutcome::Ineligible);
            (
                Some(tumble),
                living.then(|| resolve_flying_static_contact_with_playing(frame, id, playing)),
            )
        }
    };
    NativeFlyerContactOutcome {
        surface,
        tumble,
        type57_tumble: None,
        static_contact,
    }
}

/// [`type10_family_suffix`] for a Type57 and its own Tumble.
fn type57_suffix(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    surface: Intro2FlyerContactOutcome,
    entry_model_id: Option<usize>,
    mut playing: Option<PlayingPlayerContact<'_>>,
) -> NativeFlyerContactOutcome {
    use crate::intro2_type57::contact::{
        resolve_intro2_type57_tumble_contact_with_playing,
        resolve_intro2_type57_tumble_static_continuation_with_playing,
    };
    use crate::native_ground_actor::contact::{
        resolve_flying_static_contact_continuation_with_playing,
        resolve_flying_static_contact_with_playing,
    };
    let (type57_tumble, static_contact) = match &surface {
        Intro2FlyerContactOutcome::Blocked { .. } => (None, None),
        Intro2FlyerContactOutcome::Applied { .. } => {
            let entry_model_id = entry_model_id.expect("admitted flyer entry model");
            let tumbling = frame.entities.iter_all().any(|entity| {
                entity.id == id
                    && matches!(entity.current_behavior_context,
                        RetailRuntimeValue::Known(Some(context))
                            if matches!(context.active_style().style_address(), 0x4c7f60 | 0x4c7fa8))
            });
            if tumbling {
                let tumble = resolve_intro2_type57_tumble_static_continuation_with_playing(
                    frame,
                    id,
                    entry_model_id,
                    playing,
                );
                (Some(tumble), None)
            } else {
                let living = resolve_flying_static_contact_continuation_with_playing(
                    frame,
                    id,
                    entry_model_id,
                    playing,
                );
                (None, Some(living))
            }
        }
        Intro2FlyerContactOutcome::Ineligible => {
            let tumble = resolve_intro2_type57_tumble_contact_with_playing(
                frame,
                id,
                playing.as_mut().map(PlayingPlayerContact::reborrow),
            );
            let living = matches!(
                tumble,
                crate::intro2_type57::Intro2Type57ContactOutcome::Ineligible
            );
            (
                Some(tumble),
                living.then(|| resolve_flying_static_contact_with_playing(frame, id, playing)),
            )
        }
    };
    NativeFlyerContactOutcome {
        surface,
        tumble: None,
        type57_tumble,
        static_contact,
    }
}

pub fn resolve_intro2_flyer_surface_contact(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
) -> Intro2FlyerContactOutcome {
    resolve_flyer_surface_contact(frame, id, None)
}

fn resolve_flyer_surface_contact(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    playing: Option<PlayingPlayerContact<'_>>,
) -> Intro2FlyerContactOutcome {
    let mut committed = false;
    match resolve(frame, id, playing, &mut committed) {
        Ok(outcome) => outcome,
        Err(reason) => {
            if committed {
                if !frame
                    .actor_tasks
                    .park_native_contact_prefix(frame.entities, id)
                {
                    frame.actor_tasks.park_intro2_flyer_contact_prefix(id);
                }
            }
            Intro2FlyerContactOutcome::Blocked {
                reason,
                committed_prefix: committed,
            }
        }
    }
}

fn bits(entity: &Entity, mask: u32) -> Result<u32, Intro2FlyerContactBlock> {
    match entity.collision.state_flags_at_0x08.masked(mask) {
        RetailRuntimeValue::Known(value) => Ok(value),
        RetailRuntimeValue::Unresolved => Err(Intro2FlyerContactBlock::Runtime("contact state")),
    }
}

fn resolve(
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    playing: Option<PlayingPlayerContact<'_>>,
    committed: &mut bool,
) -> Result<Intro2FlyerContactOutcome, Intro2FlyerContactBlock> {
    use Intro2FlyerContactBlock as Block;
    let entity = frame
        .entities
        .iter_all()
        .find(|e| e.id == id)
        .ok_or(Block::Runtime("allocation"))?;
    if !entity.active
        || !(matches!(entity.entity_type, 14 | 15 | 39 | 41 | 87 | 108)
            || entity.is_attract_craft())
    {
        return Ok(Intro2FlyerContactOutcome::Ineligible);
    }
    let entity_type = entity.entity_type;
    // Source-ineligible actors never require callback/task custody or a basis.
    if bits(entity, 0x8000)? == 0 || bits(entity, 0x1000)? != 0 {
        return Ok(Intro2FlyerContactOutcome::Ineligible);
    }
    match entity.collision.subject_scan_gate_at_0x70 {
        RetailRuntimeValue::Known(0) => {}
        RetailRuntimeValue::Known(_) => return Ok(Intro2FlyerContactOutcome::Ineligible),
        RetailRuntimeValue::Unresolved => return Err(Block::Runtime("subject +70")),
    }
    let model_id = entity
        .model_in_slot(active_model_slot_from_state_flags(bits(entity, 0x6000)?))
        .ok_or(Block::Runtime("entry model"))?;
    let model = frame
        .resources
        .global_model(model_id)
        .ok_or(Block::Runtime("entry model"))?;
    let radius = model.collision_radius_raw;
    if radius == 0 || bits(entity, 0x8800_0000)? != 0 || bits(entity, 0x10000)? == 0 {
        return Ok(Intro2FlyerContactOutcome::Ineligible);
    }
    let RetailRuntimeValue::Known(Some(style)) = entity.current_behavior_context else {
        return Err(Block::Runtime("current style"));
    };
    // Phase 4's wreck: the Dying bounce's +10/+14 are 447AF0.
    let wreck = entity.is_attract_craft() && style.active_style().style_address() == 0x004c_daa8;
    // 11AD0 has no dying test: a finished BAC0/BC90 corpse keeps class1's or
    // class63's style, whose hooks are null too, until 14990.
    let finished = crate::class49_death::finished_terminal_hit_authenticates(frame.entities, id);
    // Styles whose +10/+14 solid/water hooks are null in the exe (40D7F0 and
    // 40D860 then run only 141D0), whichever body runs them: Type39 wanders in
    // 0x4C7930 as Type41 does; Type14 flocks in 0x4C7DF8 and 0x4C7E40.
    if !wreck
        && !matches!(
            style.active_style().style_address(),
            0x004c7a50
                | 0x004c7a98
                | 0x004c7420
                | 0x004c7930
                | 0x004c79c0
                | 0x004c7df8
                | 0x004c7e40
                | 0x004c7e88
                | 0x004c7618
                | 0x004c7660
                | 0x004c7ed0
        )
        && !(finished
            && matches!(
                style.active_style().style_address(),
                0x004c7150 | 0x004c7198
            ))
    {
        return Err(Block::Runtime("native flyer solid/water style hooks"));
    }
    if finished {
        // The finished receipt replaces the cleared task custody.
    } else if style.active_style().style_address() == 0x004c7420 {
        if !crate::native_flying_surface_contact::native_flyer_quiet_death_authenticates(
            frame.entities,
            id,
        ) {
            return Err(Block::Runtime("native flyer quiet terminal custody"));
        }
    } else {
        Intro2FlyerSchedulerOwner::adopt_published(entity)
            .map_err(|_| Block::Runtime("native flyer graph"))?;
        if !frame
            .actor_tasks
            .intro2_flyer_completed_owner(frame.entities, id)
        {
            return Err(Block::Runtime("current completed contact owner"));
        }
    }
    let record = frame
        .resources
        .global_entity_type(entity_type as usize)
        .ok_or(Block::Runtime("type record"))?;
    let sound = |at| u16::from_le_bytes([record.raw_header[at], record.raw_header[at + 1]]);
    let (solid_sound, water_sound) = (sound(0x86), sound(0x88));
    resolve_null_hook_flying_surface(
        frame,
        id,
        model_id,
        solid_sound,
        water_sound,
        playing,
        committed,
        |death_frame| {
            crate::native_flying_surface_contact::run_native_flying_standard_death(death_frame, id)
        },
        crate::native_flying_surface_contact::register_native_flying_death,
        |frame, id, _, committed| bounce_wreck(wreck, frame, id, committed),
        |frame, id, _, _, committed| bounce_wreck(wreck, frame, id, committed),
    )
}

fn bounce_wreck(
    wreck: bool,
    frame: &mut Intro2ContactFrame<'_>,
    id: u32,
    committed: &mut bool,
) -> Result<(), crate::native_flying_surface_contact::NativeFlyingSurfaceDeathBlock> {
    if !wreck {
        return Ok(());
    }
    *committed = true;
    frame
        .entities
        .bounce_attract_craft_wreck(id, frame.resources, frame.world_fx, frame.retail_tick)
        .map_err(crate::native_flying_surface_contact::NativeFlyingSurfaceDeathBlock::Runtime)
}

#[cfg(test)]
mod tests;
