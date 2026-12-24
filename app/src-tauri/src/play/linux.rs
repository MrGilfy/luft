//! Linux (WebKitGTK) specifics of the play WebViews.

use std::error::Error;

use gtk::{gio, glib, prelude::*};
use luft_core::{
    Platform,
    navigation::{self, Decision, NavigationKind},
};
use tauri::{AppHandle, Window};
use webkit2gtk::{
    LoadEvent, NavigationPolicyDecision, NavigationPolicyDecisionExt, NavigationType,
    PolicyDecisionExt, PolicyDecisionType, URIRequestExt, WebView, WebViewExt,
};
use wry::{WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

/// Tauri 2.13 with `unstable` puts the window's WebViews into a `GtkFixed`
/// (`TauriWebviewContainer`) in the window's `default_vbox`. The play views go into the same
/// container, above the UI WebView.
pub fn find_container(window: &Window) -> Result<gtk::Fixed, Box<dyn Error>> {
    window
        .default_vbox()?
        .children()
        .into_iter()
        .find_map(|child| child.downcast::<gtk::Fixed>().ok())
        .ok_or_else(|| "no GtkFixed WebView container found; is Tauri's `unstable` feature enabled?".into())
}

pub fn build(
    builder: WebViewBuilder<'_>,
    container: &gtk::Fixed,
    platform: Platform,
    app: AppHandle,
) -> Result<wry::WebView, Box<dyn Error>> {
    let popup_app = app.clone();
    let view = builder
        .with_new_window_req_handler(move |_url, features| wry::NewWindowResponse::Create {
            webview: create_popup(platform, popup_app.clone(), &features.opener.webview),
        })
        .build_gtk(container)?;
    let webview = view.webview();
    if super::lean_memory() {
        apply_lean_memory(&webview);
    }
    watch_reachable(&webview, platform, app.clone());
    attach_policy(&webview, platform, app);
    Ok(view)
}

/// Tells `play` when a page cannot be reached at all, and when one arrives. WebKit reports both
/// for the address (like a browser's address bar); the page itself is not touched. Every other
/// failure (a certificate, a download, a page that broke off halfway) stays WebKit's own.
fn watch_reachable(view: &WebView, platform: Platform, app: AppHandle) {
    let failed = app.clone();
    view.connect_load_failed(move |_, event, uri, error| {
        if event == LoadEvent::Committed || !is_unreachable(error) {
            return false;
        }
        let uri = uri.to_owned();
        super::on_main(&failed, move || super::unreachable(platform, uri));
        true // no error page from WebKit
    });
    view.connect_load_changed(move |_, event| {
        if event == LoadEvent::Committed {
            super::on_main(&app, move || super::arrived(platform));
        }
    });
}

/// No network, no such address, nobody answers there, or no answer in time.
fn is_unreachable(error: &glib::Error) -> bool {
    use gio::IOErrorEnum as Io;

    if error.kind::<gio::ResolverError>().is_some() {
        return true;
    }
    // The connection broke off while it was set up; a bad certificate is another matter.
    if matches!(error.kind::<gio::TlsError>(), Some(gio::TlsError::NotTls | gio::TlsError::Eof)) {
        return true;
    }
    matches!(
        error.kind::<Io>(),
        Some(
            Io::HostNotFound
                | Io::HostUnreachable
                | Io::NetworkUnreachable
                | Io::ConnectionRefused
                | Io::BrokenPipe
                | Io::NotConnected
                | Io::TimedOut
                | Io::ProxyFailed
        )
    )
}

/// Applies the navigation policy (luft_core::navigation). Only the navigation type and the
/// target URL are looked at.
fn attach_policy(view: &WebView, platform: Platform, app: AppHandle) {
    view.connect_decide_policy(move |_, decision, kind| {
        if !matches!(kind, PolicyDecisionType::NavigationAction | PolicyDecisionType::NewWindowAction) {
            return false;
        }
        let Some(action) = decision
            .downcast_ref::<NavigationPolicyDecision>()
            .and_then(|d| d.navigation_action())
        else {
            return false;
        };
        let Some(uri) = action.request().and_then(|r| r.uri()) else {
            return false;
        };
        let nav_kind = if action.navigation_type() == NavigationType::LinkClicked {
            NavigationKind::LinkClick
        } else {
            NavigationKind::Other
        };
        match navigation::decide(platform, nav_kind, &uri) {
            Decision::Stay => false, // default handling: load (or create the popup)
            Decision::OpenExternally => {
                decision.ignore();
                super::open_external(&app, platform, &uri);
                true
            }
            Decision::Block => {
                decision.ignore();
                let scheme = uri.split(':').next().unwrap_or_default();
                eprintln!("[play:{}] blocked a '{scheme}:' navigation", platform.id());
                true
            }
        }
    });
}

/// `window.open` from the page, typically a login popup (Google, Apple, Facebook). Built
/// directly on WebKitGTK so that `window.close()` from the page closes the window, which
/// wry's default does not. The popup shares the opener's session via `related_view`.
fn create_popup(platform: Platform, app: AppHandle, opener: &WebView) -> WebView {
    let view = WebView::builder().related_view(opener).build();
    attach_policy(&view, platform, app.clone());

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(560, 720);
    if let Some(parent) = opener.toplevel().and_then(|top| top.downcast::<gtk::Window>().ok()) {
        window.set_transient_for(Some(&parent));
        window.set_destroy_with_parent(true);
    }
    window.add(&view);

    let shown = window.clone();
    view.connect_ready_to_show(move |_| shown.show_all());
    let closing = window.clone();
    view.connect_close(move |_| closing.close());

    // Window title: the host only, like a minimal address bar.
    let titled = window.clone();
    view.connect_load_changed(move |view, event| {
        if event == LoadEvent::Committed {
            let uri = view.uri().map(|uri| uri.to_string()).unwrap_or_default();
            titled.set_title(navigation::host_of(&uri).unwrap_or("…"));
        }
    });

    view.connect_create(move |view, _action| Some(create_popup(platform, app.clone(), view).upcast()));
    view
}

/// Memory experiment: smaller memory caches and no back-forward cache.
/// Both are plain browser settings; nothing in the page is touched.
fn apply_lean_memory(view: &WebView) {
    use webkit2gtk::{CacheModel, SettingsExt, WebContextExt};

    if let Some(context) = view.context() {
        context.set_cache_model(CacheModel::DocumentBrowser);
    }
    if let Some(settings) = WebViewExt::settings(view) {
        settings.set_enable_page_cache(false);
    }
}

pub fn go_back(view: &wry::WebView) {
    view.webview().go_back();
}

/// Ends a load that is still under way.
pub fn stop(view: &wry::WebView) {
    view.webview().stop_loading();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_page_that_cannot_be_reached_counts() {
        use gio::{IOErrorEnum as Io, ResolverError, TlsError};
        use webkit2gtk::{NetworkError, PolicyError};

        let io = |kind| is_unreachable(&glib::Error::new(kind, ""));
        for kind in [Io::HostUnreachable, Io::NetworkUnreachable, Io::ConnectionRefused, Io::BrokenPipe, Io::TimedOut] {
            assert!(io(kind), "{kind:?}");
        }
        assert!(is_unreachable(&glib::Error::new(ResolverError::TemporaryFailure, "")));
        assert!(is_unreachable(&glib::Error::new(ResolverError::NotFound, "")));
        assert!(is_unreachable(&glib::Error::new(TlsError::NotTls, "")));
        assert!(is_unreachable(&glib::Error::new(TlsError::Eof, "")));

        // A load ended by another one, a download, a certificate: not the network's fault.
        assert!(!io(Io::Cancelled));
        assert!(!is_unreachable(&glib::Error::new(NetworkError::Cancelled, "")));
        assert!(!is_unreachable(&glib::Error::new(PolicyError::FrameLoadInterruptedByPolicyChange, "")));
        assert!(!is_unreachable(&glib::Error::new(TlsError::BadCertificate, "")));
    }
}
