//! The routes of the app. The pages are nested in one layout, `Shell`, which shows the header, the
//! navigation and the sign-in check.

// The `Routable` derive emits code after a call that never returns, which trips `unreachable_code`.
// The warning comes from the generated code, so the allow covers the whole module.
#![allow(unreachable_code)]

use dioxus::prelude::*;
use dioxus_i18n::{prelude::*, t};

use crate::common::prelude::window;
use crate::components::ui::NAV_LINK;
use crate::pages::absences::AbsencesPage;
use crate::pages::holidays::HolidaysPage;
use crate::pages::home::HomePage;
use crate::pages::projects::ProjectsPage;
use crate::pages::reports::ReportsPage;
use crate::pages::settings::{to_app_language, SettingsPage};
use crate::pages::tokens::TokensPage;
use crate::{api, STATE};

#[derive(Routable, Clone, Debug, PartialEq)]
#[rustfmt::skip]
/// The routes of the app. The pages are nested in the shell layout, which shows the header and the navigation.
pub enum Route {
    #[layout(Shell)]
        #[route("/")]
        HomePage {},
        #[route("/projects")]
        ProjectsPage {},
        #[route("/absences")]
        AbsencesPage {},
        #[route("/holidays")]
        HolidaysPage {},
        #[route("/tokens")]
        TokensPage {},
        #[route("/reports")]
        ReportsPage {},
        #[route("/settings")]
        SettingsPage {},
    #[end_layout]
    #[route("/:..route")]
    NotFound { route: Vec<String> },
}

/// Shown for unknown URLs.
#[component]
fn NotFound(route: Vec<String>) -> Element {
    let path = format!("/{}", route.join("/"));
    rsx! {
        div { class: "flex flex-col gap-4",
            p { "Page not found: {path}" }
            Link { to: Route::HomePage {}, class: NAV_LINK, {t!("nav-calendar")} }
        }
    }
}

/// Sends the browser to the identity provider and back to `/`.
///
/// `/auth` is served by the auth layer; it redirects straight to the provider, so the
/// user does not see an intermediate page.
fn sign_in() {
    if let Err(err) = window().location().set_href("/auth") {
        tracing::error!("could not start sign-in: {err:?}");
    }
}

/// Whether a request failed because nobody is signed in.
fn is_signed_out<T>(result: &api::ApiResult<T>) -> bool {
    matches!(result, Err(api::ApiError::Status { code: 401, .. }))
}

/// The project on GitHub, which the footer links to.
const REPOSITORY_URL: &str = "https://github.com/aellwein/t-rex";

/// The style of the links in the footer.
const FOOTER_LINK: &str = "underline hover:text-neutral-700 dark:hover:text-neutral-200";

/// The longest commit hash the footer shows.
const SHORT_COMMIT_LEN: usize = 7;

/// The first characters of a commit hash, which is what the footer shows.
fn short_commit(commit: &str) -> &str {
    commit.get(..SHORT_COMMIT_LEN).unwrap_or(commit)
}

/// The page of a commit on GitHub.
fn commit_url(commit: &str) -> String {
    format!("{REPOSITORY_URL}/commit/{commit}")
}

/// Page frame shared by every route: header, navigation and the current page.
#[component]
pub fn Shell() -> Element {
    let settings = use_resource(|| async { api::get_settings().await });
    let me = use_resource(|| async { api::get_me().await });
    let version = use_resource(|| async { api::get_version().await });
    let mut i18n = i18n();

    // Not signed in: go to the identity provider right away.
    use_effect(move || {
        if let Some(result) = &*me.read() {
            if is_signed_out(result) {
                sign_in();
            }
        }
    });

    // Once the saved settings arrive, apply their theme and language.
    // Only the resource is read here, so changes made in the header do not get reverted.
    use_effect(move || {
        if let Some(Ok(current)) = &*settings.read() {
            STATE.write().theme = current.theme.clone();
            STATE.write().language = to_app_language(current.language);
            STATE.write().show_email = current.show_email;
            i18n.set_language(to_app_language(current.language).into());
        }
    });

    // The version and the commit of the build, once the server has answered.
    let build = match &*version.read() {
        Some(Ok(info)) => Some((info.version.clone(), info.commit.clone())),
        _ => None,
    };

    // The name is shown unless the user chose to show the email instead.
    let show_email = STATE.read().show_email;
    let label = match &*me.read() {
        Some(Ok(account)) if show_email => account.email.clone(),
        Some(Ok(account)) => account.name.clone(),
        _ => None,
    };

    rsx! {
        div { class: "container mx-auto max-w-5xl px-4 my-4",
            header { class: "flex flex-wrap items-center gap-2 py-2",
                span { class: "text-2xl font-bold mr-auto", {t!("title")} }
                if let Some(label) = label {
                    span { class: "text-sm text-neutral-600 dark:text-neutral-300 break-all", "{label}" }
                }
            }
            nav { class: "flex flex-wrap gap-2 mb-4 print:hidden",
                Link { to: Route::ReportsPage {}, class: NAV_LINK, {t!("nav-reports")} }
                Link { to: Route::HomePage {}, class: NAV_LINK, {t!("nav-calendar")} }
                Link { to: Route::ProjectsPage {}, class: NAV_LINK, {t!("nav-projects")} }
                Link { to: Route::AbsencesPage {}, class: NAV_LINK, {t!("nav-absences")} }
                Link { to: Route::HolidaysPage {}, class: NAV_LINK, {t!("nav-holidays")} }
                Link { to: Route::TokensPage {}, class: NAV_LINK, {t!("nav-tokens")} }
                Link { to: Route::SettingsPage {}, class: NAV_LINK, {t!("nav-settings")} }
            }
            main { Outlet::<Route> {} }
            footer { class: "mt-8 text-xs text-neutral-500 dark:text-neutral-400 text-center print:hidden",
                a { class: FOOTER_LINK, href: REPOSITORY_URL, target: "_blank", rel: "noopener noreferrer",
                    {t!("footer-project")}
                }
                if let Some((version, commit)) = build {
                    if let Some(commit) = commit {
                        span { class: "mx-2", aria_hidden: "true", "|" }
                        a {
                            class: FOOTER_LINK,
                            href: commit_url(&commit),
                            target: "_blank",
                            rel: "noopener noreferrer",
                            {t!("footer-commit", hash: short_commit(&commit))}
                        }
                    }
                    span { class: "mx-2", aria_hidden: "true", "|" }
                    span { {t!("footer-version", version: version)} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_footer_shows_seven_characters_of_the_commit() {
        assert_eq!(
            short_commit("a1b2c3d4e5f60718293a4b5c6d7e8f9012345678"),
            "a1b2c3d"
        );
        assert_eq!(short_commit("a1b2c3d"), "a1b2c3d");
    }

    #[test]
    fn a_short_commit_is_shown_as_it_is() {
        assert_eq!(short_commit("abc"), "abc");
        assert_eq!(short_commit(""), "");
    }

    #[test]
    fn the_commit_links_to_its_page_on_github() {
        assert_eq!(
            commit_url("a1b2c3d4e5f60718293a4b5c6d7e8f9012345678"),
            "https://github.com/aellwein/t-rex/commit/a1b2c3d4e5f60718293a4b5c6d7e8f9012345678"
        );
    }
}
