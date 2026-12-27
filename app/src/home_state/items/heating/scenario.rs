use r#macro::{EnumVariants, Id};
use serde::{Deserialize, Serialize};

use crate::{
    core::{
        domain::HeatingZone,
        time::DateTime,
        timeseries::{DataFrame, DataPoint},
        unit::{DegreeCelsius, Probability, p},
    },
    home_state::{
        Occupancy, Presence, Resident, Ventilation,
        calc::{DerivedStateProvider, StateCalculationContext},
    },
    t,
    trigger::{HeatingRequest, UserTrigger, UserTriggerExecution, UserTriggerId, UserTriggerTarget},
};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingControlMode {
    HeatingZone(HeatingZone),
}

#[derive(Debug, Clone, PartialEq, derive_more::Display, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ControlMode {
    Auto,
    #[display("Manual[{temperature}]")]
    Manual {
        temperature: DegreeCelsius,
        trigger_id: UserTriggerId,
    },
    #[display("Off")]
    Off {
        trigger_id: UserTriggerId,
    },
}

pub struct HeatingControlModeStateProvider;

impl DerivedStateProvider<HeatingControlMode, ControlMode> for HeatingControlModeStateProvider {
    fn calculate_current(&self, id: HeatingControlMode, ctx: &StateCalculationContext) -> Option<ControlMode> {
        let HeatingControlMode::HeatingZone(zone) = id;
        let Some(trigger) = ctx.active_trigger(UserTriggerTarget::Heating(zone)) else {
            return Some(ControlMode::Auto);
        };
        Some(control_mode(away(ctx)?, trigger))
    }
}

pub(super) fn away(ctx: &StateCalculationContext) -> Option<DataPoint<bool>> {
    Some(!ctx.get(Presence::AtHomeDennis)? & !ctx.get(Presence::AtHomeSabine)?)
}

fn control_mode(away: DataPoint<bool>, trigger: UserTriggerExecution) -> ControlMode {
    if trigger.timestamp.elapsed() > t!(1 hours) || (away.value && trigger.timestamp < away.timestamp) {
        return ControlMode::Auto;
    }
    let UserTrigger::Heating { request, .. } = trigger.trigger else {
        return ControlMode::Auto;
    };
    match request {
        HeatingRequest::Auto => ControlMode::Auto,
        HeatingRequest::Heat(temperature) => ControlMode::Manual {
            temperature,
            trigger_id: trigger.id,
        },
        HeatingRequest::Off => ControlMode::Off { trigger_id: trigger.id },
    }
}

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum HeatingScenario {
    HeatingZone(HeatingZone),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "room", content = "scenario", rename_all = "snake_case")]
pub enum Scenario {
    LivingRoom(LivingRoomScenario),
    Office(OfficeScenario),
    Bedroom(BedroomScenario),
    Kitchen(KitchenScenario),
    Bathroom,
}

impl std::fmt::Display for Scenario {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, EnumVariants)]
#[serde(rename_all = "snake_case")]
pub enum LivingRoomScenario {
    Away,
    BeforeAiring,
    Couch,
    Daytime,
    Night,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, EnumVariants)]
#[serde(rename_all = "snake_case")]
pub enum OfficeScenario {
    Away,
    BeforeAiring,
    Desk,
    Daytime,
    Night,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, EnumVariants)]
#[serde(rename_all = "snake_case")]
pub enum BedroomScenario {
    Away,
    BeforeAiring,
    Daytime,
    EveningReadiness,
    PreparingForBed,
    Sleeping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, EnumVariants)]
#[serde(rename_all = "snake_case")]
pub enum KitchenScenario {
    Away,
    BeforeAiring,
    Daytime,
    Night,
}

pub struct HeatingScenarioStateProvider;

impl DerivedStateProvider<HeatingScenario, Scenario> for HeatingScenarioStateProvider {
    fn calculate_current(&self, id: HeatingScenario, ctx: &StateCalculationContext) -> Option<Scenario> {
        let HeatingScenario::HeatingZone(zone) = id;
        if zone == HeatingZone::Bathroom {
            return Some(Scenario::Bathroom);
        }
        let routine = if away(ctx)?.value {
            Routine::Away
        } else {
            morning_routine(
                ctx.get(Ventilation::Room(zone.room_with_window()))
                    .map(|dp| dp.timestamp),
            )
        };
        let is_occupied = |item: Occupancy| {
            ctx.all_since(item, t!(1 hours ago))
                .is_some_and(|history| occupied(&history))
        };
        let resident = |item: Resident| ctx.get(item).is_some_and(|state| state.value);
        Some(match zone {
            HeatingZone::LivingRoom => {
                use LivingRoomScenario::*;
                Scenario::LivingRoom(match routine {
                    Routine::Away => Away,
                    Routine::BeforeAiring => BeforeAiring,
                    Routine::Home if is_occupied(Occupancy::LivingRoomCouch) => Couch,
                    Routine::Home if t!(22:00 - 5:30).is_now() => Night,
                    Routine::Home => Daytime,
                })
            }
            HeatingZone::RoomOfRequirements => {
                Scenario::Office(office(routine, is_occupied(Occupancy::RoomOfRequirementsDesk)))
            }
            HeatingZone::Bedroom => Scenario::Bedroom(bedroom(
                routine,
                resident(Resident::AnyoneSleeping),
                resident(Resident::PreparingForSleep),
            )),
            HeatingZone::Kitchen => {
                use KitchenScenario::*;
                Scenario::Kitchen(match routine {
                    Routine::Away => Away,
                    Routine::BeforeAiring => BeforeAiring,
                    Routine::Home if resident(Resident::AnyoneSleeping) || t!(22:00 - 5:30).is_now() => Night,
                    Routine::Home => Daytime,
                })
            }
            HeatingZone::Bathroom => Scenario::Bathroom,
        })
    }
}

