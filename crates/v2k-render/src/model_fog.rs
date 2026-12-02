//! Retail model near/far table selection.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaletteFogPass {
    Near,
    Far,
}

/// FUN_00464E60 selects one constructor table for the complete node. Its
/// children repeat this decision with their own origin and authored radius.
/// Disabled planes include the model header's explicit 0x20 near-table rule.
/// Its separate far-radius whole-node rejection belongs at hierarchy traversal;
/// rejecting only the body here would still draw descendants and billboards.
pub(crate) fn model_fog_pass(
    origin_depth: f32,
    radius: f32,
    planes: Option<[f32; 2]>,
) -> PaletteFogPass {
    let Some([near, _far]) = planes else {
        return PaletteFogPass::Near;
    };
    if near <= origin_depth + radius {
        PaletteFogPass::Far
    } else {
        PaletteFogPass::Near
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_radius_selects_one_table_and_retains_boundary_equality() {
        let planes = Some([13.0, 21.0]);
        assert_eq!(model_fog_pass(10.0, 2.0, planes), PaletteFogPass::Near);
        assert_eq!(model_fog_pass(10.0, 3.0, planes), PaletteFogPass::Far);
        assert_eq!(model_fog_pass(22.0, 2.0, planes), PaletteFogPass::Far);
        assert_eq!(model_fog_pass(23.0, 2.0, planes), PaletteFogPass::Far);
        assert_eq!(model_fog_pass(100.0, 2.0, None), PaletteFogPass::Near);
    }
}
