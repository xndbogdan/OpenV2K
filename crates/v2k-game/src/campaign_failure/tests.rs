use super::*;
use crate::entity_collision_state::{RetailStateWord, DYING_STATE_BIT};
use crate::world_complete_results::{fun_0042e210_capability_census, Fun0042e210EntitySample};

fn record(flags: u32, minimum_peasants: i8, threshold: i8) -> CampaignRecord {
    let mut data = [0; 32];
    data[0x0c..0x10].copy_from_slice(&flags.to_le_bytes());
    data[0x18] = minimum_peasants as u8;
    data[0x19] = threshold as u8;
    CampaignRecord { data }
}

fn frame(scientists: i32, peasants: i32) -> CampaignCasualtyFrame {
    CampaignCasualtyFrame {
        census: Fun0042e210CapabilityCensus {
            cap_0x400: scientists,
            cap_0x800: peasants,
            cap_0x08: 0,
        },
        ..CampaignCasualtyFrame::default()
    }
}

fn warning() -> Vec<CampaignCasualtyAction> {
    vec![CampaignCasualtyAction::DirectText(
        CampaignCasualtyText::OneMoreLoss,
    )]
}

fn loss(record_index: usize) -> Vec<CampaignCasualtyAction> {
    vec![
        CampaignCasualtyAction::DirectText(CampaignCasualtyText::WorldLost),
        CampaignCasualtyAction::AbortWorld { record_index },
    ]
}

#[test]
fn warning_boundary_uses_survivors_and_is_shared_until_world_reload() {
    let records = [record(0x84, 0, 5), record(0x84, 0, 5)];
    let mut state = CampaignCasualtyState::default();
    assert!(state.evaluate(&records, frame(2, 5)).unwrap().is_empty());
    assert_eq!(state.evaluate(&records, frame(2, 4)).unwrap(), warning());
    assert!(state.evaluate(&records, frame(2, 4)).unwrap().is_empty());
    assert!(state.evaluate(&records, frame(3, 4)).unwrap().is_empty());
    assert!(state.evaluate(&records, frame(2, 4)).unwrap().is_empty());
    assert_eq!(
        CampaignCasualtyState::default()
            .evaluate(&records, frame(2, 4))
            .unwrap(),
        warning()
    );
}

#[test]
fn casualty_text_precedes_abort_and_skipped_warning_does_not_prevent_loss() {
    let records = [record(0x10, 0, 0), record(0x84, 0, 5)];
    let mut state = CampaignCasualtyState::default();
    assert_eq!(state.evaluate(&records, frame(1, 4)).unwrap(), loss(1));
    assert_eq!(state.evaluate(&records, frame(0, 2)).unwrap(), loss(1));
}

#[test]
fn completed_or_already_aborted_world_suppresses_predicates_without_latching() {
    let records = [record(0x84, 0, 0)];
    let mut state = CampaignCasualtyState::default();
    for suppressed in [
        CampaignCasualtyFrame {
            world_saved: true,
            ..frame(0, 1)
        },
        CampaignCasualtyFrame {
            abort_active: true,
            ..frame(0, 1)
        },
        CampaignCasualtyFrame {
            world_saved: true,
            ..frame(0, 0)
        },
        CampaignCasualtyFrame {
            abort_active: true,
            ..frame(0, 0)
        },
    ] {
        assert!(state.evaluate(&records, suppressed).unwrap().is_empty());
    }
    assert_eq!(state.evaluate(&records, frame(0, 1)).unwrap(), warning());
}

#[test]
fn minimum_peasant_condition_precedes_warning_and_loss_and_uses_signed_byte() {
    let mut state = CampaignCasualtyState::default();
    let records = [record(0x86, 2, 3)];
    assert!(state.evaluate(&records, frame(3, 1)).unwrap().is_empty());
    assert!(state.evaluate(&records, frame(2, 1)).unwrap().is_empty());
    assert_eq!(state.evaluate(&records, frame(2, 2)).unwrap(), warning());
    assert_eq!(state.evaluate(&records, frame(1, 2)).unwrap(), loss(0));
    assert_eq!(
        state.evaluate(&[record(0x86, -1, 0)], frame(0, 0)).unwrap(),
        loss(0)
    );
}

