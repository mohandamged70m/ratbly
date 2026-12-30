//! App shell (roadmap step 2): window frame with a sidebar and views.
//!
//! The sidebar has two groups — "Track" (Home, Goals, Done timeline)
//! and "Your sections" (from the database, with entry counts, plus
//! "New section"). It is 212px wide, collapses to a 68px icon rail
//! with tooltips, and can sit on the left or the right. Theme, side
//! and collapsed state persist in the settings table and are restored
//! on startup.
//!
//! Home is step 3 (already built); Goals/Done timeline are step 6 and
//! section contents are step 5 — those views are honest placeholders.

use dioxus::prelude::*;
use sqlx::sqlite::SqlitePool;

use crate::db;
use crate::db::sections::SectionSummary;
use crate::platform;

/// Dark or light theme (stored as a JSON string setting).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Theme {
    Dark,
    Light,
}

impl Theme {
    fn as_str(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }

    fn toggled(self) -> Self {
        match self {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        }
    }

    fn from_setting(value: &str) -> Option<Self> {
        match serde_json::from_str::<String>(value).ok()?.as_str() {
            "dark" => Some(Theme::Dark),
            "light" => Some(Theme::Light),
            _ => None,
        }
    }

    fn to_setting(self) -> String {
        serde_json::json!(self.as_str()).to_string()
    }
}

/// Which edge the sidebar docks to (stored as a JSON string setting).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SidebarSide {
    Left,
    Right,
}

impl SidebarSide {
    fn as_str(self) -> &'static str {
        match self {
            SidebarSide::Left => "left",
            SidebarSide::Right => "right",
        }
    }

    fn toggled(self) -> Self {
        match self {
            SidebarSide::Left => SidebarSide::Right,
            SidebarSide::Right => SidebarSide::Left,
        }
    }

    fn from_setting(value: &str) -> Option<Self> {
        match serde_json::from_str::<String>(value).ok()?.as_str() {
            "left" => Some(SidebarSide::Left),
            "right" => Some(SidebarSide::Right),
            _ => None,
        }
    }

    fn to_setting(self) -> String {
        serde_json::json!(self.as_str()).to_string()
    }
}

type PoolSignal = Signal<Option<SqlitePool>>;

