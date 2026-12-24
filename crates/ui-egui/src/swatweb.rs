//! A SWAT+ project run in the browser (RustGIS-SwatPlus, A1.1). `swat.run` asked in the app (the
//! ribbon, Command Search) starts the run on the session
//! ([`rustgis_engine::cmd::swat::web_start`]) and hands it to the page (`Services::swat_run`),
//! which runs the engine's WebAssembly module in a Web Worker, so the window keeps drawing. The
//! status bar shows the simulated days and Cancel, which ends the worker. When the run ends, the
//! session gets its outcome ([`rustgis_engine::cmd::swat::web_complete`]) and
//! `swat.run {"landed"}` records it, as a run of the program is recorded on the desktop: never a
//! blocking call, as GeoLibre's tools run in the browser.
//!
//! The desktop runs the program on a thread of its own instead (`readjob`), and has no
//! `swat_run` service, so nothing here starts there.

use std::sync::{Arc, Mutex};

use egui::Ui;
use rustgis_engine::cmd::swat::{WebEnd, web_complete, web_start};
use serde_json::{Value, json};

use crate::theme::Tokens;
use crate::{RustGisApp, i18n};

/// A browser run's state, shared with the page's script: the days simulated so far and in all,
/// whether Cancel was pressed, and how the run ended.
#[derive(Default)]
pub struct Shared {
    pub done: u64,
    pub days: u64,
    /// Cancel: the page ends the worker and answers [`WebEnd::Stopped`].
    pub stop: bool,
    pub ended: Option<WebEnd>,
}

/// Where the page and the app meet for one run.
pub type SwatSlot = Arc<Mutex<Shared>>;

/// The run under way.
pub struct Running {
    id: u64,
    slot: SwatSlot,
}

/// Whether `swat.run` is the page's to run here: in the browser (which has the service), and not
/// a run being landed.
pub fn runs_here(app: &RustGisApp, id: &str, params: &Value) -> bool {
    id == "swat.run" && app.services.swat_run.is_some() && params.get("landed").is_none()
}

/// Starts `swat.run` in the page: the project as edited goes to the engine's module, and the
/// answer says the run goes on. Asked by the user (the app's own dispatch), as a GeoLibre tool's
/// run is started from its form.
pub fn start(app: &mut RustGisApp, params: Value) -> Result<Value, String> {
    let mark = app.session.notice_mark();
    if app.ui.swat_web.is_some() {
        let e = tl!("A SWAT+ run is already running: wait for it, or cancel it").to_string();
        app.command_failed("swat.run", &e, mark);
        return Err(e);
    }
    let params = if params.is_null() { json!({}) } else { params };
    let run = web_start(&mut app.session, &params).inspect_err(|e| app.command_failed("swat.run", e, mark))?;
    let (id, files) = (run.id, run.files);
    let slot: SwatSlot = Arc::default();
    match &app.services.swat_run {
        Some(go) => go(run, slot.clone()),
        None => return Err("this app can't run SWAT+ projects in the page".into()),
    }
    app.ui.swat_web = Some(Running { id, slot });
    app.session.notify(i18n::fmt("Running the SWAT+ project in the browser ({files} files)…", &[("files", &files.to_string())]), false);
    Ok(
        json!({"started": true, "files": files, "note": "the run goes on in the page: the status bar shows its days and Cancel, and swat.runs lists it once it ends"}),
    )
}

