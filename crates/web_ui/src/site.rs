// sovereign-rust/v1 {"id":"web_ui.site","purpose":"Compose the public site, native route destinations and accessible theme control."}

use dioxus::prelude::*;
use sov_time_browser_interop::{
    location, save_theme, set_description, set_title, theme_preference,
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

/// Main product site and client workbench entry.
pub fn app() -> Element {
    let current = use_hook(|| {
        let (path, query) = location();
        let page = Page::from_path(&path);
        set_title(&format!("{} | SOV-TIME", page.label()));
        set_description(page.description());
        (page, query)
    });
    let page = current.0;
    let mut theme = use_signal(|| theme_preference().to_string());
    let pages = [
        Page::Home,
        Page::Workbench,
        Page::Algorithms,
        Page::Examples,
        Page::Docs,
    ];

    rsx! {
        div { class: "site", "data-theme": "{theme}",
            a { class: "skip", href: "#content", "Skip to content" }
            header { class: "site-header",
                div { class: "nav-shell",
                    a { class: "wordmark", href: "/", img { src: "/brand/mark.svg", alt: "", width: "30", height: "30" } "SOV-TIME" }
                    nav { class: "site-navigation", aria_label: "Main navigation",
                        for item in pages {
                            a { href: item.path(), aria_current: if item == page { Some("page") } else { None }, "{item.label()}" }
                        }
                        a { href: REPOSITORY, "GitHub" }
                    }
                    label { class: "theme-picker",
                        span { class: "sr-only", "Theme" }
                        select { id: "theme", value: "{theme}", onchange: move |event| {
                            let value = event.value();
                            if matches!(value.as_str(), "system" | "dark" | "light") {
                                save_theme(&value);
                                theme.set(value);
                            }
                        },
                            option { value: "system", "System theme" }
                            option { value: "dark", "Dark" }
                            option { value: "light", "Light" }
                        }
                    }
                    a { class: "button header-launch", href: "/workbench", "Launch Workbench" }
                }
            }
            main { id: "content", tabindex: "-1",
                match page {
                    Page::Home => pages::home(),
                    Page::Workbench => rsx! { workbench::Workbench { example: example_from_query(&current.1).unwrap_or("basic").to_owned() } },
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
                            a { href: item.path(), aria_current: if item == page { Some("page") } else { None }, "{item.label()}" }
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
