use super::demand::HeatDemand;
use r#macro::{EnumVariants, Id};
use serde::{Deserialize, Serialize};

use crate::{
    core::{
        domain::Radiator,
        time::{DateTime, Duration},
        unit::{DegreeCelsius, Percent},
    },
    home_state::{
        ControlMode, HeatingActive, HeatingControlMode, HeatingSetPoint, PanelWarmth, PanelWarmthDemand, Temperature,
        ValveOpening,
        calc::{DerivedStateProvider, StateCalculationContext},
    },
    t,
};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingAction {
    Radiator(Radiator),
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingReason {
    Radiator(Radiator),
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub(super) struct RadiatorDecision {
    opening: Percent,
    action: RadiatorAction,
    reason: RadiatorReason,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Serialize, Deserialize, EnumVariants, derive_more::Display)]
#[serde(rename_all = "snake_case")]
pub enum RadiatorAction {
    Start,
    Increase,
    Hold,
    Decrease,
    Stop,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Serialize, Deserialize, EnumVariants, derive_more::Display)]
#[serde(rename_all = "snake_case")]
pub enum RadiatorReason {
    Off,
    UpperBound,
    Cooldown,
    RestartDelay,
    Manual,
    LowerBound,
    SustainedWarmth,
    Bedtime,
    InBand,
    Observing,
    PipeWarming,
    PanelWarm,
    AirWarming,
    NearUpperBound,
    OpeningLimit,
}

impl RadiatorDecision {
    fn stop(reason: RadiatorReason) -> Self {
        Self {
            opening: Percent(0.0),
            action: RadiatorAction::Stop,
            reason,
        }
    }
}

pub struct HeatingDecisionStateProvider;

impl DerivedStateProvider<HeatingAction, RadiatorAction> for HeatingDecisionStateProvider {
    fn calculate_current(&self, id: HeatingAction, ctx: &StateCalculationContext) -> Option<RadiatorAction> {
        let HeatingAction::Radiator(radiator) = id;
        Some(decision(radiator, ctx)?.action)
    }
}

impl DerivedStateProvider<HeatingReason, RadiatorReason> for HeatingDecisionStateProvider {
    fn calculate_current(&self, id: HeatingReason, ctx: &StateCalculationContext) -> Option<RadiatorReason> {
        let HeatingReason::Radiator(radiator) = id;
        Some(decision(radiator, ctx)?.reason)
    }
}

pub(super) fn target_opening(radiator: Radiator, ctx: &StateCalculationContext) -> Option<Percent> {
    Some(decision(radiator, ctx)?.opening)
}

fn decision(radiator: Radiator, ctx: &StateCalculationContext) -> Option<RadiatorDecision> {
    *ctx.heating.decisions[&radiator].get_or_init(|| calculate(radiator, ctx))
}