/// Lands the run once the page says it ended: hands the outcome to the session and records it
/// (`swat.run {"landed"}`), saying how it went.
pub fn poll(app: &mut RustGisApp, ctx: &egui::Context) {
    let Some(running) = &app.ui.swat_web else { return };
    let ended = running.slot.lock().unwrap_or_else(|e| e.into_inner()).ended.take();
    let Some(end) = ended else {
        // The page repaints as the days go; this keeps the bar moving if it can't.
        ctx.request_repaint_after(std::time::Duration::from_millis(250));
        return;
    };
    let id = running.id;
    app.ui.swat_web = None;
    let stopped = matches!(end, WebEnd::Stopped);
    if let Err(e) = web_complete(&mut app.session, id, end) {
        app.session.notify(e, true);
        return;
    }
    // Cancelled by the user: nothing is recorded, and it's no error.
    if stopped {
        let _ = app.session.run("swat.run", &json!({"landed": id}));
        app.session.notify(tl!("The SWAT+ run was stopped: nothing was recorded").to_string(), false);
        return;
    }
    let mark = app.session.notice_mark();
    match app.run("swat.run", json!({"landed": id})) {
        Ok(record) => {
            let n = record["run"].as_u64().unwrap_or(0).to_string();
            let tables = record["tables"].as_array().map_or(0, Vec::len).to_string();
            let seconds = format!("{:.1}", record["seconds"].as_f64().unwrap_or(0.0));
            app.session.notify(
                i18n::fmt(
                    "SWAT+ run {n} finished in {seconds} s: {tables} tables (Download SWAT+ Tables saves them)",
                    &[("n", &n), ("seconds", &seconds), ("tables", &tables)],
                ),
                false,
            );
        }
        Err(e) => app.command_failed("swat.run", &e, mark),
    }
}

/// Whether a browser run is under way (the status bar shows it).
pub fn busy(app: &RustGisApp) -> bool {
    app.ui.swat_web.is_some()
}

/// The run's days and Cancel, in the status bar.
pub fn status(app: &mut RustGisApp, ui: &mut Ui, t: &Tokens) {
    let Some(running) = &app.ui.swat_web else { return };
    let (done, days, stopping) = {
        let s = running.slot.lock().unwrap_or_else(|e| e.into_inner());
        (s.done, s.days, s.stop)
    };
    ui.spinner();
    let doing = if stopping { tl!("Stopping the SWAT+ run…") } else { tl!("Running SWAT+…") };
    ui.label(egui::RichText::new(doing).size(11.5).color(t.text_dim));
    if days > 0 {
        let f = (done as f32 / days as f32).min(1.0);
        ui.add(egui::ProgressBar::new(f).show_percentage().desired_width(120.0).desired_height(12.0))
            .on_hover_text(i18n::fmt("{done} of {days} days simulated", &[("done", &done.to_string()), ("days", &days.to_string())]));
    }
    if ui.add_enabled(!stopping, egui::Button::new(tl!("Cancel")).small()).on_hover_text(tl!("Stop the run; nothing is recorded")).clicked()
    {
        running.slot.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
    }
}

