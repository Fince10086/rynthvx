use objc2::MainThreadMarker;
use objc2::sel;
use objc2_app_kit::NSApplication;

/// Route the Cocoa Quit menu item (Cmd+Q) through the window close path so
/// unsaved-project handling runs before the application terminates.
pub fn route_quit_through_close() -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(menu) = app.mainMenu() else {
        return false;
    };
    let mut patched = false;
    for index in 0..menu.numberOfItems() {
        let Some(item) = menu.itemAtIndex(index) else {
            continue;
        };
        let Some(submenu) = item.submenu() else {
            continue;
        };
        for child_index in 0..submenu.numberOfItems() {
            let Some(child) = submenu.itemAtIndex(child_index) else {
                continue;
            };
            if child.action() == Some(sel!(terminate:)) {
                unsafe { child.setAction(Some(sel!(performClose:))) };
                patched = true;
            }
        }
    }
    patched
}