#[test]
fn casualty_threshold_is_signed_and_census_addition_wraps_as_x86_dwords() {
    let mut state = CampaignCasualtyState::default();
    assert_eq!(
        state.evaluate(&[record(0x84, 0, -1)], frame(0, 0)).unwrap(),
        warning()
    );
    assert_eq!(
        state
            .evaluate(&[record(0x84, 0, -1)], frame(0, -1))
            .unwrap(),
        loss(0)
    );
    assert_eq!(
        state
            .evaluate(&[record(0x84, 0, 0)], frame(i32::MAX, 1))
            .unwrap(),
        loss(0)
    );
}

#[test]
fn mixed_unsupported_predicates_do_not_commit_population_only_effects() {
    let mut state = CampaignCasualtyState::default();
    assert_eq!(
        state.evaluate(&[record(0x84, 0, 0), record(0x85, 0, 0)], frame(0, 1)),
        Err(UnsupportedCasualtyRecord {
            record_index: 1,
            flags: 0x85
        })
    );
    assert_eq!(
        state.evaluate(&[record(0x84, 0, 0)], frame(0, 1)).unwrap(),
        warning()
    );
    // A virus row cannot be judged without the landscape census.
    assert_eq!(
        state.evaluate(&[record(0x10, 0, 0), record(0xa0, 0, 0)], frame(0, 0)),
        Err(UnsupportedCasualtyRecord {
            record_index: 1,
            flags: 0xa0
        })
    );
}

#[test]
fn census_includes_sub_m_occupants_and_excludes_dying_people_before_deletion() {
    let census = fun_0042e210_capability_census([
        Fun0042e210EntitySample {
            capability: 0x800,
            state: RetailStateWord::exact(1 | DYING_STATE_BIT),
            sub_m_native_count_raw: None,
        },
        Fun0042e210EntitySample {
            capability: 0,
            state: RetailStateWord::exact(1),
            sub_m_native_count_raw: Some(2),
        },
        Fun0042e210EntitySample {
            capability: 0x800,
            state: RetailStateWord::exact(1),
            sub_m_native_count_raw: None,
        },
    ]);
    let mut state = CampaignCasualtyState::default();
    let records = [record(0x84, 0, 2)];
    assert_eq!(
        state
            .evaluate(
                &records,
                CampaignCasualtyFrame {
                    census,
                    ..frame(0, 0)
                }
            )
            .unwrap(),
        warning()
    );
    assert_eq!(state.evaluate(&records, frame(2, 0)).unwrap(), loss(0));
}

#[test]
fn ordered_selector_returns_at_an_earlier_route_without_latching_later_warning() {
    let records = [record(0x10, 0, 0), record(0x84, 0, 5)];
    let mut state = CampaignCasualtyState::default();
    let mut cursor = CampaignSelectorCursor::new(frame(0, 6), CampaignSelectorEntry::default());
    assert_eq!(
        cursor.next_step(&mut state, &records).unwrap(),
        CampaignSelectorStep::CheckRoute { record_index: 0 }
    );
    // A successful route returns from 42DD10 here. The next world's load owns
    // reset, but no warning may be issued or latched by the departed record.
    assert_eq!(state, CampaignCasualtyState::default());
    // If contact does not match, scanning reaches the warning on this visit.
    assert_eq!(
        cursor.next_step(&mut state, &records).unwrap(),
        CampaignSelectorStep::DirectText(CampaignCasualtyText::OneMoreLoss)
    );
    assert_eq!(
        cursor.next_step(&mut state, &records).unwrap(),
        CampaignSelectorStep::Finished
    );
}

#[test]
fn ordered_selector_resumes_after_abort_before_a_later_route_using_entry_snapshot() {
    let records = [record(0x84, 0, 5), record(0x10, 0, 0), record(0x84, 0, 5)];
    let mut state = CampaignCasualtyState::default();
    let mut cursor = CampaignSelectorCursor::new(frame(0, 5), CampaignSelectorEntry::default());
    let steps: Vec<_> = (0..6)
        .map(|_| cursor.next_step(&mut state, &records).unwrap())
        .collect();
    assert_eq!(
        steps,
        [
            CampaignSelectorStep::DirectText(CampaignCasualtyText::WorldLost),
            CampaignSelectorStep::AbortRecord { record_index: 0 },
            CampaignSelectorStep::CheckRoute { record_index: 1 },
            CampaignSelectorStep::DirectText(CampaignCasualtyText::WorldLost),
            CampaignSelectorStep::AbortRecord { record_index: 2 },
            CampaignSelectorStep::Finished,
        ]
    );
    // 456960 itself suppresses duplicate execution; 42DD10's entry abort snapshot
    // must not be silently replaced with the flag written by the first call.
}

