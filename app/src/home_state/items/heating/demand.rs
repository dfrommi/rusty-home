use r#macro::{EnumVariants, Id};
use serde::{Deserialize, Serialize};

use super::super::moisture::AT_RISK_MARGIN;
use super::scenario::{
    BedroomScenario, ControlMode, HeatingControlMode, HeatingScenario, KitchenScenario, LivingRoomScenario,
    OfficeScenario, Scenario,
};
use crate::{
    core::{domain::HeatingZone, range::Range, unit::DegreeCelsius},
    home_state::{
        DewPointMargin, RiskOfMould,
        calc::{DerivedStateProvider, StateCalculationContext},
    },
    t,
};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum PanelWarmthDemand {
    Comfort(HeatingZone),
    HeatingZone(HeatingZone),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct HeatDemand {
    pub air: Range<DegreeCelsius>,
    pub warmth: PanelWarmth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, EnumVariants, derive_more::Display)]
#[serde(rename_all = "snake_case")]
pub enum PanelWarmth {
    None,
    Sustained,
    Bedtime,
}

impl HeatDemand {
    fn new(lower: f64, upper: f64, warmth: PanelWarmth) -> Self {
        Self {
            air: band(lower, upper),
            warmth,
        }
    }

    fn air_only(lower: f64, upper: f64) -> Self {
        Self::new(lower, upper, PanelWarmth::None)
    }
}

pub struct PanelWarmthDemandStateProvider;

impl DerivedStateProvider<PanelWarmthDemand, PanelWarmth> for PanelWarmthDemandStateProvider {
    fn calculate_current(&self, id: PanelWarmthDemand, ctx: &StateCalculationContext) -> Option<PanelWarmth> {
        match id {
            PanelWarmthDemand::Comfort(zone) => Some(comfort_demand(zone, ctx)?.warmth),
            // Building protection only requests air temperature, never panel warmth.
            PanelWarmthDemand::HeatingZone(zone) => match ctx.get(HeatingControlMode::HeatingZone(zone))?.value {
                ControlMode::Manual { .. } => Some(PanelWarmth::None),
                ControlMode::Auto | ControlMode::Off { .. } => Some(ctx.get(PanelWarmthDemand::Comfort(zone))?.value),
            },
        }
    }
}

pub(super) fn comfort_demand(zone: HeatingZone, ctx: &StateCalculationContext) -> Option<&HeatDemand> {
    ctx.heating.comfort[&zone]
        .get_or_init(|| Some(comfort(ctx.get(HeatingScenario::HeatingZone(zone))?.value)))
        .as_ref()
}

pub(super) fn building_protection(zone: HeatingZone, ctx: &StateCalculationContext) -> Range<DegreeCelsius> {
    if seasonal_setback() {
        return band(14.0, 15.0);
    }
    match zone {
        HeatingZone::Bedroom => bedroom_protection(
            ctx.get(RiskOfMould::Bedroom).map(|dp| dp.value),
            ctx.get(DewPointMargin::BedroomCorner).map(|dp| dp.value),
        ),
        HeatingZone::LivingRoom => band(16.0, 17.0),
        HeatingZone::RoomOfRequirements | HeatingZone::Kitchen => band(15.0, 16.0),
        HeatingZone::Bathroom => band(14.0, 15.0),
    }
}

pub(super) fn band(lower: f64, upper: f64) -> Range<DegreeCelsius> {
    Range::new(DegreeCelsius(lower), DegreeCelsius(upper))
}

pub(super) fn with_protection(comfort: Range<DegreeCelsius>, protection: Range<DegreeCelsius>) -> Range<DegreeCelsius> {
    // Neither requirement can lower the other's start or stop temperature.
    band(comfort.from().0.max(protection.from().0), comfort.to().0.max(protection.to().0))
}

fn seasonal_setback() -> bool {
    let now = t!(now);
    (3..=9).contains(&now.month()) && now.time().is_between(t!(7:00), t!(21:00))
}