/// Write one shell preference to the settings table (best effort:
/// a failed write only means the preference is re-asked next launch).
fn persist(pool: PoolSignal, key: &'static str, value: String) {
    spawn(async move {
        if let Some(p) = pool.read().clone() {
            let _ = db::set_setting(&p, key, &value).await;
        }
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Goals,
    DoneTimeline,
    Section,
}

#[component]
pub fn App() -> Element {
    let mut page = use_signal(|| Page::Home);
    let mut selected_section = use_signal(|| None::<String>);
    let mut pool = use_signal(|| None::<SqlitePool>);
    let mut db_status = use_signal(|| "Opening database…".to_string());
    let mut theme = use_signal(|| Theme::Dark);
    let mut side = use_signal(|| SidebarSide::Left);
    let mut collapsed = use_signal(|| false);
    let mut creating_section = use_signal(|| false);
    let mut new_section_name = use_signal(String::new);
    let mut sections_version = use_signal(|| 0u64);

    // Views reach the pool through context (docs/04: UI calls Rust
    // functions directly; no web layer).
    use_context_provider(move || pool);

    // Open + migrate the database once at startup. Data lives in
    // %LOCALAPPDATA%\tratebly\tratebly.db and survives restarts.
    // Then restore the shell preferences saved last time.
    use_resource(move || async move {
        let path = platform::database_file();
        match db::open_app_db(&path).await {
            Ok((p, first_run)) => {
                db_status.set(format!(
                    "Database ready{} · {}",
                    if first_run { " (created)" } else { "" },
                    path.display()
                ));
                if let Ok(Some(v)) = db::get_setting(&p, "theme").await {
                    if let Some(t) = Theme::from_setting(&v) {
                        theme.set(t);
                    }
                }
                if let Ok(Some(v)) = db::get_setting(&p, "sidebar_side").await {
                    if let Some(s) = SidebarSide::from_setting(&v) {
                        side.set(s);
                    }
                }
                if let Ok(Some(v)) = db::get_setting(&p, "sidebar_collapsed").await {
                    if let Ok(b) = serde_json::from_str::<bool>(&v) {
                        collapsed.set(b);
                    }
                }
                pool.set(Some(p));
            }
            Err(e) => db_status.set(format!("Database error: {e}")),
        }
    });

    // Sidebar sections from the database, refreshed whenever
    // `sections_version` is bumped (after creating a section).
    let sections = use_resource(move || async move {
        let _ = *sections_version.read();
        let Some(p) = pool.read().clone() else {
            return Vec::<SectionSummary>::new();
        };
        db::sections::list_sections(&p).await.unwrap_or_default()
    });
    let section_list = sections.read().clone().unwrap_or_default();
    let selected_name = selected_section
        .read()
        .as_ref()
        .and_then(|id| section_list.iter().find(|s| &s.id == id))
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "Section".to_string());

    let current = *page.read();
    let is_collapsed = *collapsed.read();
    let shell_class = format!(
        "shell theme-{} side-{}",
        theme.read().as_str(),
        side.read().as_str()
    );
    let sidebar_class = if is_collapsed {
        "sidebar collapsed"
    } else {
        "sidebar"
    };

    let toggle_theme = move |_| {
        let next = theme.read().toggled();
        theme.set(next);
        persist(pool, "theme", next.to_setting());
    };
    let toggle_side = move |_| {
        let next = side.read().toggled();
        side.set(next);
        persist(pool, "sidebar_side", next.to_setting());
    };
    let toggle_collapsed = move |_| {
        let next = !*collapsed.read();
        collapsed.set(next);
        persist(
            pool,
            "sidebar_collapsed",
            serde_json::json!(next).to_string(),
        );
    };

    rsx! {
        div { class: "{shell_class}" ,
            aside { class: "{sidebar_class}" ,
                div { class: "brand" ,
                    Icon { kind: "grid" }
                    span { class: "brand-text", "My planner" }
                }
                nav { class: "nav" ,
                    div { class: "group-label", "Track" }
                    NavButton {
                        icon: "home",
                        label: "Home",
                        active: current == Page::Home,
                        onclick: move |_| page.set(Page::Home),
                    }
                    NavButton {
                        icon: "goals",
                        label: "Goals",
                        active: current == Page::Goals,
                        onclick: move |_| page.set(Page::Goals),
                    }
                    NavButton {
                        icon: "done",
                        label: "Done timeline",
                        active: current == Page::DoneTimeline,
                        onclick: move |_| page.set(Page::DoneTimeline),
                    }
                }
                div { class: "side-scroll" ,
                    div { class: "group-label", "Your sections" }
                    if section_list.is_empty() {
                        p { class: "nav-empty", "No sections yet." }
                    }
                    for section in section_list.clone() {
                        {
                            let id = section.id.clone();
                            let active = current == Page::Section
                                && selected_section.read().as_ref() == Some(&section.id);
                            rsx! {
                                NavButton {
                                    key: "{section.id}",
                                    icon: "section",
                                    label: section.name.clone(),
                                    tooltip: "{section.name} · {section.entry_count} entries",
                                    count: section.entry_count,
                                    active,
                                    onclick: move |_| {
                                        selected_section.set(Some(id.clone()));
                                        page.set(Page::Section);
                                    },
                                }
                            }
                        }
                    }
                    if *creating_section.read() {
                        div { class: "new-section-form" ,
                            input {
                                class: "new-section-input",
                                placeholder: "Section name",
                                value: new_section_name.read().clone(),
                                autofocus: true,
                                oninput: move |e| new_section_name.set(e.value()),
                                onkeydown: move |e| {
                                    if e.key() == Key::Enter {
                                        let name = new_section_name.read().trim().to_string();
                                        if !name.is_empty() {
                                            let name2 = name.clone();
                                            new_section_name.set(String::new());
                                            creating_section.set(false);
                                            spawn(async move {
                                                if let Some(p) = pool.read().clone() {
                                                    let _ = db::sections::create_section(&p, &name2).await;
                                                }
                                                let v = *sections_version.read();
                                                sections_version.set(v + 1);
                                            });
                                        }
                                    }
                                },
                            }
                            button {
                                class: "new-section-add",
                                onclick: move |_| {
                                    let name = new_section_name.read().trim().to_string();
                                    if name.is_empty() { return; }
                                    new_section_name.set(String::new());
                                    creating_section.set(false);
                                    spawn(async move {
                                        if let Some(p) = pool.read().clone() {
                                            let _ = db::sections::create_section(&p, &name).await;
                                        }
                                        let v = *sections_version.read();
                                        sections_version.set(v + 1);
                                    });
                                },
                                "Add"
                            }
                            button {
                                class: "icon-btn sidebar-cancel",
                                title: "Cancel",
                                aria_label: "Cancel new section",
                                onclick: move |_| {
                                    new_section_name.set(String::new());
                                    creating_section.set(false);
                                },
                                "×"
                            }
                        }
                    } else {
                        NavButton {
                            icon: "plus",
                            label: "New section",
                            accent: true,
                            onclick: move |_| {
                                if *collapsed.read() {
                                    collapsed.set(false);
                                    persist(pool, "sidebar_collapsed", "false".to_string());
                                }
                                creating_section.set(true);
                            },
                        }
                    }
                }
                div { class: "sidebar-end" ,
                    p { class: "sidebar-foot", "{db_status.read()}" }
                    div { class: "nav" ,
                        NavButton {
                            icon: if *theme.read() == Theme::Dark { "sun" } else { "moon" },
                            label: if *theme.read() == Theme::Dark { "Light" } else { "Dark" },
                            tooltip: if *theme.read() == Theme::Dark {
                                "Switch to light theme".to_string()
                            } else {
                                "Switch to dark theme".to_string()
                            },
                            onclick: toggle_theme,
                        }
                        NavButton {
                            icon: "move",
                            label: "Move side",
                            tooltip: if *side.read() == SidebarSide::Left {
                                "Move sidebar to the right".to_string()
                            } else {
                                "Move sidebar to the left".to_string()
                            },
                            onclick: toggle_side,
                        }
                        NavButton {
                            icon: if is_collapsed { "expand" } else { "collapse" },
                            label: if is_collapsed { "Expand" } else { "Collapse" },
                            onclick: toggle_collapsed,
                        }
                    }
                }
            }
            main { class: "main" ,
                match current {
                    Page::Home => rsx! { crate::ui::home::HomeView {} },
                    Page::Goals => rsx! {
                        PlaceholderView {
                            title: "Goals",
                            step: "Step 6 builds goals and the done timeline.",
                        }
                    },
                    Page::DoneTimeline => rsx! {
                        PlaceholderView {
                            title: "Done timeline",
                            step: "Step 6 builds the done timeline. It never resets (docs/03).",
                        }
                    },
                    Page::Section => rsx! {
                        PlaceholderView {
                            title: selected_name.clone(),
                            step: "Step 5 builds section fields, list and board views.",
                        }
                    },
                }
            }
        }
    }
}

/// One sidebar row: inline-SVG icon, label and optional count.
/// In the collapsed rail the label/count hide (CSS) and a tooltip
/// shows on hover/focus; the native `title` is set either way.
#[component]
fn NavButton(
    icon: &'static str,
    label: String,
    #[props(default = String::new())] tooltip: String,
    #[props(default)] count: Option<i64>,
    #[props(default)] active: bool,
    #[props(default)] accent: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let tip = if tooltip.is_empty() {
        match count {
            Some(n) => format!("{label} · {n} entries"),
            None => label.clone(),
        }
    } else {
        tooltip.clone()
    };
    let mut class = "nav-btn".to_string();
    if active {
        class.push_str(" active");
    }
    if accent {
        class.push_str(" accent");
    }
    rsx! {
        button {
            class: "{class}",
            title: "{tip}",
            aria_label: "{label}",
            onclick: move |e| onclick.call(e),
            Icon { kind: icon }
            span { class: "nav-label", "{label}" }
            if let Some(n) = count {
                span { class: "nav-count", "{n}" }
            }
            span { class: "rail-tip", aria_hidden: "true", "{tip}" }
        }
    }
}

