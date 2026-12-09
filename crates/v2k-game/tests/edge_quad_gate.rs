//! Authored edge and crosshair records of the spider-class and Targetter
//! models, as the ribbon constructors read them.

use v2k_formats::models::{AnimVars, ModelEdgeStyle};
use v2k_game::session::GameSession;
use v2k_game::targetter::TARGETTER_TERRAIN_CROSSHAIR_MODEL_ID;

#[v2k_test_support::retail_test]
fn newant_palette_hairlines_are_hip_to_selector_or_paired_selectors() {
    let dir = v2k_test_support::retail_dir();
    let mut session = GameSession::init(&dir).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    session.load_level_by_id(13, 1).unwrap();
    let model = session
        .cache
        .global_model_ids()
        .into_iter()
        .find_map(|id| {
            session
                .cache
                .global_model(id)
                .filter(|m| m.name.as_deref() == Some("newant"))
        })
        .expect("newant");
    let materialized = model.materialize(&AnimVars::default());
    let mut hip_foot = 0usize;
    let mut paired_selectors = 0usize;
    let mut other = 0usize;
    for edge in model
        .edges
        .iter()
        .filter(|edge| matches!(edge.style, ModelEdgeStyle::Palette { .. }))
    {
        let t0 = materialized.vertex_type_flags[edge.vertices[0] as usize];
        let t1 = materialized.vertex_type_flags[edge.vertices[1] as usize];
        match (t0, t1) {
            (0, 14) | (14, 0) => hip_foot += 1,
            (14, 14) => paired_selectors += 1,
            _ => other += 1,
        }
        let v0 = materialized.vertices[edge.vertices[0] as usize];
        let v1 = materialized.vertices[edge.vertices[1] as usize];
        let dist = ((v0[0] - v1[0]).powi(2) + (v0[1] - v1[1]).powi(2) + (v0[2] - v1[2]).powi(2))
            .sqrt()
            / 256.0;
        assert!(
            dist < 1.0,
            "authored 0x02 span {dist} must stay insect-scale; live cables are a type-14 draw-space bug"
        );
    }
    assert_eq!(hip_foot, 6, "six hip-to-secondary 0x02 hairlines");
    assert_eq!(
        paired_selectors, 6,
        "six primary-to-secondary 0x02 hairlines"
    );
    assert_eq!(other, 2, "two antenna 0x02 hairlines");
}

#[v2k_test_support::retail_test]
fn targetter_terrain_crosshair_has_no_type13_vertices() {
    let dir = v2k_test_support::retail_dir();
    let mut session = GameSession::init(&dir).unwrap();
    session.load_auxiliary_ovl(3, 1).unwrap();
    let model = session
        .cache
        .global_model(TARGETTER_TERRAIN_CROSSHAIR_MODEL_ID)
        .expect("global crosshair1");
    assert_eq!(model.name.as_deref(), Some("crosshair1"));
    assert!(
        model.vertex_type_flags.iter().all(|&flag| flag != 13),
        "the terrain crosshair is a flat ordinary mesh, not type-13 vertices"
    );
}
