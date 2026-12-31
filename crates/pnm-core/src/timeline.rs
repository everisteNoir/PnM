//! Deterministic presentation timeline.
//!
//! A timeline is an ordered list of [`Step`]s that run one after another. The state at any time `t`
//! is a pure function of the steps and `t` ([`evaluate`]), so playback, scrubbing and still-frame
//! export always agree. Nothing here depends on wall-clock time.

use crate::{GeometryError, ObjectId, MAX_TIMELINE_STEPS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MIN_STEP_MS: u32 = 50;
pub const MAX_STEP_MS: u32 = 60_000;
pub const MAX_CAPTION_CHARS: usize = 200;
/// The part of a fold step in which paper that is still folded along something else opens first.
const OPENS: f64 = 0.3;
/// A fold step that goes back again is over at the first of these parts of it, and begins to open at the second.
const OVER: f64 = 0.45;
const BACK: f64 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Targets fade in (they are hidden until this step).
    Show,
    /// Targets fade out.
    Hide,
    /// Targets glow brighter for the duration of the step.
    Highlight,
    /// Targets are drawn in stroke by stroke (hidden until the step), instead of fading in like [`Action::Show`].
    Draw,
    /// Targets swell and flash once, then settle: a quick "look here".
    Indicate,
    /// The view glides to `camera`.
    Camera,
    /// Nothing changes for the duration (a pause), useful with a caption.
    Wait,
    /// The 3D view turns to `orbit` (yaw and pitch in radians, zoom as a factor).
    Orbit,
    /// A slider (`param`) runs from `from` to `to`, so every graph, curve or 3D point that depends on it moves.
    Param,
    /// A sheet of paper is folded from `from` to `to`, 0 (flat) to 1 (all the way): along the crease that is the target,
    /// which is not seen before, or, without one, along all that are marked.
    Fold,
}

/// How a step's progress is shaped over its duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    /// Slow at both ends (the default, as for show, hide and camera).
    #[default]
    Smooth,
    Linear,
    /// Starts slowly.
    In,
    /// Ends slowly.
    Out,
}

impl Easing {
    fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Smooth => t * t * (3.0 - 2.0 * t),
            Self::Linear => t,
            Self::In => t * t * t,
            Self::Out => 1.0 - (1.0 - t).powi(3),
        }
    }
}

pub const MAX_PARAM_NAME_CHARS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

/// The 3D view's orientation: `yaw` may exceed a full turn so that a step can spin around the scene.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Orbit {
    pub yaw: f64,
    pub pitch: f64,
    pub zoom: f64,
}

pub const MAX_ORBIT_PITCH: f64 = 1.5;
pub const MIN_ORBIT_ZOOM: f64 = 0.2;
pub const MAX_ORBIT_ZOOM: f64 = 8.0;
pub const MAX_ORBIT_YAW: f64 = 1000.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub action: Action,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<ObjectId>,
    pub duration_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<Camera>,
    /// For [`Action::Orbit`]: where the 3D view ends up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orbit: Option<Orbit>,
    /// Text shown while the step is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// For [`Action::Param`]: the slider's name; and for it and [`Action::Fold`] the values at the start and end of the step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// For [`Action::Param`]: the easing of the run (smooth when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<Easing>,
    /// For [`Action::Fold`]: the paper goes back to `from` before the step is over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub back: bool,
}

/// Everything the renderer needs at one instant.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Frame {
    /// Opacity multiplier 0..=1 for every object the timeline controls; others are unaffected.
    pub alpha: BTreeMap<ObjectId, f64>,
    pub highlight: Vec<ObjectId>,
    /// Draw-in progress 0..1 of objects a [`Action::Draw`] step is drawing right now.
    pub draw: BTreeMap<ObjectId, f64>,
    /// Strength 0..1 of the flash of objects an [`Action::Indicate`] step is flashing right now.
    pub indicate: BTreeMap<ObjectId, f64>,
    /// Value of every slider a [`Action::Param`] step drives, at this time.
    pub params: BTreeMap<String, f64>,
    /// How far the paper is folded; present only when the timeline has a fold step.
    pub fold: Option<f64>,
    /// The crease it is folded along; `None` for all that are marked.
    pub fold_along: Option<ObjectId>,
    pub camera: Option<Camera>,
    /// The 3D view at this time; present only when the timeline has an orbit step.
    pub orbit: Option<Orbit>,
    pub caption: Option<String>,
    pub time_ms: u32,
    pub total_ms: u32,
}

