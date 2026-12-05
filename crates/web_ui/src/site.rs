// sovereign-rust/v1 {"id":"web_ui.site","purpose":"Compose the persistent site shell, client route content and accessible theme control."}

use std::{cell::Cell, rc::Rc};

use dioxus::prelude::*;
use sov_time_browser_interop::{
    SiteNavigation, focus_element, location, present_route, save_theme, set_description, set_title,
    theme_preference,
};

use crate::{examples, pages, workbench};

const REPOSITORY: &str = "https://github.com/Sovereign-Systems/sov-time";

#[derive(Clone, Copy, Eq, PartialEq)]
enum Page {
    Home,
    Workbench,
    Algorithms,
    Examples,
    Docs,
    Architecture,
    About,
    Missing,
}

impl Page {
    fn from_path(path: &str) -> Self {
        match path.strip_suffix('/').unwrap_or(path) {
            "" => Self::Home,
            "/workbench" => Self::Workbench,
            "/algorithms" => Self::Algorithms,
            "/examples" => Self::Examples,
            "/docs" => Self::Docs,
            "/architecture" => Self::Architecture,
            "/about" => Self::About,
            _ => Self::Missing,
        }
    }

    fn is_product_route(path: &str) -> bool {
        Self::from_path(path) != Self::Missing
    }

    fn label(self) -> &'static str {
        match self {
            Self::Home => "Product",
            Self::Workbench => "Workbench",
            Self::Algorithms => "Algorithms",
            Self::Examples => "Examples",
            Self::Docs => "Documentation",
            Self::Architecture => "Architecture",
            Self::About => "About",
            Self::Missing => "Page not found",
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Home | Self::Missing => "/",
            Self::Workbench => "/workbench",
            Self::Algorithms => "/algorithms",
            Self::Examples => "/examples",
            Self::Docs => "/docs",
            Self::Architecture => "/architecture",
            Self::About => "/about",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Home => {
                "Analyze, simulate and compare deterministic real-time scheduling in the browser with Rust and WebAssembly."
            }
            Self::Workbench => {
                "Edit exact periodic task scenarios and inspect proofs and committed processor traces under EDF, RM and DM."
            }
            Self::Algorithms => {
                "Work through EDF demand, RM response time and DM priorities for a bounded single-processor model."
            }
            Self::Examples => {
                "Load verified real-time workloads, deadline witnesses, idle intervals and resource-limit examples."
            }
            Self::Docs => {
                "Learn how to run, interpret and reproduce results from the SOV-TIME scheduling workbench."
            }
            Self::Architecture => {
                "Inspect the bounded Rust domain, browser interop, Dioxus UI and WebAssembly delivery."
            }
            Self::About => {
                "Explore the engineering practice behind the open-source SOV-TIME project and where to collaborate."
            }
            Self::Missing => "Find your way back to the SOV-TIME workbench and documentation.",
        }
    }
}

pub(crate) fn example_from_query(query: &str) -> Option<&str> {
    let query = query.strip_prefix('?')?;
    if query.len() > 128 {
        return None;
    }
    query
        .split('&')
        .find_map(|parameter| parameter.strip_prefix("example="))
}

