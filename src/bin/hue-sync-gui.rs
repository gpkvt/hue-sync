use gtk4 as gtk;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::sync::mpsc;
use ksni::blocking::TrayMethods;
use std::net::IpAddr;
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, Output, Stdio};
use std::rc::Rc;
use std::time::Duration;
use hue_sync::config::{AppConfig, AreaLayout, LampPosition, NormalScene, SyncSettings};

struct Area {
    name: String,
    id: String,
    selected: bool,
}

struct AudioApp {
    name: String,
    source: String,
}

struct AvailableLamp {
    name: String,
    service_id: String,
}

struct Scene {
    id: String,
    group: String,
    name: String,
}

impl Scene {
    fn label(&self) -> String {
        format!("{} – {}", self.group, self.name)
    }
}

/// Widgets that change whenever synchronisation starts or stops.
#[derive(Clone)]
struct SyncStateUi {
    notice_box: gtk::Box,
    notice_label: gtk::Label,
    scene_controls: gtk::Box,
}

enum TrayCommand {
    Show,
    Quit,
}

struct HueSyncTray {
    sender: mpsc::Sender<TrayCommand>,
}

impl ksni::Tray for HueSyncTray {
    fn id(&self) -> String {
        "org.gpkvt.HueSync".to_string()
    }

    fn title(&self) -> String {
        "Hue Sync".to_string()
    }

    fn icon_name(&self) -> String {
        "preferences-desktop-color".to_string()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.sender.send(TrayCommand::Show);
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Show Hue Sync".to_string(),
                icon_name: "preferences-desktop-color".to_string(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.sender.send(TrayCommand::Show);
                }),
                ..Default::default()
            }.into(),
            StandardItem {
                label: "Quit".to_string(),
                icon_name: "application-exit".to_string(),
                activate: Box::new(|tray: &mut Self| {
                    let _ = tray.sender.send(TrayCommand::Quit);
                }),
                ..Default::default()
            }.into(),
        ]
    }
}