#[test]
fn saved_world_consumes_main_base_request_and_keeps_routes_but_skips_casualties() {
    let records = [record(0x84, 0, 5), record(0x10, 0, 0)];
    let mut state = CampaignCasualtyState::default();
    for frame in [
        CampaignCasualtyFrame {
            world_saved: true,
            ..frame(0, 0)
        },
        CampaignCasualtyFrame {
            abort_active: true,
            ..frame(0, 0)
        },
    ] {
        let mut cursor = CampaignSelectorCursor::new(
            frame,
            CampaignSelectorEntry {
                main_base_request: true,
                ..Default::default()
            },
        );
        assert_eq!(
            cursor.next_step(&mut state, &records).unwrap(),
            CampaignSelectorStep::CheckRoute { record_index: 1 }
        );
        assert_eq!(
            cursor.next_step(&mut state, &records).unwrap(),
            CampaignSelectorStep::Finished
        );
    }
    assert_eq!(state, CampaignCasualtyState::default());
    let mut cursor = CampaignSelectorCursor::new(
        frame(0, 0),
        CampaignSelectorEntry {
            main_base_request: true,
            ..Default::default()
        },
    );
    assert_eq!(
        cursor.next_step(&mut state, &records).unwrap(),
        CampaignSelectorStep::AbortMainBase
    );
    assert_eq!(
        cursor.next_step(&mut state, &records).unwrap(),
        CampaignSelectorStep::Finished
    );
    assert_eq!(
        state,
        CampaignCasualtyState::default(),
        "Main Base early return precedes warning/loss records"
    );
}

#[test]
fn ordered_selector_rejects_reached_mixed_casualty_before_committing_its_text() {
    let records = [record(0x10, 0, 0), record(0x85, 0, 5)];
    let mut state = CampaignCasualtyState::default();
    let mut cursor = CampaignSelectorCursor::new(frame(0, 6), CampaignSelectorEntry::default());
    assert_eq!(
        cursor.next_step(&mut state, &records).unwrap(),
        CampaignSelectorStep::CheckRoute { record_index: 0 }
    );
    assert_eq!(
        cursor.next_step(&mut state, &records),
        Err(UnsupportedCasualtyRecord {
            record_index: 1,
            flags: 0x85
        })
    );
    assert_eq!(state, CampaignCasualtyState::default());
    assert_eq!(
        cursor.next_step(&mut state, &records).unwrap(),
        CampaignSelectorStep::Finished
    );
}

#[test]
fn aborted_interior_returns_current_world_before_every_record_and_main_base_request() {
    // A reached 85 row would block; a10 row would yield a marker visit. The
    // retry must terminate before either, even if the saved flag is also set.
    let records = [record(0x85, 0, 0), record(0x10, 0, 0)];
    for world_saved in [false, true] {
        let mut state = CampaignCasualtyState::default();
        let mut cursor = CampaignSelectorCursor::new(
            CampaignCasualtyFrame {
                abort_active: true,
                world_saved,
                ..frame(0, 0)
            },
            CampaignSelectorEntry {
                main_base_request: true,
                failed_world_interior_request: true,
            },
        );
        assert_eq!(
            cursor.next_step(&mut state, &records),
            Ok(CampaignSelectorStep::RetryCurrentWorld)
        );
        assert_eq!(
            cursor.next_step(&mut state, &records),
            Ok(CampaignSelectorStep::Finished)
        );
        assert_eq!(state, CampaignCasualtyState::default());
    }
}

#[test]
fn interior_request_without_abort_keeps_existing_main_base_and_marker_decisions() {
    let records = [record(0x10, 0, 0)];
    for (world_saved, main_base_request, expected) in [
        (
            false,
            false,
            CampaignSelectorStep::CheckRoute { record_index: 0 },
        ),
        (false, true, CampaignSelectorStep::AbortMainBase),
        (
            true,
            true,
            CampaignSelectorStep::CheckRoute { record_index: 0 },
        ),
    ] {
        let mut state = CampaignCasualtyState::default();
        let mut cursor = CampaignSelectorCursor::new(
            CampaignCasualtyFrame {
                world_saved,
                ..frame(0, 0)
            },
            CampaignSelectorEntry {
                main_base_request,
                failed_world_interior_request: true,
            },
        );
        assert_eq!(cursor.next_step(&mut state, &records), Ok(expected));
        assert_eq!(state, CampaignCasualtyState::default());
    }
}