fn occupied(history: &DataFrame<Probability>) -> bool {
    // Stay occupied through brief breaks, but don't enter comfort in the middle band.
    history
        .latest_where(|dp| dp.value >= p(0.7) || dp.value <= p(0.5))
        .is_some_and(|dp| dp.value >= p(0.7))
}

enum Routine {
    Away,
    BeforeAiring,
    Home,
}

fn morning_routine(last_ventilation_change: Option<DateTime>) -> Routine {
    if let Some(morning) = t!(5:20 - 12:30).active()
        && last_ventilation_change.is_none_or(|change| !morning.contains(&change))
    {
        Routine::BeforeAiring
    } else {
        Routine::Home
    }
}

fn office(routine: Routine, at_desk: bool) -> OfficeScenario {
    use OfficeScenario::*;
    match routine {
        Routine::Away => Away,
        Routine::BeforeAiring => BeforeAiring,
        Routine::Home if at_desk => Desk,
        Routine::Home if t!(20:00 - 5:30).is_now() => Night,
        Routine::Home => Daytime,
    }
}

fn bedroom(routine: Routine, sleeping: bool, preparing: bool) -> BedroomScenario {
    use BedroomScenario::*;
    match routine {
        Routine::Away => Away,
        Routine::BeforeAiring => BeforeAiring,
        Routine::Home if sleeping => Sleeping,
        Routine::Home if preparing => PreparingForBed,
        Routine::Home if t!(21:00 - 5:30).is_now() => EveningReadiness,
        Routine::Home => Daytime,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn leaving_cancels_earlier_requests_but_not_later_ones() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                let trigger = |timestamp, request| UserTriggerExecution {
                    id: 7_i64.into(),
                    trigger: UserTrigger::Heating {
                        zone: HeatingZone::Kitchen,
                        request,
                    },
                    timestamp,
                    active_from: None,
                    active_until: None,
                };
                let home = || DataPoint::new(false, t!(2 hours ago));
                assert_eq!(
                    control_mode(home(), trigger(t!(61 minutes ago), HeatingRequest::Off)),
                    ControlMode::Auto
                );
                assert_eq!(
                    control_mode(home(), trigger(t!(60 minutes ago), HeatingRequest::Off)),
                    ControlMode::Off {
                        trigger_id: 7_i64.into()
                    }
                );
                let mode = |timestamp, request| {
                    control_mode(DataPoint::new(true, t!(20 minutes ago)), trigger(timestamp, request))
                };
                assert_eq!(mode(t!(21 minutes ago), HeatingRequest::Off), ControlMode::Auto);
                assert_eq!(
                    mode(t!(20 minutes ago), HeatingRequest::Off),
                    ControlMode::Off {
                        trigger_id: 7_i64.into()
                    }
                );
                let temperature = DegreeCelsius(19.0);
                assert_eq!(
                    mode(t!(1 minutes ago), HeatingRequest::Heat(temperature)),
                    ControlMode::Manual {
                        temperature,
                        trigger_id: 7_i64.into()
                    }
                );
            })
            .await;
    }

    #[tokio::test]
    async fn desk_breaks_keep_comfort_only_after_high_occupancy_and_morning_airing() {
        DateTime::from_static_iso("2026-01-01T08:00:00Z")
            .at(t!(9:00))
            .eval_timeshifted(async {
                let desk = |previous| {
                    occupied(&DataFrame::new([
                        DataPoint::new(p(previous), t!(5 minutes ago)),
                        DataPoint::new(p(0.6), t!(now)),
                    ]))
                };
                assert_eq!(
                    office(morning_routine(Some(t!(5 hours ago))), desk(0.8)),
                    OfficeScenario::BeforeAiring
                );
                assert_eq!(office(morning_routine(Some(t!(1 hours ago))), desk(0.8)), OfficeScenario::Desk);
                assert_eq!(
                    office(morning_routine(Some(t!(1 hours ago))), desk(0.5)),
                    OfficeScenario::Daytime
                );
            })
            .await;
    }

    #[tokio::test]
    async fn readiness_precedes_tv_evidence_and_sleep_ends_preparation() {
        DateTime::from_static_iso("2026-01-01T20:30:00Z")
            .at(t!(21:30))
            .eval_timeshifted(async {
                assert_eq!(bedroom(Routine::Home, false, false), BedroomScenario::EveningReadiness);
                assert_eq!(bedroom(Routine::Home, false, true), BedroomScenario::PreparingForBed);
                assert_eq!(bedroom(Routine::Home, true, true), BedroomScenario::Sleeping);
                assert_eq!(bedroom(Routine::BeforeAiring, true, false), BedroomScenario::BeforeAiring);
            })
            .await;
    }
}
