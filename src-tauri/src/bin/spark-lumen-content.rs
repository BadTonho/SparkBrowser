//! Sandboxed content process of the secondary Lumen engine.
//!
//! Spark starts one per open Lumen view. It is a separate executable so the browser's own start-up
//! never runs Lumen code, and a crash in a page cannot reach the browser.
// Always without a console: a window would flash every time a view opens.
#![windows_subsystem = "windows"]

fn main() {
    // In a worker started by Spark this runs the content loop and exits the process.
    lumen_webview::initialize();
    // Started by hand: there is nothing to do.
    std::process::exit(2);
}