pub fn validate(steps: &[Step]) -> Result<(), GeometryError> {
    let bad = |message: &str| Err(GeometryError::InvalidProject(message.into()));
    if steps.len() > MAX_TIMELINE_STEPS {
        return bad("too many timeline steps");
    }
    for step in steps {
        if !(MIN_STEP_MS..=MAX_STEP_MS).contains(&step.duration_ms) {
            return bad("a timeline step must last between 50 ms and 60 s");
        }
        if step.caption.as_ref().is_some_and(|c| {
            c.chars().count() > MAX_CAPTION_CHARS || c.chars().any(char::is_control)
        }) {
            return bad("timeline caption is too long or has control characters");
        }
        match step.action {
            Action::Camera => match step.camera {
                Some(c)
                    if [c.x, c.y, c.zoom].iter().all(|v| v.is_finite())
                        && c.zoom > 0.0
                        && c.zoom < 1e6 => {}
                _ => return bad("a camera step needs a finite camera with positive zoom"),
            },
            Action::Show | Action::Hide | Action::Highlight | Action::Draw | Action::Indicate
                if step.targets.is_empty() =>
            {
                return bad("this timeline step needs at least one target");
            }
            Action::Orbit => match step.orbit {
                Some(o)
                    if o.yaw.is_finite()
                        && o.yaw.abs() <= MAX_ORBIT_YAW
                        && o.pitch.is_finite()
                        && o.pitch.abs() <= MAX_ORBIT_PITCH
                        && (MIN_ORBIT_ZOOM..=MAX_ORBIT_ZOOM).contains(&o.zoom) => {}
                _ => return bad("an orbit step needs a yaw, a pitch within 1.5 rad and a zoom between 0.2 and 8"),
            },
            Action::Param => {
                let named = step
                    .param
                    .as_ref()
                    .is_some_and(|n| !n.is_empty() && n.chars().count() <= MAX_PARAM_NAME_CHARS);
                let finite = |v: Option<f64>| v.is_some_and(f64::is_finite);
                if !named || !finite(step.from) || !finite(step.to) {
                    return bad(
                        "a parameter step needs a slider name and finite start and end values",
                    );
                }
            }
            Action::Fold => {
                let share = |v: Option<f64>| v.is_some_and(|v| (0.0..=1.0).contains(&v));
                if !share(step.from) || !share(step.to) {
                    return bad("a fold step needs start and end values between 0 and 1");
                }
                if step.targets.len() > 1 {
                    return bad("a fold step folds along one crease, or along all that are marked");
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn total_ms(steps: &[Step]) -> u32 {
    steps
        .iter()
        .fold(0u32, |sum, s| sum.saturating_add(s.duration_ms))
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// State at `time_ms` (clamped to the timeline). `initial_camera` and `initial_orbit` are where the 2D and
/// 3D views are before any camera or orbit step.
pub fn evaluate(
    steps: &[Step],
    time_ms: u32,
    initial_camera: Camera,
    initial_orbit: Orbit,
) -> Frame {
    let total = total_ms(steps);
    let time = time_ms.min(total);
    // Objects introduced by a Show or Draw step, and creases by the step that folds them, start invisible.
    let mut alpha: BTreeMap<ObjectId, f64> = BTreeMap::new();
    for step in steps
        .iter()
        .filter(|s| matches!(s.action, Action::Show | Action::Draw | Action::Fold))
    {
        for id in &step.targets {
            alpha.insert(*id, 0.0);
        }
    }
    // A slider a Param step drives starts at that step's first `from`, so time zero never depends on the document's value.
    let mut params: BTreeMap<String, f64> = BTreeMap::new();
    for step in steps.iter().filter(|s| s.action == Action::Param) {
        if let (Some(name), Some(from)) = (&step.param, step.from) {
            params.entry(name.clone()).or_insert(from);
        }
    }
    let mut fold = (steps.iter())
        .find(|s| s.action == Action::Fold)
        .and_then(|s| Some((s.targets.first().copied(), s.from?)));
    let mut draw: BTreeMap<ObjectId, f64> = BTreeMap::new();
    let mut indicate: BTreeMap<ObjectId, f64> = BTreeMap::new();
    let mut highlight = BTreeSet::new();
    let mut camera = initial_camera;
    let mut orbit = initial_orbit;
    let mut caption = None;
    let mut start = 0u32;
    for step in steps {
        let end = start.saturating_add(step.duration_ms);
        if time < start {
            break;
        }
        let progress = if time >= end {
            1.0
        } else {
            f64::from(time - start) / f64::from(step.duration_ms)
        };
        let active = time < end;
        match step.action {
            Action::Show => step.targets.iter().for_each(|id| {
                alpha.insert(*id, ease(progress));
            }),
            Action::Hide => step.targets.iter().for_each(|id| {
                alpha.insert(*id, 1.0 - ease(progress));
            }),
            Action::Highlight if active => highlight.extend(step.targets.iter().copied()),
            Action::Draw => {
                let k = step.easing.unwrap_or_default().apply(progress);
                for id in &step.targets {
                    // Visible from the first instant, so the stroke can grow; points just fade in over the first eighth.
                    alpha.insert(*id, (progress * 8.0).min(1.0));
                    if active {
                        draw.insert(*id, k);
                    } else {
                        draw.remove(id);
                    }
                }
            }
            Action::Indicate if active => {
                let pulse = (progress * std::f64::consts::PI).sin();
                for id in &step.targets {
                    indicate.insert(*id, pulse);
                }
            }
            Action::Param => {
                if let (Some(name), Some(from), Some(to)) = (&step.param, step.from, step.to) {
                    let k = step.easing.unwrap_or_default().apply(progress);
                    // The end value is exact, not `from + (to - from) * 1.0` rounded.
                    let value = if progress >= 1.0 {
                        to
                    } else {
                        from + (to - from) * k
                    };
                    params.insert(name.clone(), value);
                }
            }
            Action::Fold => {
                if let (Some(from), Some(to)) = (step.from, step.to) {
                    let along = step.targets.first().copied();
                    let still = fold.filter(|(other, share)| *other != along && *share > 0.0);
                    let part = match still {
                        Some(_) => (progress - OPENS) / (1.0 - OPENS),
                        None => progress,
                    };
                    let easing = step.easing.unwrap_or_default();
                    fold = Some(match still {
                        Some((other, share)) if part < 0.0 => {
                            (other, share * (1.0 - ease(progress / OPENS)))
                        }
                        _ if step.back && progress >= 1.0 => (along, from),
                        _ if step.back => {
                            let open = easing.apply((part - BACK) / (1.0 - BACK));
                            (
                                along,
                                from + (to - from) * (easing.apply(part / OVER) - open),
                            )
                        }
                        // The end value is exact, as that of a slider is.
                        _ if progress >= 1.0 => (along, to),
                        _ => (along, from + (to - from) * easing.apply(part)),
                    });
                    if let Some(id) = along {
                        let shown = alpha.entry(id).or_insert(0.0);
                        *shown = shown.max((part * 8.0).clamp(0.0, 1.0));
                    }
                }
            }
            Action::Orbit => {
                if let Some(target) = step.orbit {
                    let k = step.easing.unwrap_or_default().apply(progress);
                    orbit = if progress >= 1.0 {
                        target
                    } else {
                        Orbit {
                            yaw: orbit.yaw + (target.yaw - orbit.yaw) * k,
                            pitch: orbit.pitch + (target.pitch - orbit.pitch) * k,
                            zoom: orbit.zoom * (target.zoom / orbit.zoom).powf(k),
                        }
                    };
                }
            }
            Action::Camera => {
                if let Some(target) = step.camera {
                    let k = ease(progress);
                    // Zoom interpolates geometrically so zooming feels even.
                    camera = Camera {
                        x: camera.x + (target.x - camera.x) * k,
                        y: camera.y + (target.y - camera.y) * k,
                        zoom: camera.zoom * (target.zoom / camera.zoom).powf(k),
                    };
                    if progress >= 1.0 {
                        camera = target;
                    }
                }
            }
            _ => {}
        }
        if active {
            caption.clone_from(&step.caption);
        }
        start = end;
    }
    Frame {
        alpha,
        highlight: highlight.into_iter().collect(),
        draw,
        indicate,
        params,
        fold: fold.map(|(_, share)| share),
        fold_along: fold.and_then(|(along, _)| along),
        camera: steps
            .iter()
            .any(|s| s.action == Action::Camera && s.camera.is_some())
            .then_some(camera),
        orbit: steps
            .iter()
            .any(|s| s.action == Action::Orbit && s.orbit.is_some())
            .then_some(orbit),
        caption,
        time_ms: time,
        total_ms: total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(action: Action, ids: &[u32], ms: u32) -> Step {
        Step {
            action,
            targets: ids.iter().map(|i| ObjectId(*i)).collect(),
            duration_ms: ms,
            camera: None,
            orbit: None,
            caption: None,
            param: None,
            from: None,
            to: None,
            easing: None,
            back: false,
        }
    }
    fn param_step(name: &str, from: f64, to: f64, ms: u32) -> Step {
        Step {
            param: Some(name.into()),
            from: Some(from),
            to: Some(to),
            ..step(Action::Param, &[], ms)
        }
    }
    const SPIN: Orbit = Orbit {
        yaw: 0.9,
        pitch: 0.45,
        zoom: 1.0,
    };
    const HOME: Camera = Camera {
        x: 0.0,
        y: 0.0,
        zoom: 1.0,
    };

    #[test]
    fn show_hide_are_pure_functions_of_time() {
        let steps = vec![
            step(Action::Show, &[1], 1000),
            step(Action::Hide, &[1], 1000),
        ];
        let at = |t| evaluate(&steps, t, HOME, SPIN).alpha[&ObjectId(1)];
        assert_eq!(at(0), 0.0);
        assert!((at(500) - 0.5).abs() < 1e-9);
        assert_eq!(at(1000), 1.0);
        assert!((at(1500) - 0.5).abs() < 1e-9);
        assert_eq!(at(2000), 0.0);
        assert_eq!(at(99_999), 0.0, "time clamps to the end");
        // Scrubbing backwards gives exactly the same values as playing forwards.
        assert_eq!(at(500).to_bits(), at(500).to_bits());
    }

    #[test]
    fn highlight_camera_and_captions() {
        let mut cam = step(Action::Camera, &[], 1000);
        cam.camera = Some(Camera {
            x: 100.0,
            y: 0.0,
            zoom: 4.0,
        });
        let mut hl = step(Action::Highlight, &[7], 500);
        hl.caption = Some("Look here".into());
        let steps = vec![cam, hl];
        let mid = evaluate(&steps, 500, HOME, SPIN);
        assert!((mid.camera.unwrap().x - 50.0).abs() < 1e-9);
        assert!(
            (mid.camera.unwrap().zoom - 2.0).abs() < 1e-9,
            "geometric zoom: sqrt(4)"
        );
        assert!(mid.highlight.is_empty());
        let later = evaluate(&steps, 1200, HOME, SPIN);
        assert_eq!(later.highlight, vec![ObjectId(7)]);
        assert_eq!(later.caption.as_deref(), Some("Look here"));
        assert_eq!(
            later.camera.unwrap(),
            Camera {
                x: 100.0,
                y: 0.0,
                zoom: 4.0
            }
        );
        assert_eq!(evaluate(&steps, 5000, HOME, SPIN).highlight, vec![]);
        assert_eq!(evaluate(&[], 10, HOME, SPIN).camera, None);
    }

    #[test]
    fn validation_rejects_bad_steps() {
        assert!(validate(&[step(Action::Show, &[], 500)]).is_err());
        assert!(validate(&[step(Action::Wait, &[], 10)]).is_err());
        assert!(validate(&[step(Action::Camera, &[], 500)]).is_err());
        assert!(validate(&[step(Action::Wait, &[], 500)]).is_ok());
    }

    #[test]
    fn parameter_steps_run_from_start_to_end_and_hold() {
        let steps = vec![
            param_step("a", 1.0, 3.0, 1000),
            Step {
                easing: Some(Easing::Linear),
                ..param_step("a", 3.0, 0.0, 1000)
            },
        ];
        let at = |t| evaluate(&steps, t, HOME, SPIN).params["a"];
        assert_eq!(at(0), 1.0, "starts at the first `from`");
        assert!(
            (at(500) - 2.0).abs() < 1e-9,
            "smooth is symmetric: halfway at 500 ms"
        );
        assert_eq!(at(1000), 3.0);
        assert!((at(1500) - 1.5).abs() < 1e-9, "the second run is linear");
        assert_eq!(at(2000), 0.0);
        assert_eq!(at(60_000), 0.0, "held after the last step");
        assert!(evaluate(&[], 0, HOME, SPIN).params.is_empty());
    }

    #[test]
    fn easings_agree_at_the_ends() {
        for e in [Easing::Smooth, Easing::Linear, Easing::In, Easing::Out] {
            assert_eq!(e.apply(0.0), 0.0);
            assert_eq!(e.apply(1.0), 1.0);
        }
        assert!(Easing::In.apply(0.5) < 0.5 && Easing::Out.apply(0.5) > 0.5);
    }

    #[test]
    fn parameter_steps_are_validated() {
        assert!(validate(&[param_step("a", 0.0, 1.0, 500)]).is_ok());
        assert!(validate(&[step(Action::Param, &[], 500)]).is_err());
        assert!(validate(&[param_step("", 0.0, 1.0, 500)]).is_err());
        assert!(validate(&[param_step("a", f64::NAN, 1.0, 500)]).is_err());
        assert!(validate(&[param_step("a", 0.0, f64::INFINITY, 500)]).is_err());
    }

    #[test]
    fn orbit_steps_turn_the_3d_view() {
        let turn = |yaw, pitch, zoom, ms| Step {
            orbit: Some(Orbit { yaw, pitch, zoom }),
            easing: Some(Easing::Linear),
            ..step(Action::Orbit, &[], ms)
        };
        let steps = vec![
            turn(0.9 + std::f64::consts::TAU, 0.45, 4.0, 1000),
            turn(0.0, 1.0, 4.0, 1000),
        ];
        let at = |t| evaluate(&steps, t, HOME, SPIN).orbit.unwrap();
        assert_eq!(at(0), SPIN);
        let half = at(500);
        assert!(
            (half.yaw - (0.9 + std::f64::consts::PI)).abs() < 1e-9,
            "a full turn is not shortened"
        );
        assert!((half.zoom - 2.0).abs() < 1e-9, "zoom is geometric");
        assert_eq!(at(1000).yaw, 0.9 + std::f64::consts::TAU);
        assert_eq!(
            at(2000),
            Orbit {
                yaw: 0.0,
                pitch: 1.0,
                zoom: 4.0
            }
        );
        assert_eq!(evaluate(&[], 0, HOME, SPIN).orbit, None);
    }

    #[test]
    fn orbit_steps_are_validated() {
        let with = |yaw, pitch, zoom| Step {
            orbit: Some(Orbit { yaw, pitch, zoom }),
            ..step(Action::Orbit, &[], 500)
        };
        assert!(validate(&[with(1.0, 0.5, 1.0)]).is_ok());
        assert!(validate(&[step(Action::Orbit, &[], 500)]).is_err());
        assert!(validate(&[with(f64::NAN, 0.5, 1.0)]).is_err());
        assert!(validate(&[with(1.0, 1.6, 1.0)]).is_err());
        assert!(validate(&[with(1.0, 0.5, 0.0)]).is_err());
        assert!(validate(&[with(1.0, 0.5, 9.0)]).is_err());
    }

    #[test]
    fn draw_grows_a_stroke_and_indicate_pulses_once() {
        let steps = vec![
            step(Action::Draw, &[4], 1000),
            Step {
                easing: Some(Easing::Linear),
                ..step(Action::Draw, &[5], 1000)
            },
            step(Action::Indicate, &[4], 1000),
        ];
        let at = |t| evaluate(&steps, t, HOME, SPIN);
        assert_eq!(at(0).alpha[&ObjectId(4)], 0.0, "hidden before its step");
        assert_eq!(at(0).alpha[&ObjectId(5)], 0.0);
        let mid = at(500);
        assert_eq!(
            mid.alpha[&ObjectId(4)],
            1.0,
            "visible at once so the stroke can grow"
        );
        assert!(
            (mid.draw[&ObjectId(4)] - 0.5).abs() < 1e-9,
            "smooth is halfway at the middle"
        );
        let later = at(1500);
        assert!(
            !later.draw.contains_key(&ObjectId(4)),
            "finished: drawn normally"
        );
        assert!(
            (later.draw[&ObjectId(5)] - 0.5).abs() < 1e-9,
            "the second step is linear"
        );
        let flash = at(2500);
        assert!(
            (flash.indicate[&ObjectId(4)] - 1.0).abs() < 1e-9,
            "the flash peaks in the middle"
        );
        assert!(
            at(3000).indicate.is_empty(),
            "and is gone when the step ends"
        );
        assert!(at(2100).indicate[&ObjectId(4)] < 0.5);
    }

    #[test]
    fn draw_and_indicate_need_targets() {
        assert!(validate(&[step(Action::Draw, &[], 500)]).is_err());
        assert!(validate(&[step(Action::Indicate, &[], 500)]).is_err());
        assert!(validate(&[
            step(Action::Draw, &[1], 500),
            step(Action::Indicate, &[1], 500)
        ])
        .is_ok());
    }

    #[test]
    fn a_crease_is_folded_and_opened_again_and_seen_from_then_on() {
        let fold = |ids: &[u32], back: bool| Step {
            from: Some(0.0),
            to: Some(1.0),
            back,
            ..step(Action::Fold, ids, 1000)
        };
        let steps = [fold(&[1], true), fold(&[2], false), fold(&[], false)];
        let at = |t| evaluate(&steps, t, HOME, SPIN);
        let first = Some(ObjectId(1));
        assert_eq!((at(0).fold, at(0).fold_along), (Some(0.0), first));
        assert_eq!(
            (at(0).alpha[&ObjectId(1)], at(300).alpha[&ObjectId(1)]),
            (0.0, 1.0)
        );
        assert_eq!((at(500).fold, at(500).fold_along), (Some(1.0), first));
        assert!(at(800).fold.is_some_and(|share| share > 0.0 && share < 1.0));
        // It is open at the end of the step, and the crease stays.
        assert_eq!(
            (at(1000).fold, at(1000).alpha[&ObjectId(1)]),
            (Some(0.0), 1.0)
        );
        assert_eq!(
            (at(2000).fold, at(2000).fold_along),
            (Some(1.0), Some(ObjectId(2)))
        );
        // Nothing jumps, not even where the paper is still folded along another crease: that one opens first.
        let mut last = at(0);
        for t in 1..=3000 {
            let now = at(t);
            let (a, b) = (last.fold.unwrap(), now.fold.unwrap());
            assert!((a - b).abs() < 0.01, "{a} to {b} at {t}");
            assert!(now.fold_along == last.fold_along || a.max(b) < 0.01, "{t}");
            last = now;
        }
        assert_eq!((last.fold, last.fold_along), (Some(1.0), None));
        assert!(validate(&[fold(&[1, 2], true)]).is_err());
        // It is written down only where it is so.
        let file = serde_json::to_string(&steps).unwrap();
        assert_eq!(file.matches("\"back\":true").count(), 1);
        assert!(!file.contains("\"back\":false"));
        assert_eq!(serde_json::from_str::<Vec<Step>>(&file).unwrap(), steps);
    }
}