fn main() {
    let app = gtk::Application::builder()
        .application_id("org.gpkvt.HueSync")
        .build();
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &gtk::Application) {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Hue Sync")
        .default_width(440)
        .default_height(560)
        .build();

    let saved_config = AppConfig::load().unwrap_or_default();
    let saved_settings = saved_config.settings.clone();
    let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let settings_window = gtk::Window::builder()
        .title("Hue Sync Settings")
        .transient_for(&window)
        .modal(false)
        .default_width(520)
        .default_height(520)
        .build();
    let settings_root = gtk::Box::new(gtk::Orientation::Vertical, 6);
    settings_root.set_margin_top(10);
    settings_root.set_margin_bottom(10);
    settings_root.set_margin_start(12);
    settings_root.set_margin_end(12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(14);
    root.set_margin_end(14);

    let heading = gtk::Label::new(Some("Philips Hue Sync"));
    heading.add_css_class("title-3");
    heading.set_halign(gtk::Align::Start);
    root.append(&heading);
    let settings_button = gtk::Button::with_label("Bridge settings…");
    settings_button.set_halign(gtk::Align::Start);
    settings_button.set_margin_top(0);
    root.append(&settings_button);

    let bridge_heading = gtk::Label::new(Some("Hue Bridge"));
    bridge_heading.add_css_class("heading");
    bridge_heading.set_halign(gtk::Align::Start);
    settings_root.append(&bridge_heading);

    let settings_notice_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    settings_notice_box.set_margin_top(4);
    settings_notice_box.set_margin_bottom(8);
    settings_notice_box.set_margin_start(4);
    settings_notice_box.set_margin_end(4);
    settings_notice_box.add_css_class("card");
    let settings_notice_icon = gtk::Image::from_icon_name("dialog-information-symbolic");
    settings_notice_box.append(&settings_notice_icon);
    let settings_notice = gtk::Label::new(None);
    settings_notice.set_halign(gtk::Align::Start);
    settings_notice.set_wrap(true);
    settings_notice.set_xalign(0.0);
    settings_notice_box.append(&settings_notice);
    settings_root.append(&settings_notice_box);

    let bridge_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let bridge_address = gtk::Entry::new();
    if let Some(credentials) = saved_config.hue.as_ref() {
        bridge_address.set_text(&credentials.bridge.to_string());
    }
    bridge_address.set_hexpand(true);
    bridge_address.set_placeholder_text(Some("Bridge IP address"));
    let discover_button = gtk::Button::with_label("Discover");
    bridge_row.append(&bridge_address);
    bridge_row.append(&discover_button);
    settings_root.append(&bridge_row);

    let pair_button = gtk::Button::with_label("Pair with Bridge");
    pair_button.set_halign(gtk::Align::Start);
    settings_root.append(&pair_button);

    let area_heading = gtk::Label::new(Some("Entertainment area"));
    area_heading.add_css_class("heading");
    area_heading.set_halign(gtk::Align::Start);
    settings_root.append(&area_heading);

    let area_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let area_dropdown = gtk::DropDown::from_strings(&[]);
    area_dropdown.set_hexpand(true);
    let refresh_button = gtk::Button::with_label("Refresh");
    let new_area_button = gtk::Button::with_label("New area…");
    area_row.append(&area_dropdown);
    area_row.append(&refresh_button);
    area_row.append(&new_area_button);
    settings_root.append(&area_row);

    let area_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let select_button = gtk::Button::with_label("Use selected area");
    select_button.set_halign(gtk::Align::Start);
    let edit_layout_button = gtk::Button::with_label("Arrange lamps…");
    edit_layout_button.set_halign(gtk::Align::Start);
    area_actions.append(&select_button);
    area_actions.append(&edit_layout_button);
    settings_root.append(&area_actions);

    let intensity_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let intensity_label = gtk::Label::new(Some("Intensity"));
    intensity_label.set_width_chars(13);
    intensity_label.set_halign(gtk::Align::Start);
    intensity_row.append(&intensity_label);
    let intensity_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    intensity_scale.set_value(saved_settings.intensity as f64 * 100.0);
    configure_slider(&intensity_scale);
    intensity_scale.set_tooltip_text(Some("Adjust how strongly music changes the light colours."));
    intensity_row.append(&intensity_scale);
    root.append(&intensity_row);

    let brightness_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let brightness_label = gtk::Label::new(Some("Brightness"));
    brightness_label.set_width_chars(13);
    brightness_label.set_halign(gtk::Align::Start);
    brightness_row.append(&brightness_label);
    let brightness_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    brightness_scale.set_value(saved_settings.brightness as f64 * 100.0);
    configure_slider(&brightness_scale);
    brightness_scale.set_tooltip_text(Some("Maximum brightness of the synced lights."));
    brightness_row.append(&brightness_scale);
    root.append(&brightness_row);

    let range_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let range_label = gtk::Label::new(Some("Colour range"));
    range_label.set_width_chars(13);
    range_label.set_halign(gtk::Align::Start);
    range_row.append(&range_label);
    let range_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 360.0, 5.0);
    range_scale.set_value(saved_settings.color_range as f64);
    configure_slider(&range_scale);
    range_scale.set_tooltip_text(Some("How far apart the colours can be across the bulbs."));
    range_row.append(&range_scale);
    root.append(&range_row);

    let distribution_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let distribution_label = gtk::Label::new(Some("Bulb colours"));
    distribution_label.set_width_chars(13);
    distribution_label.set_halign(gtk::Align::Start);
    distribution_row.append(&distribution_label);
    let distribution = gtk::DropDown::from_strings(&["All bulbs same colour", "Alternate colours", "Spectrum across bulbs"]);
    distribution.set_selected(match saved_settings.distribution.as_str() { "same" => 0, "alternate" => 1, _ => 2 });
    distribution.set_hexpand(true);
    distribution_row.append(&distribution);
    root.append(&distribution_row);

    let audio_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let audio_label = gtk::Label::new(Some("Audio source"));
    audio_label.set_width_chars(13);
    audio_label.set_halign(gtk::Align::Start);
    audio_row.append(&audio_label);
    let initial_audio_labels: Vec<&str> = if saved_settings.audio_source.starts_with("app:") {
        vec!["System audio", "Saved application (refresh to identify)"]
    } else {
        vec!["System audio"]
    };
    let audio_source = gtk::DropDown::from_strings(&initial_audio_labels);
    audio_source.set_selected(if saved_settings.audio_source.starts_with("app:") { 1 } else { 0 });
    audio_source.set_hexpand(true);
    let refresh_apps_button = gtk::Button::with_label("Refresh apps");
    audio_row.append(&audio_source);
    audio_row.append(&refresh_apps_button);
    root.append(&audio_row);

    let close_to_tray_check = gtk::CheckButton::with_label("Close to system tray and keep running in the background");
    close_to_tray_check.set_active(saved_settings.close_to_tray);
    root.append(&close_to_tray_check);

    let start_hidden_check = gtk::CheckButton::with_label("Start hidden in the system tray");
    start_hidden_check.set_active(saved_settings.start_hidden);
    start_hidden_check.set_tooltip_text(Some("When Hue Sync is launched, keep its window hidden. Open it from the tray icon."));
    root.append(&start_hidden_check);

    let start_with_sync_check = gtk::CheckButton::with_label("Start with sync active");
    start_with_sync_check.set_active(saved_settings.start_with_sync);
    start_with_sync_check.set_tooltip_text(Some("Automatically start audio-to-light synchronisation when Hue Sync opens."));
    root.append(&start_with_sync_check);

    let service_enabled = Rc::new(Cell::new(systemd_service_enabled()));
    let service_active = Rc::new(Cell::new(systemd_service_active()));
    let service_toggle_guard = Rc::new(Cell::new(false));
    let service_check = gtk::CheckButton::with_label("Run as a systemd user service (start now and at login)");
    service_check.set_active(service_enabled.get());
    service_check.set_sensitive(systemd_service_installed());
    service_check.set_tooltip_text(Some("Runs independently of this window and starts automatically when you log in."));
    root.append(&service_check);

    let speed_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let speed_label = gtk::Label::new(Some("Reaction speed"));
    speed_label.set_width_chars(13);
    speed_label.set_halign(gtk::Align::Start);
    speed_row.append(&speed_label);
    let speed_scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    speed_scale.set_value(saved_settings.speed as f64 * 100.0);
    configure_slider(&speed_scale);
    speed_scale.set_tooltip_text(Some("Slow gives smoother, gradual changes; fast reacts immediately to the audio."));
    speed_row.append(&speed_scale);
    root.append(&speed_row);

    let playback_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let start_button = gtk::Button::with_label("Start syncing");
    start_button.add_css_class("suggested-action");
    start_button.set_hexpand(true);
    let stop_button = gtk::Button::with_label("Stop");
    stop_button.add_css_class("destructive-action");
    stop_button.set_sensitive(false);
    playback_row.append(&start_button);
    playback_row.append(&stop_button);
    root.append(&playback_row);

    let scene_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let scene_label = gtk::Label::new(Some("Hue scene"));
    scene_label.set_width_chars(13);
    scene_label.set_halign(gtk::Align::Start);
    scene_row.append(&scene_label);
    let scene_dropdown = gtk::DropDown::from_strings(&[]);
    scene_dropdown.set_hexpand(true);
    let refresh_scenes_button = gtk::Button::with_label("Refresh");
    let activate_scene_button = gtk::Button::with_label("Activate");
    scene_row.append(&scene_dropdown);
    scene_row.append(&refresh_scenes_button);
    scene_row.append(&activate_scene_button);

    let normal_scene_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let normal_scene_label = gtk::Label::new(Some("Normal scene"));
    normal_scene_label.set_width_chars(13);
    normal_scene_label.set_halign(gtk::Align::Start);
    normal_scene_row.append(&normal_scene_label);
    let normal_scene_name = gtk::Label::new(None);
    normal_scene_name.set_hexpand(true);
    normal_scene_name.set_xalign(0.0);
    normal_scene_name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    show_normal_scene(&normal_scene_name, saved_config.normal_scene.as_ref());
    let use_scene_button = gtk::Button::with_label("Set");
    use_scene_button.set_tooltip_text(Some("Remember the scene selected above as your normal scene."));
    let normal_scene_button = gtk::Button::with_label("Switch");
    normal_scene_button.set_tooltip_text(Some("Return the lights to your normal scene."));
    normal_scene_row.append(&normal_scene_name);
    normal_scene_row.append(&use_scene_button);
    normal_scene_row.append(&normal_scene_button);

    let scene_controls = gtk::Box::new(gtk::Orientation::Vertical, 6);
    scene_controls.append(&scene_row);
    scene_controls.append(&normal_scene_row);
    root.append(&scene_controls);

    let sync_state_ui = SyncStateUi {
        notice_box: settings_notice_box,
        notice_label: settings_notice,
        scene_controls,
    };
    sync_state_ui.set_syncing(service_active.get());
    if service_enabled.get() {
        start_button.set_sensitive(!service_active.get());
        stop_button.set_sensitive(service_active.get());
    }

    let status = gtk::Label::new(Some("Discover your Hue Bridge to get started."));
    status.set_halign(gtk::Align::Start);    status.set_wrap(true);    status.add_css_class("dim-label");
    root.append(&status);

    let child: Rc<RefCell<Option<Child>>> = Rc::new(RefCell::new(None));
    let close_to_tray = Rc::new(Cell::new(saved_settings.close_to_tray));
    let force_quit = Rc::new(Cell::new(false));
    let areas: Rc<RefCell<Vec<Area>>> = Rc::new(RefCell::new(Vec::new()));
    let audio_apps: Rc<RefCell<Vec<AudioApp>>> = Rc::new(RefCell::new(        saved_settings.audio_source.strip_prefix("app:").map(|source| vec![AudioApp {
            name: "Saved application (refresh to identify)".to_string(),
            source: source.to_string(),
        }]).unwrap_or_default()
    ));

    {
        let status = status.clone();
        let close_to_tray = close_to_tray.clone();
        close_to_tray_check.connect_toggled(move |check| {
            let enabled = check.is_active();
            close_to_tray.set(enabled);
            if let Err(error) = update_setting(|settings| settings.close_to_tray = enabled) {
                status.set_text(&format!("Could not save close-to-tray preference: {error}"));
            }
        });
    }

    {
        let status = status.clone();
        start_hidden_check.connect_toggled(move |check| {
            let enabled = check.is_active();
            if let Err(error) = update_setting(|settings| settings.start_hidden = enabled) {
                status.set_text(&format!("Could not save start-hidden preference: {error}"));
            }
        });
    }

    {
        let status = status.clone();
        start_with_sync_check.connect_toggled(move |check| {
            let enabled = check.is_active();
            if let Err(error) = update_setting(|settings| settings.start_with_sync = enabled) {
                status.set_text(&format!("Could not save start-with-sync preference: {error}"));
            }
        });
    }

    {
        let status = status.clone();
        let service_enabled = service_enabled.clone();
        let service_active = service_active.clone();
        let start_button = start_button.clone();
        let stop_button = stop_button.clone();
        let child = child.clone();
        let sync_state_ui = sync_state_ui.clone();
        let toggle_guard = service_toggle_guard.clone();
        service_check.connect_toggled(move |check| {
            if toggle_guard.get() { return; }
            let enable = check.is_active();
            if enable && child.borrow().is_some() {
                status.set_text("Stop the foreground synchronisation before enabling the systemd service.");
                toggle_guard.set(true);
                check.set_active(false);
                toggle_guard.set(false);
                return;
            }
            let result = if enable { systemctl_user(&["enable", "--now", "hue-sync.service"]) }
                         else { systemctl_user(&["disable", "--now", "hue-sync.service"]) };
            match result {
                Ok(()) => {
                    service_enabled.set(enable);
                    service_active.set(enable);
                    sync_state_ui.set_syncing(enable);
                    start_button.set_sensitive(!enable);
                    stop_button.set_sensitive(enable);
                    status.set_text(if enable { "Hue Sync service started and enabled for login." } else { "Hue Sync service stopped and disabled." });
                }
                Err(error) => {
                    toggle_guard.set(true);
                    check.set_active(service_enabled.get());
                    toggle_guard.set(false);
                    status.set_text(&format!("Could not change systemd service: {error}"));
                }
            }
        });
    }

    // Persist controls immediately; the active sync process reloads these values.
    {
        let status = status.clone();
        intensity_scale.connect_value_changed(move |scale| {
            if let Err(error) = update_setting(|s| s.intensity = (scale.value() / 100.0) as f32) {
                status.set_text(&format!("Could not save reaction intensity: {error}"));
            }
        });
    }
    {
        let status = status.clone();
        brightness_scale.connect_value_changed(move |scale| {
            if let Err(error) = update_setting(|s| s.brightness = (scale.value() / 100.0) as f32) {
                status.set_text(&format!("Could not save brightness: {error}"));
            }
        });
    }
    {
        let status = status.clone();
        range_scale.connect_value_changed(move |scale| {
            if let Err(error) = update_setting(|s| s.color_range = scale.value() as f32) {
                status.set_text(&format!("Could not save colour range: {error}"));
            }
        });
    }
    {
        let status = status.clone();
        distribution.connect_selected_notify(move |dropdown| {
            let mode = match dropdown.selected() { 0 => "same", 1 => "alternate", _ => "spectrum" }.to_string();
            if let Err(error) = update_setting(|s| s.distribution = mode) {
                status.set_text(&format!("Could not save colour distribution: {error}"));
            }
        });
    }

    {
        let status = status.clone();
        let audio_apps = audio_apps.clone();
        audio_source.connect_selected_notify(move |dropdown| {
            let selected = dropdown.selected() as usize;
            let source = if selected == 0 { "system".to_string() } else {
                audio_apps.borrow().get(selected - 1).map(|app| format!("app:{}", app.source)).unwrap_or_else(|| "system".to_string())
            };
            if let Err(error) = update_audio_source(&source) {
                status.set_text(&format!("Could not save audio source: {error}"));
            }
        });
    }
    {
        let child = child.clone();
        let status = status.clone();
        let audio_apps = audio_apps.clone();
        let audio_source = audio_source.clone();
        refresh_apps_button.connect_clicked(move |_| {
            let status_done = status.clone();
            let audio_apps = audio_apps.clone();
            let audio_source = audio_source.clone();
            let saved_source = AppConfig::load()
                .map(|config| config.settings.audio_source)
                .unwrap_or_else(|_| "system".to_string());
            run_command(&child, &status, vec!["audio-apps".into()], "Finding applications with active audio…", move |output| {
                if !output.status.success() {
                    status_done.set_text(&format!("Could not list audio applications: {}", command_error(&output)));
                    return;
                }
                let mut parsed = parse_audio_apps(&String::from_utf8_lossy(&output.stdout));
                if let Some(saved_binary) = saved_source.strip_prefix("app:") {
                    if !parsed.iter().any(|app| app.source == saved_binary) {
                        parsed.push(AudioApp {
                            name: format!("{saved_binary} (not currently active)"),
                            source: saved_binary.to_string(),
                        });
                    }
                }
                let mut labels = vec!["System audio".to_string()];
                labels.extend(parsed.iter().map(|app| app.name.clone()));
                audio_source.set_model(Some(&gtk::StringList::new(&labels.iter().map(String::as_str).collect::<Vec<_>>())));
                let selected = parsed.iter().position(|app| format!("app:{}", app.source) == saved_source)
                    .map(|index| index as u32 + 1).unwrap_or(0);
                let count = parsed.len();
                *audio_apps.borrow_mut() = parsed;
                audio_source.set_selected(selected);
                status_done.set_text(&format!("Found {count} active audio application(s)."));
            });
        });
    }

    {
        let status = status.clone();
        speed_scale.connect_value_changed(move |scale| {
            if let Err(error) = update_setting(|s| s.speed = (scale.value() / 100.0) as f32) {
                status.set_text(&format!("Could not save reaction speed: {error}"));
            }
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        let bridge_address = bridge_address.clone();
        discover_button.connect_clicked(move |_| {
            let status_done = status.clone();
            let bridge_address = bridge_address.clone();
            run_command(&child, &status, vec!["discover".into()], "Searching for Hue Bridges…", move |output| {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let found = stdout.lines()
                    .filter_map(|line| line.trim().parse::<IpAddr>().ok())
                    .find(|address| address.is_ipv4());
                if let Some(address) = found {
                    bridge_address.set_text(&address.to_string());
                    status_done.set_text(&format!("Found Hue Bridge at {address}."));
                } else {
                    let message = if output.status.success() {
                        "No Hue Bridge found. Check that the Bridge and computer are on the same network.".to_string()
                    } else {
                        format!("Discovery failed: {}", command_error(&output))
                    };
                    status_done.set_text(&message);
                }
            });
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        let bridge_address = bridge_address.clone();
        let normal_scene_name = normal_scene_name.clone();
        pair_button.connect_clicked(move |_| {
            let address = bridge_address.text().to_string();
            if address.trim().is_empty() {
                status.set_text("Discover a Bridge or enter its IP address first.");
                return;
            }
            status.set_text("Press the physical link button on the Hue Bridge now. Pairing retries for 30 seconds…");
            let status_done = status.clone();
            let normal_scene_name = normal_scene_name.clone();
            run_command(&child, &status, vec!["pair".into(), address], "Press the physical link button on your Hue Bridge now. Pairing retries for 30 seconds…", move |output| {
                if output.status.success() {
                    // Scenes belong to a Bridge, so pairing clears the saved one.
                    show_normal_scene(&normal_scene_name, None);
                    status_done.set_text("Bridge paired. Refresh Entertainment areas to continue.");
                } else {
                    status_done.set_text(&format!("Pairing failed: {}", command_error(&output)));
                }
            });
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        let areas = areas.clone();
        let area_dropdown = area_dropdown.clone();
        refresh_button.connect_clicked(move |_| {
            let status_done = status.clone();
            let areas = areas.clone();
            let area_dropdown = area_dropdown.clone();
            run_command(&child, &status, vec!["areas".into()], "Loading Entertainment areas…", move |output| {
                if !output.status.success() {
                    status_done.set_text(&format!("Could not load areas: {}", command_error(&output)));
                    return;
                }
                let parsed = parse_areas(&String::from_utf8_lossy(&output.stdout));
                let labels: Vec<String> = parsed.iter()
                    .map(|area| area.name.clone())
                    .collect();
                area_dropdown.set_model(Some(&gtk::StringList::new(
                    &labels.iter().map(String::as_str).collect::<Vec<_>>()
                )));
                if let Some(selected) = parsed.iter().position(|area| area.selected) {
                    area_dropdown.set_selected(selected as u32);
                }
                let count = parsed.len();
                *areas.borrow_mut() = parsed;
                let message = if count == 0 {
                    "No Entertainment areas found. Create one in the Philips Hue app first.".to_string()
                } else {
                    format!("Loaded {count} Entertainment area(s). Select one to use.")
                };
                status_done.set_text(&message);
            });
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        let settings_window = settings_window.clone();
        new_area_button.connect_clicked(move |_| {
            let status_done = status.clone();
            let child = child.clone();
            let settings_window = settings_window.clone();
            let child_for_callback = child.clone();
            run_command(&child, &status, vec!["devices".into()], "Finding Hue lamps that support Entertainment streaming…", move |output| {
                if !output.status.success() {
                    status_done.set_text(&format!("Could not list compatible lamps: {}", command_error(&output)));
                    return;
                }
                let devices = parse_available_lamps(&String::from_utf8_lossy(&output.stdout));
                if devices.is_empty() {
                    status_done.set_text("No compatible Hue lamps were found. Check that the lights support Entertainment streaming.");
                    return;
                }
                let dialog = gtk::Dialog::builder()
                    .title("Create Entertainment area")
                    .transient_for(&settings_window)
                    .modal(true)
                    .default_width(420)
                    .build();
                dialog.add_button("Cancel", gtk::ResponseType::Cancel);
                dialog.add_button("Create", gtk::ResponseType::Accept);
                let body = dialog.content_area();
                body.set_spacing(8);
                body.set_margin_top(12);
                body.set_margin_bottom(12);
                body.set_margin_start(12);
                body.set_margin_end(12);
                let name = gtk::Entry::new();
                name.set_placeholder_text(Some("Entertainment area name"));                body.append(&name);
                let hint = gtk::Label::new(Some("Choose the compatible lamps to include."));                hint.set_halign(gtk::Align::Start);
                body.append(&hint);
                let selections: Rc<RefCell<Vec<(String, gtk::CheckButton)>>> = Rc::new(RefCell::new(Vec::new()));
                for device in devices {
                    let check = gtk::CheckButton::with_label(&device.name);
                    check.set_active(true);
                    body.append(&check);                    selections.borrow_mut().push((device.service_id, check));
                }
                {
                    let child = child_for_callback.clone();
                    let status_done = status_done.clone();
                    let selections = selections.clone();
                    dialog.connect_response(move |dialog, response| {
                        if response != gtk::ResponseType::Accept {
                            dialog.close();
                            return;
                        }
                        let area_name = name.text().trim().to_string();
                        if area_name.is_empty() {
                            status_done.set_text("Enter a name for the Entertainment area.");
                            return;
                        }
                        let ids: Vec<String> = selections.borrow().iter()
                            .filter(|(_, check)| check.is_active())
                            .map(|(id, _)| id.clone())
                            .collect();
                        if ids.is_empty() {
                            status_done.set_text("Select at least one compatible lamp.");
                            return;
                        }
                        dialog.close();
                        let mut args = vec!["create-area".to_string(), area_name.clone()];
                        args.extend(ids);
                        let status_created = status_done.clone();
                        run_command(&child, &status_done, args, "Creating the Entertainment area on your Hue Bridge…", move |result| {
                            if result.status.success() {
                                status_created.set_text(&format!("Created and selected Entertainment area: {area_name}. Refresh the list to see it."));
                            } else {
                                status_created.set_text(&format!("Could not create Entertainment area: {}", command_error(&result)));
                            }
                        });
                    });
                }
                dialog.present();
                status_done.set_text("Choose a name and compatible lamps for the new Entertainment area.");
            });
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        let areas = areas.clone();
        let area_dropdown = area_dropdown.clone();
        select_button.connect_clicked(move |_| {
            let selected = area_dropdown.selected() as usize;
            let areas = areas.borrow();
            let Some(area) = areas.get(selected) else {
                status.set_text("Refresh the list and select an Entertainment area first.");
                return;
            };
            let id = area.id.clone();
            let name = area.name.clone();
            let status_done = status.clone();
            run_command(&child, &status, vec!["select-area".into(), id], "Saving selected area…", move |output| {
                if output.status.success() {
                    status_done.set_text(&format!("Selected Entertainment area: {name}."));
                } else {
                    status_done.set_text(&format!("Could not select area: {}", command_error(&output)));
                }
            });
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        let areas = areas.clone();
        let area_dropdown = area_dropdown.clone();
        edit_layout_button.connect_clicked(move |_| {
            let selected = area_dropdown.selected() as usize;
            let area = areas.borrow().get(selected).map(|a| (a.id.clone(), a.name.clone()));
            let Some((area_id, area_name)) = area else {
                status.set_text("Refresh the list and select an Entertainment area first.");
                return;
            };
            let status_done = status.clone();
            run_command(&child, &status, vec!["lamps".into(), area_id.clone()], "Loading lamps and their Hue positions…", move |output| {
                if !output.status.success() {
                    status_done.set_text(&format!("Could not load lamps: {}", command_error(&output)));
                    return;
                }
                let mut lamps = parse_lamps(&String::from_utf8_lossy(&output.stdout));
                if lamps.is_empty() {
                    status_done.set_text("No lamp channels were returned for this Entertainment area.");
                    return;
                }
                if let Ok(config) = AppConfig::load() {
                    if let Some(saved) = config.area_layouts.iter().find(|layout| layout.area_id == area_id) {
                        for lamp in &mut lamps {
                            if let Some(position) = saved.lamps.iter().find(|p| p.channel_id == lamp.channel_id) {
                                lamp.x = position.x.clamp(0.0, 1.0);
                                lamp.y = position.y.clamp(0.0, 1.0);
                            }
                        }
                    }
                }
                let editor = gtk::Window::builder()
                    .title(format!("Arrange lamps — {area_name}"))
                    .default_width(540)
                    .default_height(420)
                    .build();
                let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
                content.set_margin_top(12);
                content.set_margin_bottom(12);
                content.set_margin_start(12);
                content.set_margin_end(12);
                let instruction = gtk::Label::new(Some("Drag each lamp to its position in the room, seen from above with the front (screen) at the top. Positions are saved automatically."));
                instruction.set_wrap(true);
                instruction.set_halign(gtk::Align::Start);
                content.append(&instruction);
                let canvas = gtk::DrawingArea::new();
                canvas.set_content_width(500);
                canvas.set_content_height(300);
                canvas.set_hexpand(true);
                canvas.set_vexpand(true);
                let lamps_state = Rc::new(RefCell::new(lamps));
                canvas.set_draw_func({
                    let lamps_state = lamps_state.clone();
                    move |_, cr, width, height| {
                        cr.set_source_rgb(0.12, 0.13, 0.15);
                        let _ = cr.paint();
                        cr.set_source_rgb(0.30, 0.32, 0.35);
                        cr.set_line_width(1.0);
                        cr.rectangle(8.0, 8.0, (width - 16).max(1) as f64, (height - 16).max(1) as f64);
                        let _ = cr.stroke();
                        for lamp in lamps_state.borrow().iter() {
                            let x = 20.0 + lamp.x as f64 * (width - 40).max(1) as f64;
                            let y = 20.0 + lamp.y as f64 * (height - 40).max(1) as f64;
                            cr.set_source_rgb(0.95, 0.72, 0.20);
                            cr.arc(x, y, 13.0, 0.0, std::f64::consts::TAU);
                            let _ = cr.fill();
                            cr.set_source_rgb(0.08, 0.08, 0.08);
                            cr.set_font_size(10.0);
                            cr.move_to(x - 5.0, y + 3.5);
                            let _ = cr.show_text(&lamp.channel_id.to_string());
                            cr.set_source_rgb(0.92, 0.93, 0.95);
                            cr.move_to((x + 18.0).min(width as f64 - 100.0), y + 4.0);
                            let _ = cr.show_text(&lamp.name);
                        }
                    }
                });
                let active = Rc::new(Cell::new(None::<usize>));
                let drag_origin = Rc::new(Cell::new((0.0_f64, 0.0_f64)));
                let gesture = gtk::GestureDrag::new();
                {
                    let lamps_state = lamps_state.clone();
                    let active = active.clone();
                    let drag_origin = drag_origin.clone();
                    gesture.connect_drag_begin({
                        let canvas = canvas.clone();
                        move |_, x, y| {
                            let width = canvas.width().max(1) as f64;
                            let height = canvas.height().max(1) as f64;
                            let lamps = lamps_state.borrow();
                            let nearest = lamps.iter().enumerate().min_by(|(_, a), (_, b)| {
                                let ax = 20.0 + a.x as f64 * (width - 40.0);
                                let ay = 20.0 + a.y as f64 * (height - 40.0);
                                let bx = 20.0 + b.x as f64 * (width - 40.0);
                                let by = 20.0 + b.y as f64 * (height - 40.0);
                                ((ax-x).powi(2)+(ay-y).powi(2)).total_cmp(&((bx-x).powi(2)+(by-y).powi(2)))
                            }).map(|(index, _)| index);
                            if let Some(index) = nearest {
                                let lamp = &lamps[index];
                                let px = 20.0 + lamp.x as f64 * (width - 40.0);
                                let py = 20.0 + lamp.y as f64 * (height - 40.0);
                                if (px-x).powi(2)+(py-y).powi(2) <= 38.0_f64.powi(2) {
                                    active.set(Some(index));
                                    drag_origin.set((lamp.x as f64, lamp.y as f64));
                                }
                            }
                        }
                    });
                }
                {
                    let lamps_state = lamps_state.clone();
                    let active = active.clone();
                    let drag_origin = drag_origin.clone();
                    let canvas = canvas.clone();
                    gesture.connect_drag_update(move |_, dx, dy| {
                        if let Some(index) = active.get() {
                            let width = canvas.width().max(1) as f64;
                            let height = canvas.height().max(1) as f64;
                            let (ox, oy) = drag_origin.get();
                            let mut lamps = lamps_state.borrow_mut();
                            lamps[index].x = (ox + dx / (width - 40.0).max(1.0)).clamp(0.0, 1.0) as f32;
                            lamps[index].y = (oy + dy / (height - 40.0).max(1.0)).clamp(0.0, 1.0) as f32;
                            canvas.queue_draw();
                        }
                    });
                }
                {
                    let lamps_state = lamps_state.clone();
                    let active = active.clone();
                    let canvas = canvas.clone();
                    let status = status_done.clone();
                    gesture.connect_drag_end(move |_, _, _| {
                        active.set(None);
                        let result = (|| -> anyhow::Result<()> {
                            let mut config = AppConfig::load()?;
                            let positions = lamps_state.borrow().iter().map(|lamp| LampPosition {
                                channel_id: lamp.channel_id,
                                name: lamp.name.clone(),
                                x: lamp.x,
                                y: lamp.y,
                            }).collect();
                            if let Some(layout) = config.area_layouts.iter_mut().find(|layout| layout.area_id == area_id) {
                                layout.lamps = positions;
                            } else {
                                config.area_layouts.push(AreaLayout { area_id: area_id.clone(), lamps: positions });
                            }
                            config.save()
                        })();
                        if let Err(error) = result {
                            status.set_text(&format!("Could not save lamp layout: {error:#}"));
                        }
                        canvas.queue_draw();
                    });
                }
                canvas.add_controller(gesture);
                content.append(&canvas);
                let close = gtk::Button::with_label("Close");
                close.set_halign(gtk::Align::End);
                {
                    let editor = editor.clone();
                    close.connect_clicked(move |_| editor.close());
                }
                content.append(&close);
                editor.set_child(Some(&content));
                editor.present();
                status_done.set_text("Lamp layout editor opened. Drag lamps to arrange the room.");
            });
        });
    }

    let scenes: Rc<RefCell<Vec<Scene>>> = Rc::new(RefCell::new(Vec::new()));
    {
        let child = child.clone();
        let status = status.clone();
        let scenes = scenes.clone();
        let scene_dropdown = scene_dropdown.clone();
        let normal_scene_name = normal_scene_name.clone();
        refresh_scenes_button.connect_clicked(move |_| {
            let status_done = status.clone();
            let scenes = scenes.clone();
            let scene_dropdown = scene_dropdown.clone();
            let normal_scene_name = normal_scene_name.clone();
            run_command(&child, &status, vec!["scenes".into()], "Loading Hue scenes…", move |output| {
                if !output.status.success() {
                    status_done.set_text(&format!("Could not load scenes: {}", command_error(&output)));
                    return;
                }
                let parsed = parse_scenes(&String::from_utf8_lossy(&output.stdout));
                let previous = scenes.borrow().get(scene_dropdown.selected() as usize).map(|scene| scene.id.clone());
                let labels: Vec<String> = parsed.iter()
                    .map(Scene::label)
                    .collect();
                scene_dropdown.set_model(Some(&gtk::StringList::new(
                    &labels.iter().map(String::as_str).collect::<Vec<_>>()
                )));
                if let Some(index) = parsed.iter().position(|scene| Some(&scene.id) == previous.as_ref()) {
                    scene_dropdown.set_selected(index as u32);
                }
                status_done.set_text(&if parsed.is_empty() {
                    "No scenes found. Create one in the Philips Hue app first.".to_string()
                } else {
                    format!("Loaded {} scene(s). Choose one to activate.", parsed.len())
                });
                // Follow renames and forget a normal scene deleted on the Bridge.
                match refresh_normal_scene(&parsed) {
                    Ok(scene) => show_normal_scene(&normal_scene_name, scene.as_ref()),
                    Err(error) => status_done.set_text(&format!("Could not update normal scene: {error}")),
                }
                *scenes.borrow_mut() = parsed;
            });
        });
    }

    {
        let status = status.clone();
        let scenes = scenes.clone();
        let scene_dropdown = scene_dropdown.clone();
        use_scene_button.connect_clicked(move |_| {
            let scenes = scenes.borrow();
            let Some(scene) = scenes.get(scene_dropdown.selected() as usize) else {
                status.set_text("Refresh the scene list and choose a scene first.");
                return;
            };
            let scene = NormalScene { id: scene.id.clone(), name: scene.label() };
            match update_normal_scene(Some(scene.clone())) {
                Ok(()) => {
                    show_normal_scene(&normal_scene_name, Some(&scene));
                    status.set_text(&format!("Normal scene set to {}.", scene.name));
                }
                Err(error) => status.set_text(&format!("Could not save normal scene: {error}")),
            }
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        normal_scene_button.connect_clicked(move |_| {
            let scene = match AppConfig::load() {
                Ok(config) => config.normal_scene,
                Err(error) => {
                    status.set_text(&format!("Could not read the normal scene: {error}"));
                    return;
                }
            };
            let Some(scene) = scene else {
                status.set_text("Choose a Hue scene and select “Set” to make it your normal scene first.");
                return;
            };
            let status_done = status.clone();
            run_command(&child, &status, vec!["scene".into()], "Switching to your normal scene…", move |output| {
                if output.status.success() {
                    status_done.set_text(&format!("Switched to {}.", scene.name));
                } else {
                    status_done.set_text(&format!("Could not switch scene: {}", command_error(&output)));
                }
            });
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        activate_scene_button.connect_clicked(move |_| {
            let scenes = scenes.borrow();
            let Some(scene) = scenes.get(scene_dropdown.selected() as usize) else {
                status.set_text("Refresh the scene list and choose a scene first.");
                return;
            };
            let name = scene.name.clone();
            let status_done = status.clone();
            run_command(&child, &status, vec!["activate-scene".into(), scene.id.clone()], "Activating scene…", move |output| {
                if output.status.success() {
                    status_done.set_text(&format!("Activated scene: {name}."));
                } else {
                    status_done.set_text(&format!("Could not activate scene: {}", command_error(&output)));
                }
            });
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        let stop_button = stop_button.clone();
        let start_button = start_button.clone();
        let service_enabled = service_enabled.clone();
        let service_active = service_active.clone();
        let sync_state_ui = sync_state_ui.clone();
        start_button.clone().connect_clicked(move |_| {
            if service_enabled.get() {
                match systemctl_user(&["start", "hue-sync.service"]) {
                    Ok(()) => { service_active.set(true); sync_state_ui.set_syncing(true); start_button.set_sensitive(false); stop_button.set_sensitive(true); status.set_text("Hue Sync systemd service started."); }
                    Err(error) => status.set_text(&format!("Could not start Hue Sync service: {error}")),
                }
                return;
            }
            let status_done = status.clone();
            let stop_done = stop_button.clone();
            let start_done = start_button.clone();
            let sync_state_done = sync_state_ui.clone();
            let started = run_command(&child, &status, vec!["sync".into()], "Starting audio-to-light synchronisation…", move |output| {
                sync_state_done.set_syncing(false);
                stop_done.set_sensitive(false);
                start_done.set_sensitive(true);
                let message = if output.status.success() {
                    "Synchronisation stopped.".to_string()
                } else {
                    format!("Synchronisation ended: {}", command_error(&output))
                };
                status_done.set_text(&message);
            });
            if started {
                sync_state_ui.set_syncing(true);
                start_button.set_sensitive(false);
                stop_button.set_sensitive(true);
                status.set_text("Synchronising the selected audio source with your Hue lights.");
            }
        });
    }

    {
        let child = child.clone();
        let status = status.clone();
        let service_enabled = service_enabled.clone();
        let service_active = service_active.clone();
        let sync_state_ui = sync_state_ui.clone();
        let start_button = start_button.clone();
        let stop_button_for_callback = stop_button.clone();
        stop_button.connect_clicked(move |_| {
            if service_enabled.get() {
                match systemctl_user(&["stop", "hue-sync.service"]) {
                    Ok(()) => { service_active.set(false); sync_state_ui.set_syncing(false); start_button.set_sensitive(true); stop_button_for_callback.set_sensitive(false); status.set_text("Hue Sync systemd service stopped."); }
                    Err(error) => status.set_text(&format!("Could not stop Hue Sync service: {error}")),                }
                return;
            }
            if let Some(process) = child.borrow().as_ref() {
                // The sync command handles SIGINT and deactivates the Entertainment area.                // SAFETY: process.id() is the PID of the live child process managed above.
                let result = unsafe { libc::kill(process.id() as i32, libc::SIGINT) };
                if result == 0 {
                    status.set_text("Stopping synchronisation…");
                } else {
                    status.set_text("Could not signal the sync process.");
                }
            }
        });
    }
    {
        let child = child.clone();
        let settings_window = settings_window.clone();
        let close_to_tray = close_to_tray.clone();
        let force_quit = force_quit.clone();
        window.connect_close_request(move |window| {
            if close_to_tray.get() && !force_quit.get() {
                settings_window.set_visible(false);
                window.set_visible(false);
                return gtk::glib::Propagation::Stop;
            }
            if let Some(process) = child.borrow().as_ref() {
                // SAFETY: process.id() is the PID of the live child process managed above.
                unsafe { libc::kill(process.id() as i32, libc::SIGINT); }
            }
            gtk::glib::Propagation::Proceed
        });
    }

    let (tray_sender, tray_receiver) = mpsc::channel();
    let tray_handle = match (HueSyncTray { sender: tray_sender }).spawn() {
        Ok(handle) => Some(handle),
        Err(error) => {
            close_to_tray_check.set_active(false);
            close_to_tray_check.set_sensitive(false);
            start_hidden_check.set_active(false);
            start_hidden_check.set_sensitive(false);
            close_to_tray.set(false);
            let _ = update_setting(|settings| {
                settings.close_to_tray = false;
                settings.start_hidden = false;
            });
            status.set_text(&format!("System tray is unavailable; close-to-tray is disabled: {error}"));
            None
        }
    };
    let tray_available = tray_handle.is_some();
    {
        let app = app.clone();
        let window = window.clone();
        let child = child.clone();
        let force_quit = force_quit.clone();
        gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
            loop {
                match tray_receiver.try_recv() {
                    Ok(TrayCommand::Show) => window.present(),
                    Ok(TrayCommand::Quit) => {
                        force_quit.set(true);
                        if let Some(process) = child.borrow().as_ref() {
                            // SAFETY: this is the live sync child managed by the GUI.
                            unsafe { libc::kill(process.id() as i32, libc::SIGINT); }
                        }
                        window.close();
                        app.quit();
                        return gtk::glib::ControlFlow::Break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return gtk::glib::ControlFlow::Break,
                }
            }
            let _keep_tray_service_alive = &tray_handle;
            gtk::glib::ControlFlow::Continue
        });
    }

    settings_root.set_spacing(6);
    let settings_scroll = gtk::ScrolledWindow::new();
    settings_scroll.set_child(Some(&settings_root));
    settings_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    let settings_close_button = gtk::Button::with_label("Close");
    settings_close_button.set_halign(gtk::Align::End);
    settings_close_button.set_margin_top(6);
    settings_root.append(&settings_close_button);
    settings_window.set_child(Some(&settings_scroll));
    {
        let settings_window = settings_window.clone();
        settings_close_button.connect_clicked(move |_| settings_window.set_visible(false));
    }
    {
        let settings_window = settings_window.clone();
        settings_window.connect_close_request(move |window| {
            window.set_visible(false);
            gtk::glib::Propagation::Stop
        });
    }
    {
        let settings_window = settings_window.clone();
        settings_button.connect_clicked(move |_| settings_window.present());
    }
    window.set_child(Some(&root));
    if saved_settings.start_hidden && tray_available {
        window.set_visible(false);
        status.set_text("Hue Sync started hidden in the system tray.");
    } else {
        window.present();
    }
    if saved_settings.start_with_sync {
        if service_enabled.get() && service_active.get() {
            status.set_text("Hue Sync service is already running.");
        } else {
            start_button.emit_clicked();
        }
    }
}

fn run_command<F>(
    child_slot: &Rc<RefCell<Option<Child>>>,
    status: &gtk::Label,
    args: Vec<String>,
    running_message: &str,
    on_complete: F,
) -> bool
where
    F: FnOnce(Output) + 'static,
{
    if child_slot.borrow().is_some() {
        status.set_text("Another Hue Sync operation is still running.");
        return false;
    }

    let is_sync = args.first().is_some_and(|argument| argument == "sync");
    let mut command = cli_command();
    command.args(args);
    if is_sync {
        // Keep the long-running stream process from blocking on unread output pipes.
        command.stdout(Stdio::null()).stderr(Stdio::null());
    } else {
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    let child = match command.spawn()
    {
        Ok(child) => child,
        Err(error) => {
            status.set_text(&format!("Could not start hue-sync: {error}"));
            return false;
        }
    };

    *child_slot.borrow_mut() = Some(child);
    status.set_text(running_message);

    let child_slot = child_slot.clone();
    let mut completion = Some(on_complete);
    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        let finished = {
            let mut slot = child_slot.borrow_mut();
            match slot.as_mut() {
                Some(child) => match child.try_wait() {
                    Ok(Some(_)) => true,
                    Ok(None) => false,
                    Err(_) => true,
                },
                None => return gtk::glib::ControlFlow::Break,
            }
        };

        if !finished {
            return gtk::glib::ControlFlow::Continue;
        }

        if let Some(child) = child_slot.borrow_mut().take() {
            if let Some(callback) = completion.take() {
                match child.wait_with_output() {
                    Ok(output) => callback(output),
                    Err(error) => {
                        let output = Output {
                            status: std::process::ExitStatus::from_raw(1 << 8),
                            stdout: Vec::new(),
                            stderr: error.to_string().into_bytes(),
                        };
                        callback(output);
                    }
                }
            }
        }
        gtk::glib::ControlFlow::Break
    });
    true
}


impl SyncStateUi {
    fn set_syncing(&self, syncing: bool) {
        // Streaming overrides the lights, so scenes are only offered while idle.
        self.scene_controls.set_sensitive(!syncing);
        self.scene_controls.set_tooltip_text(syncing.then_some("Stop synchronisation to activate a scene."));
        if syncing {
            self.notice_box.add_css_class("warning");
            self.notice_box.remove_css_class("card");
            self.notice_label.set_markup("<b>Synchronisation is active.</b>\nStop Hue Sync before changing the Bridge or Entertainment area below. Discovery, pairing, creating/selecting areas and arranging lamps are unavailable while syncing.");
        } else {
            self.notice_box.remove_css_class("warning");
            self.notice_box.add_css_class("card");
            self.notice_label.set_text("Stop synchronisation before changing Bridge or Entertainment area settings. Audio and lighting controls in the main window remain available while syncing.");
        }
    }
}

fn configure_slider(scale: &gtk::Scale) {
    // Keep every lighting slider aligned and visually consistent.
    scale.set_draw_value(true);
    scale.set_value_pos(gtk::PositionType::Right);
    scale.set_digits(0);
    scale.set_hexpand(true);
    scale.set_size_request(260, -1);
}

fn update_audio_source(source: &str) -> anyhow::Result<()> {
    let mut config = AppConfig::load()?;
    config.settings.audio_source = source.to_string();
    config.settings.validate()?;
    config.save()
}

fn parse_available_lamps(output: &str) -> Vec<AvailableLamp> {
    output.lines().filter_map(|line| {
        let (service_id, name) = line.split_once('\t')?;
        if service_id.trim().is_empty() { return None; }
        Some(AvailableLamp { service_id: service_id.trim().to_string(), name: name.trim().to_string() })
    }).collect()
}

fn show_normal_scene(label: &gtk::Label, scene: Option<&NormalScene>) {
    label.set_text(scene.map_or("Not set", |scene| scene.name.as_str()));
    // The label is ellipsized, so keep the full name reachable.
    label.set_tooltip_text(scene.map(|scene| scene.name.as_str()));
}

fn update_normal_scene(scene: Option<NormalScene>) -> anyhow::Result<()> {
    let mut config = AppConfig::load()?;
    config.normal_scene = scene;
    config.save()
}

/// Match the saved normal scene against the scenes on the Bridge.
fn refresh_normal_scene(scenes: &[Scene]) -> anyhow::Result<Option<NormalScene>> {
    let Some(saved) = AppConfig::load()?.normal_scene else { return Ok(None) };
    let current = scenes.iter().find(|scene| scene.id == saved.id)
        .map(|scene| NormalScene { id: scene.id.clone(), name: scene.label() });
    if current.as_ref() != Some(&saved) {
        update_normal_scene(current.clone())?;
    }
    Ok(current)
}

fn parse_scenes(output: &str) -> Vec<Scene> {
    output.lines().filter_map(|line| {
        let mut fields = line.splitn(3, '\t');
        Some(Scene {
            id: fields.next()?.to_string(),
            group: fields.next()?.to_string(),
            name: fields.next()?.to_string(),
        })
    }).collect()
}

fn parse_lamps(output: &str) -> Vec<LampPosition> {
    output.lines().filter_map(|line| {
        let mut fields = line.split('\t');
        let channel_id = fields.next()?.parse::<u8>().ok()?;
        let name = fields.next()?.to_string();
        let x = fields.next()?.parse::<f32>().ok()?.clamp(0.0, 1.0);
        let y = fields.next()?.parse::<f32>().ok()?.clamp(0.0, 1.0);
        Some(LampPosition { channel_id, name, x, y })
    }).collect()
}

fn parse_audio_apps(output: &str) -> Vec<AudioApp> {
    output.lines().filter_map(|line| {
        let (binary, name) = line.split_once('\t')?;
        if binary.trim().is_empty() { return None; }
        Some(AudioApp {
            name: if name.trim().is_empty() { binary.to_string() } else { name.trim().to_string() },
            source: binary.trim().to_string(),
        })
    }).collect()
}

fn update_setting(update: impl FnOnce(&mut SyncSettings)) -> anyhow::Result<()> {
    let mut config = AppConfig::load()?;
    update(&mut config.settings);
    config.settings.validate()?;
    config.save()
}

fn command_error(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let detail = if stderr.trim().is_empty() { stdout.trim() } else { stderr.trim() };
    if detail.is_empty() { format!("exit status {}", output.status) } else { detail.to_string() }
}

fn parse_areas(output: &str) -> Vec<Area> {
    output.lines().filter_map(|line| {
        let line = line.trim();
        let (name, details) = line.split_once("  [")?;
        let id = details.split_whitespace().last()?.trim_end_matches(']');
        if id.len() != 36 || !id.contains('-') {
            return None;
        }
        let raw_name = name.trim();
        Some(Area {
            name: raw_name.trim_start_matches("* ").to_string(),
            id: id.to_string(),
            selected: raw_name.starts_with("* "),
        })
    }).collect()
}

fn systemctl_user(args: &[&str]) -> anyhow::Result<()> {
    let output = Command::new("systemctl").arg("--user").args(args).output()
        .map_err(|error| anyhow::anyhow!("could not run systemctl: {error}"))?;
    if !output.status.success() {
        anyhow::bail!("systemctl {} failed: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim());
    }
    Ok(())
}

fn systemd_service_installed() -> bool {
    let _ = systemctl_user(&["daemon-reload"]);
    Command::new("systemctl").args(["--user", "cat", "hue-sync.service"])
        .stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn systemd_service_enabled() -> bool {
    Command::new("systemctl").args(["--user", "is-enabled", "--quiet", "hue-sync.service"])
        .stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn systemd_service_active() -> bool {
    Command::new("systemctl").args(["--user", "is-active", "--quiet", "hue-sync.service"])
        .stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn cli_command() -> Command {
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            let sibling = directory.join("hue-sync");
            if sibling.is_file() {
                return Command::new(sibling);
            }
        }
    }
    Command::new("hue-sync")
}