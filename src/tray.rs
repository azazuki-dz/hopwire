use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

use crate::icon;

pub enum TrayEvent {
    Open,
    Toggle(bool),
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    open_id: MenuId,
    toggle_id: MenuId,
    quit_id: MenuId,
    toggle_item: CheckMenuItem,
    tooltip: String,
}

impl Tray {
    pub fn new(enabled: bool) -> Option<Self> {
        let menu = Menu::new();
        let open = MenuItem::new("Open Hopwire", true, None);
        let toggle = CheckMenuItem::new("Auto Jump", true, enabled, None);
        let quit = MenuItem::new("Quit", true, None);
        let separator = PredefinedMenuItem::separator();

        menu.append_items(&[&open, &separator, &toggle, &quit]).ok()?;

        let icon = Icon::from_rgba(icon::rgba(32), 32, 32).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Hopwire")
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        Some(Self {
            icon: tray,
            open_id: open.id().clone(),
            toggle_id: toggle.id().clone(),
            quit_id: quit.id().clone(),
            toggle_item: toggle,
            tooltip: "Hopwire".to_owned(),
        })
    }

    pub fn poll(&self) -> Vec<TrayEvent> {
        let mut events = Vec::new();

        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.open_id {
                events.push(TrayEvent::Open);
            } else if event.id == self.toggle_id {
                events.push(TrayEvent::Toggle(self.toggle_item.is_checked()));
            } else if event.id == self.quit_id {
                events.push(TrayEvent::Quit);
            }
        }

        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                events.push(TrayEvent::Open);
            }
        }

        events
    }

    pub fn sync_toggle(&self, enabled: bool) {
        if self.toggle_item.is_checked() != enabled {
            self.toggle_item.set_checked(enabled);
        }
    }

    pub fn sync_tooltip(&mut self, text: &str) {
        if self.tooltip != text {
            self.tooltip = text.to_owned();
            let _ = self.icon.set_tooltip(Some(text));
        }
    }
}