/// Download SWAT+ Tables (`ui.swatTables`): the last browser run's tables, as the tar archive the
/// engine's module gave.
pub fn download_tables(app: &mut RustGisApp) -> Result<Value, String> {
    let Some(download) = &app.services.download else {
        return Err(tl!("On the desktop a run's tables are in its folder (SWAT+ Runs names it)").into());
    };
    let (name, tar) = rustgis_engine::cmd::swat::web_tables(&app.session).ok_or(tl!("No SWAT+ run has finished in this page yet"))?;
    let bytes = tar.len();
    download(&name, tar.to_vec())?;
    Ok(json!({"downloaded": name, "bytes": bytes}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scenario of the engine's tests, zipped: file.cio and the files it names.
    fn project_zip() -> String {
        use base64::Engine;
        use std::io::Write;
        let files = [
            (
                "file.cio",
                "file.cio: test\nsimulation        time.sim          print.prt         object.cnt\nhru               hru-data.hru      null\n",
            ),
            ("time.sim", "time.sim: test\nday_start  yrc_start  day_end  yrc_end  step\n       0       2015        0     2016     0\n"),
            ("object.cnt", "object.cnt: test\nname  ls_area  tot_area  obj  hru  lhru  rtu\nbasin  100.0  100.0  3  2  0  1\n"),
            ("hru-data.hru", "hru-data.hru: test\nid  name  topo  hydro  soil  lu_mgt\n1  hru001  topohru001  hyd001  s1  agrl_lum\n"),
        ];
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in files {
            w.start_file(format!("TxtInOut/{name}"), zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(text.as_bytes()).unwrap();
        }
        base64::engine::general_purpose::STANDARD.encode(w.finish().unwrap().into_inner())
    }

    /// The module's answer: a table and run.json, as a tar archive.
    fn answer() -> Vec<u8> {
        let report = br#"{"version":"1.2.0","ok":true,"error":null,"notes":[],"tables":["basin_wb_aa.txt"]}"#;
        rustgis_engine::swat_run::web::input_tar(&[("basin_wb_aa.txt".into(), b"t\n".to_vec()), ("run.json".into(), report.to_vec())])
            .unwrap()
    }

    /// With a page that runs it: Run SWAT+ Project starts the run, the status bar's Cancel reaches
    /// the page, and a run that ends is recorded and its tables can be downloaded.
    #[test]
    fn a_run_in_the_page_starts_lands_and_downloads() {
        let mut app = RustGisApp::new(rustgis_engine::Session::new(rustgis_engine::Project::default()));
        let started: Arc<Mutex<Vec<(u64, u32, SwatSlot)>>> = Arc::default();
        let seen = started.clone();
        app.services.swat_run = Some(Box::new(move |run, slot| seen.lock().unwrap().push((run.id, run.flags, slot))));
        let downloads: Arc<Mutex<Vec<(String, usize)>>> = Arc::default();
        let got = downloads.clone();
        app.services.download = Some(Box::new(move |name: &str, bytes: Vec<u8>| {
            got.lock().unwrap().push((name.to_string(), bytes.len()));
            Ok(())
        }));
        app.run("swat.open", json!({"data": project_zip()})).unwrap();

        let r = app.run("swat.run", json!({})).unwrap();
        assert_eq!(r["started"], true);
        assert!(busy(&app));
        assert!(app.run("swat.run", json!({})).unwrap_err().contains("already running"));
        let (id, flags, slot) = started.lock().unwrap().first().map(|(i, f, s)| (*i, *f, s.clone())).unwrap();
        assert_eq!(flags, 2, "text tables, faithful");

        // The page counts the days; nothing lands before it ends.
        {
            let mut s = slot.lock().unwrap();
            s.done = 300;
            s.days = 731;
        }
        let ctx = egui::Context::default();
        poll(&mut app, &ctx);
        assert!(busy(&app));

        slot.lock().unwrap().ended = Some(WebEnd::Done { output: answer(), seconds: 2.0, days: 731 });
        poll(&mut app, &ctx);
        assert!(!busy(&app));
        let runs = app.run("swat.runs", json!({})).unwrap();
        assert_eq!(runs["runs"][0]["ok"], true);
        assert_eq!(runs["runs"][0]["days"], 731);
        assert!(app.session.notices_since(0).iter().any(|n| n.text.contains("SWAT+ run 1 finished")));
        let _ = id;

        app.run("ui.swatTables", Value::Null).unwrap();
        assert_eq!(downloads.lock().unwrap().first().map(|(n, _)| n.clone()), Some("swat-run-0001.tar".to_string()));

        // Cancelled: the page is told, answers Stopped, and nothing more is recorded.
        app.run("swat.run", json!({})).unwrap();
        let slot = started.lock().unwrap().last().map(|(_, _, s)| s.clone()).unwrap();
        app.ui.swat_web.as_ref().unwrap().slot.lock().unwrap().stop = true;
        assert!(slot.lock().unwrap().stop, "the page sees Cancel");
        slot.lock().unwrap().ended = Some(WebEnd::Stopped);
        poll(&mut app, &ctx);
        assert!(!busy(&app));
        let said = app.session.notices_since(0);
        assert!(said.iter().any(|n| n.text.contains("was stopped") && !n.error), "said, as no error");
        assert_eq!(app.run("swat.runs", json!({})).unwrap()["runs"].as_array().map(Vec::len), Some(1));
    }

    /// Without the page's service (the desktop), `swat.run` isn't started here.
    #[test]
    fn the_desktop_does_not_run_in_a_page() {
        let app = RustGisApp::new(rustgis_engine::Session::new(rustgis_engine::Project::default()));
        assert!(!runs_here(&app, "swat.run", &json!({})));
    }
}