fn calculate(radiator: Radiator, ctx: &StateCalculationContext) -> Option<RadiatorDecision> {
    let zone = radiator.heating_zone();
    let mode = ctx.get(HeatingControlMode::HeatingZone(zone))?;
    let manual = match mode.value {
        ControlMode::Off { .. } => return Some(RadiatorDecision::stop(RadiatorReason::Off)),
        ControlMode::Manual { .. } => true,
        ControlMode::Auto => false,
    };
    let demand = HeatDemand {
        air: ctx.get(HeatingSetPoint::HeatingZone(zone))?.value,
        warmth: ctx.get(PanelWarmthDemand::HeatingZone(zone))?.value,
    };
    let room = ctx.get(zone.room_temperature())?.value;
    let away = super::scenario::away(ctx).is_some_and(|point| point.value);
    let limits = Limits::new(radiator, manual, away, demand.warmth);
    let panel_delta = ctx.get(radiator.surface_temperature()).map(|point| point.value - room);
    if let Some(reason) = limits.stop_reason(room, *demand.air.to(), panel_delta) {
        return Some(RadiatorDecision::stop(reason));
    }
    let panel_delta = panel_delta?;

    let active = ctx.get(HeatingActive::Radiator(radiator))?;
    let air_change = change_since(ctx, zone.room_temperature(), t!(15 minutes ago));
    let control = Control {
        limits,
        demand,
        room,
        panel_delta,
        air_change,
        manual,
    };
    if !active.value {
        // Initial idle reports are not closures. Only a new manual request bypasses a recent stop.
        let recently_stopped = active.timestamp.elapsed() < t!(10 minutes)
            && !(manual && mode.timestamp >= active.timestamp)
            && ctx
                .all_since(HeatingActive::Radiator(radiator), t!(10 minutes ago))
                .is_some_and(|history| history.iter().any(|point| point.value));
        let estimate = ctx
            .get(ValveOpening::BarelyWarm(radiator))
            .map_or_else(|| super::barely_warm_opening::fallback(&radiator), |point| point.value);
        return Some(control.idle(estimate, recently_stopped));
    }

    let configured = ctx.get(ValveOpening::Configured(radiator))?;
    // A restart can reuse the previous limit. Observe the actual start in that case.
    let elapsed = configured.timestamp.max(active.timestamp).elapsed();
    let since_start = active.timestamp.elapsed();
    let pipe_rise = if since_start < t!(15 minutes) {
        change_since(ctx, Temperature::RadiatorPipe(radiator), active.timestamp)
    } else {
        None
    };
    Some(control.running(configured.value, elapsed, pipe_rise))
}

fn change_since(ctx: &StateCalculationContext, id: Temperature, since: DateTime) -> Option<DegreeCelsius> {
    let current = ctx.get(id)?.value;
    let history = ctx.all_since(id, since)?;
    Some(current - history.prev_or_at(since)?.value)
}

struct Limits {
    min: Percent,
    step: Percent,
    max: Percent,
    warm: DegreeCelsius,
}

impl Limits {
    fn new(radiator: Radiator, manual: bool, away: bool, warmth: PanelWarmth) -> Self {
        let (min, step) = match radiator {
            Radiator::LivingRoomBig | Radiator::LivingRoomSmall | Radiator::RoomOfRequirements => (12.0, 5.0),
            Radiator::Bedroom | Radiator::Kitchen => (6.0, 3.0),
            Radiator::Bathroom => (10.0, 7.0),
        };
        let (max, warm) = if manual {
            (60.0, 14.0)
        } else if away {
            (30.0, 6.0)
        } else if warmth == PanelWarmth::None {
            (40.0, 8.0)
        } else {
            (50.0, 11.0)
        };
        Self {
            min: Percent(min),
            step: Percent(step),
            max: Percent(max),
            warm: DegreeCelsius(warm),
        }
    }

    fn stop_reason(
        &self,
        room: DegreeCelsius,
        upper: DegreeCelsius,
        panel_delta: Option<DegreeCelsius>,
    ) -> Option<RadiatorReason> {
        if room >= upper {
            Some(RadiatorReason::UpperBound)
        } else if panel_delta.is_some_and(|delta| delta > self.warm + DegreeCelsius(10.0)) {
            Some(RadiatorReason::Cooldown)
        } else {
            None
        }
    }

    fn clamp(&self, opening: Percent) -> Percent {
        opening.round().max(self.min).min(self.max)
    }
}

struct Control {
    limits: Limits,
    demand: HeatDemand,
    room: DegreeCelsius,
    panel_delta: DegreeCelsius,
    air_change: Option<DegreeCelsius>,
    manual: bool,
}

impl Control {
    // Provisional threshold for a panel near room temperature, not a warmth target.
    const COLD_PANEL_DELTA: DegreeCelsius = DegreeCelsius(2.0);

    fn near_upper_bound(&self) -> bool {
        let upper = *self.demand.air.to();
        self.room >= upper - (upper - *self.demand.air.from()) / 3.0
    }

