//! App: what its controls do. The app's window is Phai Browser's window in app mode
//! (`phai-browser --app KEY`, browser.rs `as_app`, docs/webapps.md): each control does what the
//! browser's own does. The form itself is in app_ui.rs, which Phai Studio writes from app.phf.

use crate::app_ui::AppEvents;
use crate::browser::Browser;
use crate::browser_ui::BrowserEvents;
use phai_surface::Control;

impl AppEvents for Browser {
    fn back(&mut self, sender: &Control) {
        BrowserEvents::back(self, sender)
    }

    fn reload(&mut self, sender: &Control) {
        BrowserEvents::reload(self, sender)
    }

    fn open_app_menu(&mut self, _sender: &Control) {
        self.app_menu()
    }

    fn find_prev(&mut self, sender: &Control) {
        BrowserEvents::find_prev(self, sender)
    }

    fn find_next(&mut self, sender: &Control) {
        BrowserEvents::find_next(self, sender)
    }

    fn find_close(&mut self, sender: &Control) {
        BrowserEvents::find_close(self, sender)
    }
}
