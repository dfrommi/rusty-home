use crate::{
    core::domain::Radiator,
    core::{
        time::DateTime,
        timeseries::{DataFrame, interpolate::LinearInterpolator},
        unit::{DegreeCelsius, Percent, RateOfChange},
    },
    home_state::calc::{DerivedStateProvider, StateCalculationContext},
    t,
};
use r#macro::{EnumVariants, Id};

#[derive(Debug, Copy, Clone, Hash, Eq, PartialEq, Id, EnumVariants)]
pub enum ValveOpening {
    Effective(Radiator),
    Configured(Radiator),
    Target(Radiator),
    BarelyWarm(Radiator),
}

pub struct ValveOpeningStateProvider;

impl DerivedStateProvider<ValveOpening, Percent> for ValveOpeningStateProvider {
    fn calculate_current(&self, id: ValveOpening, ctx: &StateCalculationContext) -> Option<Percent> {
        match id {
            ValveOpening::Effective(radiator) => {
                ctx.device_state(crate::device_state::EffectiveValveOpening::Radiator(radiator))?
                    .value
            }
            ValveOpening::Configured(radiator) => {
                ctx.device_state(crate::device_state::ValveOpeningLimit::Radiator(radiator))?
                    .value
            }
            ValveOpening::Target(radiator) => return super::target_valve_opening::target_valve_opening(radiator, ctx),
            ValveOpening::BarelyWarm(radiator) => {
                let radiator_temperatures = ctx.all_since(radiator.surface_temperature(), t!(3 hours ago))?;
                let room_temperatures = ctx.all_since(radiator.room_temperature(), t!(3 hours ago))?;
                let openings = ctx.all_since(radiator.effective_valve_opening(), t!(3 hours ago))?;
                estimate_barely_warm_surface(&radiator, radiator_temperatures, room_temperatures, openings)
            }
        }
        .into()
    }
}

fn estimate_barely_warm_surface(
    radiator: &Radiator,
    radiator_temperatures: DataFrame<DegreeCelsius>,
    room_temperatures: DataFrame<DegreeCelsius>,
    openings: DataFrame<Percent>,
) -> Percent {
    let offset = t!(5 minutes);
    let opening_lower_bound = Percent(5.0);

    struct Delta {
        opening: Percent,
        increase: RateOfChange<DegreeCelsius>,
        is_increasing: bool,
        is_hot_and_holding: bool,
        time: DateTime,
    }

    let mut delta_candidates: Vec<Delta> = Vec::new();

    let rad_above_room = DataFrame::by_reducing2(
        (&radiator_temperatures, LinearInterpolator),
        (&room_temperatures, LinearInterpolator),
        |rad_temp, room_temp| rad_temp.value - room_temp.value,
    );

    for dt in rad_above_room.iter_dt() {
        let Some(opening) = openings.prev_or_at(dt) else {
            continue;
        };

        //only realisic values
        if opening.value <= opening_lower_bound {
            continue;
        }

        let Some(prev_delta) = rad_above_room.at(dt - offset.clone(), LinearInterpolator) else {
            continue;
        };
        let Some(next_delta) = rad_above_room.at(dt + offset.clone(), LinearInterpolator) else {
            continue;
        };

        let roc = RateOfChange::from_dps(&prev_delta, &next_delta);

        let is_increasing = roc > RateOfChange::new(DegreeCelsius(2.0), t!(10 minutes));
        let is_hot_and_holding = prev_delta.value > DegreeCelsius(8.0)
            && next_delta.value > DegreeCelsius(8.0)
            && roc > RateOfChange::new(DegreeCelsius(-0.2), t!(10 minutes));

        if is_increasing || is_hot_and_holding {
            let causing_opening = openings
                .prev_or_at(dt - t!(5 minutes))
                .take_if(|d| d.value > opening_lower_bound)
                .unwrap_or(opening);
            delta_candidates.push(Delta {
                opening: causing_opening.value,
                increase: roc,
                is_increasing,
                is_hot_and_holding,
                time: dt,
            });
        }
    }

    if let Some(min) = delta_candidates
        .iter()
        .min_by(|a, b| a.opening.partial_cmp(&b.opening).unwrap_or(std::cmp::Ordering::Equal))
    {
        tracing::trace!(
            "Estimated barely warm surface opening for {:?} as {:?} (increase: {}/h, is_increasing: {}, is_hot_and_holding: {}, time: {:?})",
            radiator,
            min.opening,
            min.increase.per_hour(),
            min.is_increasing,
            min.is_hot_and_holding,
            min.time,
        );
        return min.opening;
    }

    //TODO requires heat quite often. If not found, expand search range, maybe to similar time range
    //on previous day

    //TODO should take outside temperature into account, as overall heating availability changes with it
    match radiator {
        Radiator::LivingRoomBig | Radiator::LivingRoomSmall | Radiator::RoomOfRequirements => Percent(20.0),
        Radiator::Bedroom | Radiator::Kitchen => Percent(8.0),
        Radiator::Bathroom => Percent(20.0),
    }
}
