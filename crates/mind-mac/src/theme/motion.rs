//! What: This file is responsible for the motion of the app. It has the springs that turn and
//! move small parts, such as the chevron of a toggle.
//! Why: the design standard gives each motion a duration. One copy of each value keeps the
//! motions of all the views the same.
//! How: constants. A spring keeps its speed when its target changes in the middle of a turn,
//! thus a fast double click does not make the part jump.

use gpui_kit::SpringConfig;

/// The turn of the chevron of a toggle: `duration-default`, 200 ms, with no overshoot. A
/// critically damped spring with a natural frequency of 46 per second settles to 0.1% of the
/// turn in about 200 ms (e^(-46·0.2)·(1 + 46·0.2) ≈ 0.001).
pub const CHEVRON_TURN: SpringConfig = SpringConfig::new(46. * 46., 2. * 46., 1.);
