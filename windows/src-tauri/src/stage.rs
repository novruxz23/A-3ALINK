// The opening: a full-screen window with the logo and "Hazırlanır", shown the
// first time DeX starts. Like the settings window it is created hidden at launch
// and only shown and hidden afterwards: WebView2 will not draw a window created
// later in this app.

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const STAGE: &str = "stage";

fn page_url(app: &AppHandle, page: &str) -> WebviewUrl {
    #[cfg(dev)]
    if let Some(mut base) = app.config().build.dev_url.clone() {
        base.set_path(&format!("/{page}"));
        return WebviewUrl::External(base);
    }
    let _ = app;
    WebviewUrl::App(page.into())
}

pub fn create(app: &AppHandle, browser_args: &str) {
    match WebviewWindowBuilder::new(app, STAGE, page_url(app, "stage.html"))
        .additional_browser_args(browser_args)
        .title("DeX")
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(false)
        .visible(false)
        .inner_size(1280.0, 720.0)
        .center()
        .build()
    {
        Ok(win) => {
            // The opening cannot be closed from the window itself; the page decides.
            win.on_window_event(|event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                }
            });
        }
        Err(err) => crate::log::line(format!("stage window failed: {err}")),
    }
}

pub fn show_stage(app: &AppHandle) {
    let Some(win) = app.get_webview_window(STAGE) else {
        crate::log::line("stage window missing");
        return;
    };
    let _ = win.set_fullscreen(true);
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit_to(STAGE, "dex-stage-show", ());
}

pub fn hide_stage(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(STAGE) {
        let _ = win.set_fullscreen(false);
        let _ = win.hide();
    }
}