#[test]
fn aborted_world_without_interior_request_still_visits_normal_routes() {
    let records = [record(0x85, 0, 0), record(0x10, 0, 0)];
    let mut state = CampaignCasualtyState::default();
    let mut cursor = CampaignSelectorCursor::new(
        CampaignCasualtyFrame {
            abort_active: true,
            ..frame(0, 0)
        },
        CampaignSelectorEntry::default(),
    );
    assert_eq!(
        cursor.next_step(&mut state, &records),
        Ok(CampaignSelectorStep::CheckRoute { record_index: 1 })
    );
    assert_eq!(state, CampaignCasualtyState::default());
}

fn row(flags: u32, bucket: u32, virus_limit: i8) -> CampaignRecord {
    let mut row = record(flags, 0, 0);
    row.data[0x14..0x18].copy_from_slice(&bucket.to_le_bytes());
    row.data[0x1a] = virus_limit as u8;
    row
}

#[test]
fn virus_row_warns_then_loses_through_the_cursor() {
    let records = [row(0xa0, 0, 20)];
    let mut state = CampaignCasualtyState::default();
    let mut cursor = CampaignSelectorCursor::new(
        CampaignCasualtyFrame {
            virus_percent: Some(20),
            world_clock: 500,
            ..frame(0, 0)
        },
        CampaignSelectorEntry::default(),
    );
    let steps: Vec<_> = (0..6)
        .map(|_| cursor.next_step(&mut state, &records).unwrap())
        .collect();
    assert_eq!(
        steps,
        [
            CampaignSelectorStep::VirusCriticalHint,
            CampaignSelectorStep::DirectText(CampaignCasualtyText::VirusCritical),
            CampaignSelectorStep::VirusCriticalSound,
            CampaignSelectorStep::DirectText(CampaignCasualtyText::VirusWorldLost),
            CampaignSelectorStep::AbortRecord { record_index: 0 },
            CampaignSelectorStep::Finished,
        ]
    );
}

#[test]
fn census_rows_lose_on_an_empty_bucket_and_unknown_rows_stop() {
    let mut state = CampaignCasualtyState::default();
    let mut buckets = [0; 14];
    let at = |capability_buckets| CampaignCasualtyFrame {
        capability_buckets,
        ..frame(0, 0)
    };
    assert_eq!(
        state.evaluate(&[row(0x88, 1, 0)], at(buckets)).unwrap(),
        [CampaignCasualtyAction::AbortWorld { record_index: 0 }]
    );
    buckets[1] = 1;
    assert!(state
        .evaluate(&[row(0x88, 1, 0)], at(buckets))
        .unwrap()
        .is_empty());
    for (flags, bucket) in [(0x88, 14), (0xc0, 0), (0x81, 0), (0x90, 0)] {
        assert_eq!(
            state.evaluate(&[row(0x10, 0, 0), row(flags, bucket, 0)], at(buckets)),
            Err(UnsupportedCasualtyRecord {
                record_index: 1,
                flags
            })
        );
    }
}

#[test]
fn death_epilogue_text_and_loss_follow_abort_saved_and_the_record_bit() {
    use super::{death_epilogue_effects as effects, DeathEpilogueEffects as E};
    let on = |queue_text, request_loss| E {
        queue_text,
        request_loss,
    };
    assert_eq!(effects(false, false, false, Some(1)), on(false, false));
    assert_eq!(effects(true, false, false, Some(1)), on(true, true));
    // 456CB0 / 456CD0 silence the text only; the flag still reaches 42F160.
    assert_eq!(effects(true, true, false, Some(1)), on(false, true));
    assert_eq!(effects(true, false, true, Some(1)), on(false, true));
    // Network arenas 25/27/28 have bit 0 clear: the text, but no loss.
    assert_eq!(effects(true, false, false, Some(0x10)), on(true, false));
    assert_eq!(effects(true, false, false, None), on(true, true));
}