    fn idle(&self, estimate: Percent, recently_stopped: bool) -> RadiatorDecision {
        use RadiatorReason::*;
        let reason = if recently_stopped {
            return RadiatorDecision::stop(RestartDelay);
        } else if self.manual {
            Manual
        } else if self.room <= *self.demand.air.from() {
            LowerBound
        } else if self.panel_delta < Self::COLD_PANEL_DELTA && !self.near_upper_bound() {
            match self.demand.warmth {
                PanelWarmth::Bedtime => Bedtime,
                PanelWarmth::Sustained if self.air_change.is_some_and(|delta| delta.0 < 0.0) => SustainedWarmth,
                _ => return RadiatorDecision::stop(InBand),
            }
        } else {
            return RadiatorDecision::stop(InBand);
        };
        RadiatorDecision {
            opening: self.limits.clamp(estimate),
            action: RadiatorAction::Start,
            reason,
        }
    }

    fn running(&self, current: Percent, elapsed: Duration, pipe_rise: Option<DegreeCelsius>) -> RadiatorDecision {
        use RadiatorReason::*;
        let limits = &self.limits;
        let warm = self.panel_delta >= limits.warm;
        let in_band = self.room > *self.demand.air.from();
        let rising = self.air_change.is_some_and(|change| change.0 > 0.0);
        let cooling = self.air_change.is_some_and(|change| change.0 < 0.0);
        let (requested, reason) = if limits.clamp(current) != current {
            (current, OpeningLimit)
        } else if elapsed < t!(10 minutes) {
            (current, Observing)
        } else if self.near_upper_bound() {
            (current - limits.step, NearUpperBound)
        } else if warm && in_band && !cooling {
            (current - limits.step, PanelWarm)
        } else if in_band {
            // The ceiling is a stop, not an air temperature to chase.
            (current, InBand)
        } else if warm && !cooling {
            (current, PanelWarm)
        } else if rising {
            (current, AirWarming)
        } else if self.panel_delta < Self::COLD_PANEL_DELTA && pipe_rise.is_some_and(|rise| rise.0 >= 1.0) {
            // Only defer the first increase. A missing rise says nothing about flow.
            (current, PipeWarming)
        } else {
            (current + limits.step, LowerBound)
        };
        let opening = limits.clamp(requested);
        let action = if opening > current {
            RadiatorAction::Increase
        } else if opening < current {
            RadiatorAction::Decrease
        } else {
            RadiatorAction::Hold
        };
        let reason = if opening != requested { OpeningLimit } else { reason };
        RadiatorDecision {
            opening,
            action,
            reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::range::Range;
    use DegreeCelsius as C;
    use RadiatorAction::*;

    fn control(warmth: PanelWarmth, manual: bool, room: f64, panel_delta: f64, air_change: f64) -> Control {
        Control {
            limits: Limits::new(Radiator::LivingRoomBig, manual, false, warmth),
            demand: HeatDemand {
                air: Range::new(C(19.6), C(20.0)),
                warmth,
            },
            room: C(room),
            panel_delta: C(panel_delta),
            air_change: Some(C(air_change)),
            manual,
        }
    }

    #[test]
    fn hard_stops_do_not_need_activity_or_history() {
        let limits = Limits::new(Radiator::LivingRoomBig, false, false, PanelWarmth::Sustained);
        assert_eq!(limits.stop_reason(C(20.0), C(20.0), None), Some(RadiatorReason::UpperBound));
        assert_eq!(limits.stop_reason(C(19.0), C(20.0), Some(C(21.0))), None);
        assert_eq!(
            limits.stop_reason(C(19.0), C(20.0), Some(C(21.1))),
            Some(RadiatorReason::Cooldown)
        );
    }

    #[test]
    fn only_explicit_warmth_or_manual_intent_can_start_inside_the_band() {
        use PanelWarmth::{Bedtime, Sustained};
        for (warmth, manual, room, panel, change, expected) in [
            (PanelWarmth::None, false, 19.6, 1.0, 0.0, Start),
            (PanelWarmth::None, false, 19.7, 1.0, -0.1, Stop),
            (PanelWarmth::None, true, 19.9, 5.0, 0.1, Start),
            (Sustained, false, 19.7, 1.0, -0.1, Start),
            (Sustained, false, 19.7, 1.0, 0.0, Stop),
            (Sustained, false, 19.7, 4.0, -0.1, Stop),
            (Sustained, false, 19.9, 1.0, -0.1, Stop),
            (Bedtime, false, 19.7, 1.0, 0.0, Start),
            (Bedtime, false, 19.7, 5.0, 0.0, Stop),
        ] {
            let result = control(warmth, manual, room, panel, change).idle(Percent(8.0), false);
            assert_eq!(result.action, expected);
            assert_eq!(result.opening, Percent(if expected == Start { 12.0 } else { 0.0 }));
        }
    }

    #[test]
    fn away_restricts_both_opening_and_surface_heat_unless_manually_overridden() {
        let away = Limits::new(Radiator::Kitchen, false, true, PanelWarmth::None);
        let manual = Limits::new(Radiator::Kitchen, true, true, PanelWarmth::None);
        assert_eq!(away.clamp(Percent(50.0)), Percent(30.0));
        assert_eq!(
            away.stop_reason(C(15.0), C(16.0), Some(C(16.1))),
            Some(RadiatorReason::Cooldown)
        );
        assert_eq!(manual.clamp(Percent(50.0)), Percent(50.0));
        assert_eq!(manual.stop_reason(C(15.0), C(16.0), Some(C(16.1))), None);
    }

    #[test]
    fn recent_closure_blocks_an_immediate_restart() {
        let control = control(PanelWarmth::Sustained, false, 19.7, 1.0, -0.1);
        assert_eq!(
            control.idle(Percent(20.0), true),
            RadiatorDecision::stop(RadiatorReason::RestartDelay)
        );
    }

    #[test]
    fn hot_setback_panel_does_not_chase_the_upper_bound() {
        for change in [0.0, 0.01] {
            let control = control(PanelWarmth::None, false, 19.7, 8.1, change);
            let result = control.running(Percent(20.0), t!(11 minutes), None);
            assert_eq!((result.action, result.opening), (Decrease, Percent(15.0)));
            assert_eq!(control.running(Percent(12.0), t!(11 minutes), None).action, Hold);
        }
    }

    #[test]
    fn warm_living_panel_holds_while_air_recovers_below_the_band() {
        for room in [19.27, 19.43] {
            let control = control(PanelWarmth::Sustained, false, room, 11.5, 0.16);
            let result = control.running(Percent(20.0), t!(11 minutes), None);
            assert_eq!(
                (result.action, result.opening, result.reason),
                (Hold, Percent(20.0), RadiatorReason::PanelWarm)
            );
        }
    }

    #[test]
    fn observe_before_stepping_and_only_defer_cold_increases_for_a_positive_pipe_signal() {
        let cold = control(PanelWarmth::None, false, 19.2, 1.0, -0.1);
        assert_eq!(
            cold.running(Percent(20.0), t!(9 minutes), None).reason,
            RadiatorReason::Observing
        );
        assert_eq!(
            cold.running(Percent(20.0), t!(10 minutes), Some(C(1.0))).reason,
            RadiatorReason::PipeWarming
        );
        for rise in [None, Some(C(0.9)), Some(C(-1.0))] {
            let result = cold.running(Percent(20.0), t!(10 minutes), rise);
            assert_eq!((result.action, result.opening), (Increase, Percent(25.0)));
        }
        assert_eq!(cold.running(Percent(40.0), t!(11 minutes), None).action, Hold);
    }
}
