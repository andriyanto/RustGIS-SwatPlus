//! SWAT+ projects run in the browser (RustGIS-SwatPlus): the engine's WebAssembly module,
//! `swat_wasm.wasm`, published beside the app by the web build (`fetch-swat-wasm.sh`), loaded the
//! first time a run starts, checked against the SHA-256 the code pins, and run in a Web Worker so
//! the page keeps drawing. The engine is LGPL-2.1 and RustGIS-SwatPlus Apache-2.0: the module is
//! loaded and run, never linked (swatplus-rust's decision K11).
//!
//! The module needs no JavaScript glue (swatplus-rust's `docs/runner.md`): `swat_alloc`,
//! `swat_run` and `swat_free`, and `env.swat_progress(done, days)` at each whole percent of the
//! simulated days. Cancel ends the worker.

use rustgis_ui_egui::rustgis_engine::cmd::swat::{WebEnd, WebRun};
use rustgis_ui_egui::rustgis_engine::swat_run::web::{MODULE, MODULE_SHA256};
use rustgis_ui_egui::swatweb::SwatSlot;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = r#"
let compiled = null;
let compiledFor = null;
async function hex(buf) {
  const d = new Uint8Array(await crypto.subtle.digest("SHA-256", buf));
  return Array.from(d, (b) => b.toString(16).padStart(2, "0")).join("");
}
// The module, fetched from the site and compiled once a page; a failure is tried again next run.
function engine(path, sha) {
  if (!compiled || compiledFor !== path + " " + sha) {
    compiledFor = path + " " + sha;
    compiled = (async () => {
      const url = new URL(path, document.baseURI).href;
      const r = await fetch(url);
      if (!r.ok) {
        throw new Error(`the SWAT+ engine's module isn't on this site (${url}: HTTP ${r.status}); the web build puts it there with apps/rustgis-web/fetch-swat-wasm.sh`);
      }
      const bytes = await r.arrayBuffer();
      const got = await hex(bytes);
      if (got !== sha) {
        throw new Error(`the SWAT+ engine's module at ${url} isn't the release this app was tested with (its SHA-256 is ${got})`);
      }
      return await WebAssembly.compile(bytes);
    })();
    compiled.catch(() => { compiled = null; });
  }
  return compiled;
}
// The worker: instantiates the module, runs the project, and posts the days and the answer.
const WORKER = `
onmessage = async (e) => {
  const { module, input, flags } = e.data;
  try {
    const inst = await WebAssembly.instantiate(module, {
      env: { swat_progress: (done, days) => postMessage({ progress: [done, days] }) },
    });
    const x = inst.exports;
    const ptr = x.swat_alloc(input.length);
    new Uint8Array(x.memory.buffer, ptr, input.length).set(input);
    const res = x.swat_run(ptr, input.length, flags);
    x.swat_free(ptr, input.length);
    const len = new DataView(x.memory.buffer).getUint32(res, true);
    const out = new Uint8Array(x.memory.buffer, res + 4, len).slice();
    x.swat_free(res, len + 4);
    postMessage({ done: out }, [out.buffer]);
  } catch (err) {
    postMessage({ error: "the engine stopped unexpectedly (" + String((err && err.message) || err) + ")" });
  }
};`;
export async function swat_run(path, sha, input, flags, progress, still) {
  const module = await engine(path, sha);
  if (!still()) return { stopped: true };
  const url = URL.createObjectURL(new Blob([WORKER], { type: "text/javascript" }));
  const worker = new Worker(url);
  URL.revokeObjectURL(url);
  const t0 = performance.now();
  return await new Promise((resolve, reject) => {
    const end = () => { clearInterval(timer); worker.terminate(); };
    // Cancel is looked at five times a second; ending the worker stops the engine at once.
    const timer = setInterval(() => { if (!still()) { end(); resolve({ stopped: true }); } }, 200);
    worker.onmessage = (e) => {
      const m = e.data;
      if (m.progress) progress(m.progress[0], m.progress[1]);
      else if (m.done) { end(); resolve({ output: m.done, seconds: (performance.now() - t0) / 1000 }); }
      else if (m.error) { end(); reject(new Error(m.error)); }
    };
    worker.onerror = (e) => { end(); reject(new Error((e && e.message) || "the SWAT+ engine's worker stopped")); };
    worker.postMessage({ module, input, flags }, [input.buffer]);
  });
}
"#)]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn swat_run(
        path: &str,
        sha: &str,
        input: js_sys::Uint8Array,
        flags: u32,
        progress: &js_sys::Function,
        still: &js_sys::Function,
    ) -> Result<JsValue, JsValue>;
}

fn js_error(e: &JsValue) -> String {
    match e.dyn_ref::<js_sys::Error>() {
        Some(err) => String::from(err.message()),
        None => e.as_string().unwrap_or_else(|| format!("{e:?}")),
    }
}

fn get(obj: &JsValue, key: &str) -> JsValue {
    js_sys::Reflect::get(obj, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
}

/// Runs `job` with the engine's module in a Web Worker: the days go into `slot` as they come, and
/// how the run ended once it has (the module's answer, Cancel, or why it couldn't run).
pub fn run(job: WebRun, slot: SwatSlot, ctx: egui::Context) {
    wasm_bindgen_futures::spawn_local(async move {
        let WebRun { input, flags, .. } = job;
        // Copied into the page's memory and handed to the worker; the app's copy goes now.
        let array = js_sys::Uint8Array::from(input.as_slice());
        drop(input);
        let (days_slot, days_ctx) = (slot.clone(), ctx.clone());
        let progress = Closure::<dyn Fn(f64, f64)>::new(move |done: f64, days: f64| {
            if let Ok(mut s) = days_slot.lock() {
                s.done = done as u64;
                s.days = days as u64;
            }
            days_ctx.request_repaint();
        });
        let stop_slot = slot.clone();
        let still = Closure::<dyn Fn() -> bool>::new(move || stop_slot.lock().map(|s| !s.stop).unwrap_or(false));
        let end =
            match swat_run(MODULE, MODULE_SHA256, array, flags, progress.as_ref().unchecked_ref(), still.as_ref().unchecked_ref()).await {
                Err(e) => WebEnd::Failed(js_error(&e)),
                Ok(v) if get(&v, "stopped").as_bool() == Some(true) => WebEnd::Stopped,
                Ok(v) => {
                    let output = js_sys::Uint8Array::new(&get(&v, "output")).to_vec();
                    let seconds = get(&v, "seconds").as_f64().unwrap_or(0.0);
                    let days = slot.lock().map(|s| s.days).unwrap_or(0);
                    WebEnd::Done { output, seconds, days }
                }
            };
        if let Ok(mut s) = slot.lock() {
            s.ended = Some(end);
        }
        ctx.request_repaint();
        // The script calls these until the worker ends: kept alive until here.
        drop((progress, still));
    });
}
