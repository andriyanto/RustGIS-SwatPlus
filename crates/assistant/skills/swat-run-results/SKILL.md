---
name: swat-run-results
description: Run a SWAT+ model and read what it gives — run it with the swatplus-rust engine, choose what it prints, list and read its output tables, the basin's water balance, two runs side by side, a run's figures on the map, a hydrograph. Use for "run the model", "what did the run give", "water balance", "compare the runs", "map the flow", "plot the hydrograph".
---

# Running a SWAT+ model and reading its results

The model is run by the swatplus-rust engine, a program of its own (`search_commands` "swat" lists the
commands). Open the project first (skill swat-model).

1. **The engine:** `swat.engine` says which program is used and its version. With none, offer
   `swat.installEngine` (downloads the pinned release and checks it) or `swat.setEngine` with the
   program's `path`.
2. **What a run prints:** *print.prt* decides which tables are written: a row per object (basin_wb,
   channel_sd, aquifer, hru_wb, lsunit_wb, …) with y or n under daily, monthly, yearly and avann
   (average annual). Its first nyskip years are warm-up and aren't printed. Run `swat.check` first: if
   its reply has print_rows_out_of_order, SWAT+ reads those rows by position and they go to other
   objects (a SWAT+ Editor 2.x file with an hru_cb row prints the aquifers when channel_sd is asked
   for). Then first set the labels flag, the second on the csvout line (named dbout or use_obj_lbls),
   to y: `swat.set` `{"file": "print.prt", "column": "dbout", "value": "y"}`. To turn a table on:
   `swat.set` `{"file": "print.prt", "column": "daily", "match": "channel_sd", "value": "y"}`. Daily HRU
   or landscape unit tables of a large basin are very long: ask for daily output only where it's
   needed, usually channel_sd for the gauges.
3. **Run:** `swat.run`. It runs the project as edited (the edits needn't be saved) in a folder of its
   own, run-NNNN, recorded in *run.json* and by `swat.runs`. `fixSwat` corrects SWAT+'s known bugs, so
   results then differ from SWAT+: use it only when the user asks, and say so. Report the run's number,
   period and days, and its notes (an object not simulated is a note, not a crash). In the desktop app
   a run shows its progress and can be cancelled.
4. **Tables:** `swat.output.list` lists a run's tables (`run`: a run's number or a folder; by default
   the last run). `swat.output.read` gives a table's statistics over the rows picked (`match` or `unit`
   for objects, `from` and `to` for dates, `columns`) and the first rows. Say the object, the period
   and the unit when you give a figure: channel_sd flows (flo_in, flo_out) are m³/s, the water balance
   tables (hru_wb, lsunit_wb, basin_wb) mm.
5. **Water balance:** `swat.balance` gives the basin's average annual balance in mm (precipitation,
   ET, surface runoff, lateral flow, percolation, water yield, the aquifers' return flow, recharge and
   deep seepage), its ratios to precipitation, and the baseflow fraction. Over the years,
   precipitation goes to ET, water yield, percolation and storage; set the figures beside what is
   known of the basin (regional ET, the gauge's baseflow share) rather than fixed ranges.
6. **Two runs:** `swat.compare` with `runs` (two runs' numbers or folders) and a `table`: each column's
   statistics in both and the change of its mean, overall and by object. Use it after a parameter
   change to see what moved.
7. **On the map:** `swat.map` copies a layer (subbasins, landscape units or channels) with each
   feature's figure from a table (`stat`: mean, sum, min or max over the rows picked) and colours it.
   `field` is the layer's field whose values are the table's gis_id (`key`): compare a few values
   first. In QSWAT+ layers that is usually Channel for channels and Subbasin for subbasins. The reply
   says how many features matched; say so when some didn't.
8. **Hydrograph:** `swat.chart` writes an SVG hydrograph of one object's daily series (`step` month for
   monthly means), with an observed series and its fit statistics when `observed` names one (skill
   swat-diagnose), and the series as CSV beside it. Give the user the file's path: it opens in a
   browser and goes into reports.

In a confidential project the replies carry statistics only, without object names; don't ask the user
to lift that. The long reads (`swat.output.read`, `swat.compare`, `swat.metrics`, `swat.chart`,
`swat.map`) go through a large basin's tables a row at a time: pick objects and dates to keep them
short.