fn comfort(scenario: Scenario) -> HeatDemand {
    use BedroomScenario as Bedroom;
    use KitchenScenario as Kitchen;
    use LivingRoomScenario as Living;
    use OfficeScenario as Office;

    if seasonal_setback() {
        // Keep the former seasonal ceiling and switching widths, without seeking warm panels.
        let lower = match scenario {
            Scenario::LivingRoom(Living::Couch) | Scenario::Office(Office::Desk) => 14.6,
            Scenario::Bedroom(Bedroom::Sleeping | Bedroom::BeforeAiring) => 14.2,
            _ => 14.0,
        };
        return HeatDemand::air_only(lower, 15.0);
    }

    match scenario {
        Scenario::LivingRoom(Living::Couch) => HeatDemand::new(19.6, 20.0, PanelWarmth::Sustained),
        Scenario::LivingRoom(Living::Daytime) => HeatDemand::air_only(18.0, 19.0),
        Scenario::LivingRoom(Living::Night | Living::BeforeAiring) => HeatDemand::air_only(17.5, 18.5),
        Scenario::LivingRoom(Living::Away) => HeatDemand::air_only(16.0, 17.0),

        Scenario::Office(Office::Desk) => HeatDemand::new(18.6, 19.0, PanelWarmth::Sustained),
        Scenario::Office(Office::Daytime) => HeatDemand::air_only(17.0, 18.0),
        Scenario::Office(Office::Night | Office::BeforeAiring) => HeatDemand::air_only(16.0, 17.0),
        Scenario::Office(Office::Away) => HeatDemand::air_only(15.0, 16.0),

        Scenario::Kitchen(Kitchen::Daytime) => HeatDemand::air_only(16.0, 17.0),
        Scenario::Kitchen(Kitchen::Night | Kitchen::BeforeAiring) => HeatDemand::air_only(15.5, 16.5),
        Scenario::Kitchen(Kitchen::Away) => HeatDemand::air_only(15.0, 16.0),

        Scenario::Bedroom(Bedroom::Away) => HeatDemand::air_only(15.5, 16.5),
        Scenario::Bedroom(Bedroom::Daytime | Bedroom::Sleeping | Bedroom::BeforeAiring) => {
            HeatDemand::air_only(16.0, 17.0)
        }
        Scenario::Bedroom(Bedroom::EveningReadiness) => HeatDemand::air_only(17.2, 18.0),
        Scenario::Bedroom(Bedroom::PreparingForBed) => HeatDemand::new(17.6, 18.0, PanelWarmth::Bedtime),
        Scenario::Bathroom => HeatDemand::air_only(14.0, 15.0),
    }
}

fn bedroom_protection(risk: Option<bool>, margin: Option<DegreeCelsius>) -> Range<DegreeCelsius> {
    // Only relax the normal floor with affirmative evidence of a dry corner.
    // The 5 K margin is provisional; the wall model has not seen prolonged frost.
    if risk == Some(false) && margin.is_some_and(|m| m.0 >= 5.0) {
        return band(15.5, 16.5);
    }
    // Drying can continue during recovery (3–4 K). Do not start extra heat for it.
    let wet = margin.is_some_and(|m| m.0 <= 0.0 || (risk == Some(true) && m < AT_RISK_MARGIN));
    if t!(21:00 - 5:30).is_now() && (wet || risk.is_none() || margin.is_none()) {
        band(17.2, 18.0)
    } else if wet {
        band(16.9, 17.5)
    } else {
        band(16.5, 17.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::time::DateTime;

    #[tokio::test]
    async fn winter_warmth_is_specific_to_the_occupied_position_or_actual_bedtime() {
        DateTime::from_static_iso("2026-01-01T22:00:00Z")
            .at(t!(23:00))
            .eval_timeshifted(async {
                assert_eq!(
                    comfort(Scenario::LivingRoom(LivingRoomScenario::Couch)),
                    HeatDemand::new(19.6, 20.0, PanelWarmth::Sustained)
                );
                assert_eq!(
                    comfort(Scenario::Office(OfficeScenario::Desk)),
                    HeatDemand::new(18.6, 19.0, PanelWarmth::Sustained)
                );
                assert_eq!(
                    comfort(Scenario::Kitchen(KitchenScenario::Night)),
                    HeatDemand::air_only(15.5, 16.5)
                );
                let bedroom = |scenario| comfort(Scenario::Bedroom(scenario));
                assert_eq!(
                    bedroom(BedroomScenario::PreparingForBed),
                    HeatDemand::new(17.6, 18.0, PanelWarmth::Bedtime)
                );
                assert_eq!(bedroom(BedroomScenario::EveningReadiness), HeatDemand::air_only(17.2, 18.0));
                let sleeping = bedroom(BedroomScenario::Sleeping);
                assert_eq!(with_protection(sleeping.air, bedroom_protection(None, None)), band(17.2, 18.0));
                for scenario in [BedroomScenario::Sleeping, BedroomScenario::BeforeAiring] {
                    let dry = bedroom_protection(Some(false), Some(DegreeCelsius(5.0)));
                    let demand = bedroom(scenario);
                    assert_eq!(demand.warmth, PanelWarmth::None);
                    assert_eq!(with_protection(demand.air, dry), band(16.0, 17.0));
                }
            })
            .await;
    }

    #[tokio::test]
    async fn only_a_safe_corner_allows_a_daytime_setback() {
        DateTime::from_static_iso("2026-01-01T12:00:00Z")
            .eval_timeshifted(async {
                let demand = |risk, margin: Option<f64>| {
                    with_protection(
                        comfort(Scenario::Bedroom(BedroomScenario::Daytime)).air,
                        bedroom_protection(risk, margin.map(DegreeCelsius)),
                    )
                };
                assert_eq!(demand(Some(false), Some(5.0)), band(16.0, 17.0));
                for (risk, margin) in [
                    (None, Some(5.0)),
                    (Some(false), None),
                    (Some(false), Some(2.0)),
                    (Some(true), Some(3.6)),
                ] {
                    assert_eq!(demand(risk, margin), band(16.5, 17.5));
                }
                for (risk, margin) in [(Some(true), Some(2.0)), (None, Some(0.0))] {
                    assert_eq!(demand(risk, margin), band(16.9, 17.5));
                }
            })
            .await;
    }
}