/// Inline SVG icons (stroke style, 24x24 viewBox, `currentColor`).
/// No icon files are shipped; the paths are drawn here.
#[component]
fn Icon(kind: &'static str) -> Element {
    let body = match kind {
        "home" => rsx! {
            path { d: "M3 10.5 12 3l9 7.5" }
            path { d: "M5 9.5V20a1 1 0 0 0 1 1h4v-6h4v6h4a1 1 0 0 0 1-1V9.5" }
        },
        "goals" => rsx! {
            circle { cx: "12", cy: "12", r: "9" }
            circle { cx: "12", cy: "12", r: "5" }
            circle { cx: "12", cy: "12", r: "1.4", fill: "currentColor", stroke: "none" }
        },
        "done" => rsx! {
            path { d: "M4 12.5 9.5 18 20 6.5" }
        },
        "section" => rsx! {
            rect { x: "3", y: "4", width: "7", height: "16", rx: "1.5" }
            rect { x: "14", y: "4", width: "7", height: "16", rx: "1.5" }
        },
        "plus" => rsx! {
            path { d: "M12 5v14M5 12h14" }
        },
        "move" => rsx! {
            path { d: "M4 12h16" }
            path { d: "m7 8-3 4 3 4" }
            path { d: "m17 8 3 4-3 4" }
        },
        "collapse" => rsx! {
            path { d: "m11 7-5 5 5 5" }
            path { d: "m18 7-5 5 5 5" }
        },
        "expand" => rsx! {
            path { d: "m13 7 5 5-5 5" }
            path { d: "m6 7 5 5-5 5" }
        },
        "sun" => rsx! {
            circle { cx: "12", cy: "12", r: "4" }
            path { d: "M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" }
        },
        "moon" => rsx! {
            path { d: "M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8Z" }
        },
        // "grid" (brand mark)
        _ => rsx! {
            rect { x: "3", y: "3", width: "7", height: "7", rx: "1.5" }
            rect { x: "14", y: "3", width: "7", height: "7", rx: "1.5" }
            rect { x: "3", y: "14", width: "7", height: "7", rx: "1.5" }
            rect { x: "14", y: "14", width: "7", height: "7", rx: "1.5" }
        },
    };
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.8",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            aria_hidden: "true",
            {body}
        }
    }
}

#[component]
fn PlaceholderView(title: String, step: &'static str) -> Element {
    rsx! {
        div { class: "view" ,
            h1 { "{title}" }
            p { class: "muted", "{step}" }
            p { "The app starts empty — nothing is added until you create it." }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_setting_roundtrips_and_rejects_garbage() {
        assert_eq!(Theme::from_setting(&Theme::Dark.to_setting()), Some(Theme::Dark));
        assert_eq!(Theme::from_setting(&Theme::Light.to_setting()), Some(Theme::Light));
        assert_eq!(Theme::from_setting("\"blue\""), None);
        assert_eq!(Theme::from_setting("dark"), None);
        assert_eq!(Theme::Dark.toggled(), Theme::Light);
    }

    #[test]
    fn side_setting_roundtrips_and_rejects_garbage() {
        assert_eq!(
            SidebarSide::from_setting(&SidebarSide::Left.to_setting()),
            Some(SidebarSide::Left)
        );
        assert_eq!(
            SidebarSide::from_setting(&SidebarSide::Right.to_setting()),
            Some(SidebarSide::Right)
        );
        assert_eq!(SidebarSide::from_setting("\"top\""), None);
        assert_eq!(SidebarSide::Left.toggled(), SidebarSide::Right);
    }
}
