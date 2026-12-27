use crate::{
    core::domain::Radiator,
    core::{
        time::DateTime,
        timeseries::{DataFrame, interpolate::LinearInterpolator},
        unit::{DegreeCelsius, Percent, RateOfChange},
    },
    t,
};

pub(super) fn estimate(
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

        // Ignore openings too small to produce a reliable response.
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
        tracing::debug!(%radiator, source="observed", opening=%min.opening, sample_age=%min.time.elapsed(),
            increase_per_hour = %min.increase.per_hour(), increasing = min.is_increasing,
            hot_and_holding = min.is_hot_and_holding, "Selected barely-warm opening"
        );
        return min.opening;
    }

    let fallback = fallback(radiator);
    tracing::debug!(%radiator, source="fallback", opening=%fallback, "No qualifying surface response");
    fallback
}

pub(super) fn fallback(radiator: &Radiator) -> Percent {
    match radiator {
        Radiator::LivingRoomBig | Radiator::LivingRoomSmall | Radiator::RoomOfRequirements | Radiator::Bathroom => {
            Percent(20.0)
        }
        Radiator::Bedroom | Radiator::Kitchen => Percent(8.0),
    }
}
