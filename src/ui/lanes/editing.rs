use crate::{app::App, model::Parameter};

pub(super) fn snap_zero(app: &App, value: f64, low: f64, high: f64, height: f32) -> f64 {
    if app.preferences.editor.snap_points_to_zero
        && low <= 0.0
        && high >= 0.0
        && value.abs() <= (high - low) * 5.0 / f64::from(height.max(1.0))
    {
        0.0
    } else {
        value
    }
}

pub(super) fn insert_point(app: &mut App, parameter: &Parameter, time: i64, value: f64) {
    let Some(group) = app.editor.group_mut() else {
        return;
    };
    group.automation_mut(parameter).insert(time, value);
}
