---
name: swat-diagnose
description: Judge a SWAT+ run against observations and find what to change — load gauge discharge or water-level (stage, TMA, AWLR) records, compute NSE, KGE, PBIAS, RSR and Spearman, read what they say, check the water balance, and choose the parameters to calibrate. Use for "how good is the model", "NSE", "calibrate", "the model overestimates", "compare with the gauge".
---

# Diagnosing a SWAT+ run

1. **Observations:** `swat.observed` with the CSV's `path` and `kind` "flow" (m³/s) or "stage" (m, a
   water level). Dates may be yyyy-mm-dd or dd/mm/yyyy (`dayFirst` false for mm/dd/yyyy), with a
   decimal comma after semicolons, and `missing` for a no-data value such as -9999. Readings of one
   day are averaged. Report the days, the period, and what was left out.
2. **The gauge's channel:** the run needs channel_sd printed daily (skill swat-run-results). Find the
   channel at the gauge by its name or unit (`swat.output.read` on channel_sd_day, or the user's map)
   and pick it with `match` or `unit`.
3. **Fit:** `swat.metrics` with `observed` and the channel. Keep a calibration period and a validation
   period apart (`from`, `to`): calibrate on one, report the other untouched. `step` month gives the
   Moriasi et al. (2007) verdict for monthly flow (satisfactory when NSE > 0.50, RSR ≤ 0.70 and
   |PBIAS| ≤ 25 %); daily values judge timing and peaks. `swat.chart` with the same parameters draws
   it.
4. **Reading the figures:**
   - PBIAS here is positive when the simulation is too large (Moriasi's sign is the opposite): state
     the convention when you report it.
   - KGE splits the error into beta (the ratio of means: volume), alpha (the ratio of standard
     deviations: variability) and r (the correlation: timing). Name the part that is off rather than
     only the KGE.
   - NSE weighs peaks heavily: a good r or Spearman with a poor NSE means the shape is right and the
     magnitudes are not.
5. **Stage records:** without a rating curve, the run's flow is compared with stage through a curve
   fitted to that run. That judges timing and shape, not volume: a run that loses water fits as well,
   through a different curve. The reply's Spearman of flow against stage needs no curve at all. Volume
   comes only from measured discharges (a curve from them, given as `rating` with a, b and h0, makes
   stage judge volume too) or from the water balance (`swat.balance`). Say this whenever stage is all
   there is.
6. **Where to look** (common SWAT practice, Arnold et al., 2012; check each change with a run):
   - Too much water overall (beta above 1): more ET (a lower ESCO, a higher EPCO, in *hydrology.hyd*)
     or more deep seepage (RCHG_DP in *aquifer.aqu*, deep_seep in *cal_parms.cal*). Too little: the
     opposite.
   - Peaks too high and baseflow too low: a lower CN2 (*cntable.lum*, by hydrologic group, or
     *calibration.cal*), more percolation (PERCO), or a smaller SURLAG (*parameters.bsn*), which holds
     back more of the surface runoff.
   - Recessions too fast or too slow: ALPHA_BF (*aquifer.aqu*, alpha in *cal_parms.cal*; smaller is
     slower); FLO_MIN for when return flow starts and stops; REVAP and REVAP_MIN for water taken back
     up from the aquifer.
   - The baseflow fraction of `swat.balance` beside the gauge's own (from a baseflow filter of its
     daily flows) tells whether runoff or groundwater is off.
   The names in *cal_parms.cal* differ from the files' columns: alpha is ALPHA_BF, deep_seep RCHG_DP,
   revap_co REVAP, canmx CAN_MAX. `swat.find` shows where each is.
7. **Change and check:** one group of parameters at a time with the skill swat-edit, within
   *cal_parms.cal*'s ranges, then `swat.run`, `swat.compare` and `swat.metrics` again. Keep a list of
   the runs: what changed and their figures (`swat.runs` has the changes). After calibrating, report the
   validation period and the water balance, not only the best NSE.

Report figures with their period, step and object, and say what the observations can't show.
