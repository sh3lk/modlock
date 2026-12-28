//! animation plays model sequences in the engine and samples smooth scalar
//! tracks locally for rig offsets.

use crate::generated::{fire_input, Entity, EntityValue};

/// AnimationMode chooses whether a model sequence plays once or loops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnimationMode {
    /// Once plays the sequence once (`SetAnimationNotLooping`).
    #[default]
    Once,
    /// Loop repeats the sequence (`SetAnimationLooping`).
    Loop,
}

/// play_model_animation plays a named sequence embedded in a stock or custom
/// compiled model. Call once on entry to a pose. Success means the entity
/// accepted the input, not that its model contains the sequence.
pub fn play_model_animation(model: impl Into<Entity>, sequence: &str, mode: AnimationMode) -> bool {
    if sequence.trim().is_empty() {
        return false;
    }
    let input = match mode {
        AnimationMode::Loop => "SetAnimationLooping",
        AnimationMode::Once => "SetAnimationNotLooping",
    };
    let value = EntityValue::Text(sequence.to_owned());
    fire_input(model.into().entity, input, Some(&value), None)
}

/// animation_track builds a smooth scalar animation from `(time, value)` keys
/// in strictly increasing time order. Sample with elapsed seconds or a control
/// value such as a rudder angle. It holds endpoints and eases to rest at each
/// key without overshooting.
///
/// Panics if `keys` is empty, contains a non-finite time or value, or is not
/// strictly increasing in time.
pub fn animation_track(keys: &[(f64, f64)]) -> impl Fn(f64) -> f64 {
    assert!(!keys.is_empty(), "an animation needs at least one key");
    let mut points = Vec::with_capacity(keys.len());
    let mut last = f64::NEG_INFINITY;
    for &(time, value) in keys {
        assert!(
            time.is_finite() && value.is_finite() && time > last,
            "animation keys must be finite and strictly increasing in time"
        );
        points.push((time, value));
        last = time;
    }
    move |time| {
        let first = points[0];
        if time.partial_cmp(&first.0) != Some(std::cmp::Ordering::Greater) {
            return first.1;
        }
        let mut a = first;
        for &b in &points[1..] {
            if time < b.0 {
                let t = (time - a.0) / (b.0 - a.0);
                return a.1 + (b.1 - a.1) * t * t * (3.0 - 2.0 * t);
            }
            a = b;
        }
        a.1
    }
}
