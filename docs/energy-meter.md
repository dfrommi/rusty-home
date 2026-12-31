# Radiator allocation meters

The resident reads the radiator-mounted allocation meters by hand, almost daily. The resident describes each meter as tracking the temperature difference between its radiator and the room. Its display has no known physical unit or conversion; the resident understands the numbers as comparative values related to neighbors' readings, not as kWh. Treat them as raw readings. Do not infer physical heat delivery or convert them to energy without verified meter specifications and calibration.

The display alternates between the current-year value (without M) and the previous year’s closing value (M). Before the first regular reading of a new year, record the closing value for each radiator with existing open history. Never infer the display from submission order. A missing year-end value distorts cumulative comparisons.

The companion app displays German labels but submits stable radiator IDs. For historical comparisons use `energy_reading`, not `manual_observation`: only the former includes pre-cutover history and assigns closing values to the end of the year they cover. The observation retains the actual measurement time.