#[component]
fn SiteHeader(page: Page, theme: Signal<&'static str>, route: Signal<(String, String)>) -> Element {
    let mut menu_open = use_signal(|| false);
    use_effect(move || {
        let _route = route.read();
        menu_open.set(false);
    });
    let pages = [
        Page::Home,
        Page::Workbench,
        Page::Algorithms,
        Page::Examples,
        Page::Docs,
        Page::Architecture,
        Page::About,
    ];
    rsx! {
        header { class: "site-header", "data-menu-open": "{menu_open}",
            onkeydown: move |event: KeyboardEvent| {
                if event.key() == Key::Escape && menu_open() {
                    focus_element("mobile-menu");
                    menu_open.set(false);
                }
            },
            div { class: "nav-shell",
                a { class: "wordmark", href: "/", img { src: "/brand/mark.svg", alt: "", width: "30", height: "30" } "SOV-TIME" }
                button { r#type: "button", id: "mobile-menu", class: "secondary mobile-menu",
                    aria_expanded: "{menu_open}", aria_controls: "primary-navigation",
                    onclick: move |_| menu_open.toggle(),
                    "Menu"
                }
                nav { id: "primary-navigation", class: "site-navigation", aria_label: "Main navigation",
                    for item in pages {
                        a { href: item.path(), aria_current: if item == page { Some("page") } else { None }, "{item.label()}" }
                    }
                    a { class: "source-link", href: REPOSITORY, "GitHub " span { aria_hidden: "true", "↗" } }
                }
                div { class: "theme-switch", role: "group", aria_label: "Color theme",
                    for (value, label, icon) in [
                        ("system", "System theme", "M2.5 3.5h15v10h-15zM7 17h6m-3-3.5V17"),
                        ("light", "Light theme", "M10 2v2m0 12v2M2 10h2m12 0h2M4.3 4.3l1.4 1.4m8.6 8.6 1.4 1.4m0-11.4-1.4 1.4m-8.6 8.6-1.4 1.4M10 6.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z"),
                        ("dark", "Dark theme", "M16.7 12.2A7 7 0 0 1 7.8 3.3 7.1 7.1 0 1 0 16.7 12.2z"),
                    ] {
                        button { key: "{value}", r#type: "button", aria_label: label,
                            aria_pressed: if theme() == value { "true" } else { "false" },
                            "data-theme-choice": value,
                            onclick: move |_| { save_theme(value); theme.set(value); },
                            svg { view_box: "0 0 20 20", width: "20", height: "20", "aria-hidden": "true",
                                path { d: icon, fill: "none", stroke: "currentColor", stroke_width: "1.45", stroke_linecap: "round", stroke_linejoin: "round" }
                            }
                        }
                    }
                }
                a { class: "button header-launch", href: "/workbench", "Launch Workbench" }
            }
        }
    }
}

/// Main product site and client workbench entry.
pub fn app() -> Element {
    let route = use_signal(location);
    let _navigation = use_hook(move || {
        Rc::new(SiteNavigation::start(Page::is_product_route, move || {
            let mut route = route;
            let target = location();
            if *route.peek() != target {
                route.set(target);
            }
        }))
    });
    let presented = use_hook(|| Rc::new(Cell::new(false)));
    use_effect(move || {
        let route = route.read();
        let page = Page::from_path(&route.0);
        set_title(&format!("{} | SOV-TIME", page.label()));
        set_description(page.description());
        present_route(presented.replace(true));
    });
    let current = route.read();
    let page = Page::from_path(&current.0);
    let theme = use_signal(theme_preference);

    rsx! {
        div { class: "site", "data-theme": "{theme}",
            a { class: "skip", href: "#content", "Skip to content" }
            SiteHeader { page, theme, route }
            main { id: "content", tabindex: "-1",
                match page {
                    Page::Home => pages::home(),
                    Page::Workbench => rsx! { workbench::Workbench {
                        key: "{current.1}",
                        example: example_from_query(&current.1).unwrap_or("basic").to_owned(),
                    } },
                    Page::Algorithms => pages::algorithms(),
                    Page::Examples => examples::library(),
                    Page::Docs => pages::docs(),
                    Page::Architecture => pages::architecture(),
                    Page::About => pages::about(),
                    Page::Missing => rsx! {
                        article { class: "page",
                            h1 { "Page not found" }
                            p { class: "lede", "The requested destination is unavailable." }
                            a { class: "button", href: "/", "Return to product home" }
                            a { class: "button secondary", href: "/workbench", "Open Workbench" }
                        }
                    },
                }
            }
            footer { class: "site-footer",
                div { class: "footer-inner",
                    a { class: "wordmark", href: "/", img { src: "/brand/mark.svg", alt: "", width: "28", height: "28" } "SOV-TIME" }
                    nav { aria_label: "Project",
                        for item in [Page::Architecture, Page::About] {
                            a { href: item.path(), "{item.label()}" }
                        }
                        a { href: "{REPOSITORY}/blob/main/CONTRIBUTING.md", "Contribute" }
                        a { href: "{REPOSITORY}/security", "Security" }
                        a { href: REPOSITORY, "Source ↗" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, example_from_query};

    #[test]
    fn routes_and_example_queries_are_explicit() {
        assert!(Page::from_path("/workbench") == Page::Workbench);
        assert!(Page::from_path("/docs/") == Page::Docs);
        assert!(Page::from_path("/workbench/more") == Page::Missing);
        assert_eq!(
            example_from_query("?other=1&example=compare"),
            Some("compare")
        );
        assert_eq!(
            example_from_query(&format!("?example={}", "a".repeat(129))),
            None
        );
    }
}
