"""Fit occupancy log-odds to the original synthetic presence histories (Python 3.10+)."""

from math import exp, log
from statistics import linear_regression

# Target probability and intervals of presence in minutes ago (older, newer).
LONG = [
    (0.90, [(60, 0)]),
    (0.10, []),
    (0.50, [(15, 2), (1, 0)]),
    (0.60, [(60, 20), (1, 0)]),
    (0.40, [(10, 0)]),
    (0.70, [(60, 5), (4, 3), (2, 1)]),
]
SHORT = [
    (0.99, [(60, 0)]),
    (0.98, [(10, 0)]),
    (0.80, [(3, 0)]),
    (0.70, [(5, 4), (3, 2), (1, 0)]),
    (0.20, [(2, 1.5)]),
    (0.05, [(60, 3)]),
    (0.13, []),
]


def weighted_hours(intervals, tau):
    # Same last-seen integral as DataFrameStatsExt::weighted_aged_sum.
    return tau / 60 * sum(exp(-end / tau) - exp(-start / tau) for start, end in intervals)


for tau, samples in [(30, LONG), (4, SHORT)]:
    features = [weighted_hours(intervals, tau) for _, intervals in samples]
    targets = [log(p / (1 - p)) for p, _ in samples]
    weight, prior = linear_regression(features, targets)
    print(f'{tau} min: prior={prior}, weight={weight}')
    for (target, intervals), x in zip(samples, features):
        estimate = 1 / (1 + exp(-prior - weight * x))
        print(f'  {intervals}: target={target:.2f}, estimate={estimate:.6f}')
