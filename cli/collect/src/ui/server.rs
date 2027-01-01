//! The HTTP side: routes, the session check, and the headers every answer carries.
//!
//! Every request must name this server in `Host` by address, and carry the session cookie, which the first request
//! gets by bringing the printed token once. A POST must also carry the form token and, when the browser sends an
//! `Origin`, come from this server. Every answer forbids framing and loading anything from anywhere else.

use super::state::{Shared, same};
use super::{accounts as aws, pages};
use anyhow::{Context, Result};
use axum::Router;
use axum::extract::{Path as UrlPath, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

const COOKIE: &str = "qloudpulse_collect_session";

/// Everything the page loads comes from here. Inline scripts and styles are refused, so markup injected into a page
/// could not run.
pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; \
                       form-action 'self'; frame-ancestors 'none'; base-uri 'none'";

const CSS: &str = include_str!("assets/app.css");
const JS: &str = include_str!("assets/app.js");
const NOSCRIPT: &str = include_str!("assets/noscript.css");
const MARK: &str = include_str!("assets/mark.svg");

type Form = axum::Form<HashMap<String, String>>;
type Params = Query<HashMap<String, String>>;

/// Binds `bind` and serves on a thread of its own. The address is checked before this returns, so a port in use is
/// an error here, not a log line later.
pub fn start(
    config_path: PathBuf,
    mut options: super::Options,
    run: Option<super::state::RunLog>,
) -> Result<Arc<Shared>> {
    let bind = options.bind;
    let listener = std::net::TcpListener::bind(bind).with_context(|| format!("the UI cannot listen on {bind}"))?;
    listener.set_nonblocking(true)?;
    let chosen = options.take_token();
    let mut shared = Shared::new(config_path, listener.local_addr()?, options.allow_hosts, run);
    if let Some(token) = chosen {
        shared.token = token;
        shared.token_chosen = true;
    }
    let shared = Arc::new(shared);
    let app = router(shared.clone());
    std::thread::Builder::new().name("ui".into()).spawn(move || {
        let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(r) => r,
            Err(e) => {
                crate::log::warn("ui stopped", &[("error", e.to_string())]);
                return;
            }
        };
        runtime.block_on(async move {
            let result = match tokio::net::TcpListener::from_std(listener) {
                Ok(l) => axum::serve(l, app).await.map_err(anyhow::Error::from),
                Err(e) => Err(e.into()),
            };
            if let Err(e) = result {
                crate::log::warn("ui stopped", &[("error", format!("{e:#}"))]);
            }
        });
    })?;
    Ok(shared)
}

pub fn router(shared: Arc<Shared>) -> Router {
    Router::new()
        .route("/", get(|| async { Redirect::to("/accounts") }))
        .route("/accounts", get(accounts))
        .route("/accounts/role", post(change_role))
        .route("/accounts/check", post(check_roles))
        .route("/accounts/setup", get(setup).post(setup_post))
        .route("/analyze", get(analyze))
        .route("/sample", post(sample))
        .route("/sample/forget", post(forget))
        .route("/sample/load", post(load_snapshot))
        .route("/rules", get(rules).post(rules_draft))
        .route("/rules/preview", post(rules_preview))
        .route("/rules/save", post(rules_save))
        .route("/rules/download", post(rules_download))
        .route("/bundles", get(bundles))
        .route("/bundles/approve", post(approve))
        .route("/bundles/{name}", get(bundle))
        .route("/runs", get(runs))
        .route("/check", post(check))
        .route("/status", get(status))
        .route(
            "/assets/app.css",
            get(|| async { asset("text/css; charset=utf-8", CSS) }),
        )
        .route(
            "/assets/app.js",
            get(|| async { asset("text/javascript; charset=utf-8", JS) }),
        )
        .route(
            "/assets/noscript.css",
            get(|| async { asset("text/css; charset=utf-8", NOSCRIPT) }),
        )
        .route("/assets/mark.svg", get(|| async { asset("image/svg+xml", MARK) }))
        .fallback(|| async {
            (
                StatusCode::NOT_FOUND,
                Html(pages::message("Not found", "No such page.")),
            )
        })
        .layer(middleware::from_fn_with_state(shared.clone(), guard))
        .with_state(shared)
}

fn asset(kind: &'static str, body: &'static str) -> Response {
    ([(header::CONTENT_TYPE, kind)], body).into_response()
}

async fn guard(State(s): State<Arc<Shared>>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    if !s.host_ok(host) {
        return secure(
            (
                StatusCode::MISDIRECTED_REQUEST,
                "This UI answers only when addressed by IP address, as localhost, or by a name given with --ui-allow-host.",
            )
                .into_response(),
        );
    }
    let path = req.uri().path().to_string();
    if path.starts_with("/assets/") {
        return secure(next.run(req).await);
    }
    if let Some(token) = req.uri().query().and_then(|q| {
        url::form_urlencoded::parse(q.as_bytes())
            .find(|(k, _)| k == "token")
            .map(|(_, v)| v.into_owned())
    }) {
        if !same(&token, &s.token) {
            return secure(unauthorized(&s));
        }
        // The token leaves the address bar at once: it lives on as a cookie only this server reads.
        let mut resp = Redirect::to(&path).into_response();
        // Behind an Ingress that ends TLS, the browser only ever sends it back over HTTPS.
        let tls = req
            .headers()
            .get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.eq_ignore_ascii_case("https"));
        let cookie = format!(
            "{COOKIE}={}; HttpOnly; SameSite=Strict; Path=/{}",
            s.token,
            if tls { "; Secure" } else { "" }
        );
        if let Ok(v) = HeaderValue::from_str(&cookie) {
            resp.headers_mut().insert(header::SET_COOKIE, v);
        }
        return secure(resp);
    }
    if !cookie(req.headers()).is_some_and(|c| same(&c, &s.token)) {
        return secure(unauthorized(&s));
    }
    if req.method() != Method::GET && req.method() != Method::HEAD {
        let origin = req.headers().get(header::ORIGIN).and_then(|o| o.to_str().ok());
        if let Some(o) = origin
            && !o
                .strip_prefix("http://")
                .or_else(|| o.strip_prefix("https://"))
                .is_some_and(|h| s.host_ok(h))
        {
            return secure(
                (
                    StatusCode::FORBIDDEN,
                    "A form from another site cannot change this client.",
                )
                    .into_response(),
            );
        }
    }
    secure(next.run(req).await)
}

fn cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v.to_string())
}

fn unauthorized(s: &Shared) -> Response {
    let (title, text) = if s.token_chosen {
        (
            "Open this UI with its token",
            "This page needs the token the UI was started with (--ui-token or QLOUDPULSE_COLLECT_UI_TOKEN): add \
             /?token=<the token> to this UI's address.",
        )
    } else {
        (
            "Open the address the client printed",
            "This page needs the session token. qloudpulse-collect printed an address with it when the UI started: \
             open that one. The token changes every time the UI starts.",
        )
    };
    (StatusCode::UNAUTHORIZED, Html(pages::message(title, text))).into_response()
}

fn secure(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    for (k, v) in [
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        // Not `no-referrer`: under it a browser sends `Origin: null` with this UI's own forms, which the check above
        // must refuse. `same-origin` still keeps every address out of requests to anywhere else.
        (header::REFERRER_POLICY, "same-origin"),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    h.insert("cross-origin-opener-policy", HeaderValue::from_static("same-origin"));
    h.insert("cross-origin-resource-policy", HeaderValue::from_static("same-origin"));
    resp
}

/// Runs a page off the async thread: pages read files, gunzip bundles and run the redactor.
async fn page(f: impl FnOnce() -> Response + Send + 'static) -> Response {
    tokio::task::spawn_blocking(f).await.unwrap_or_else(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html(pages::message("Something went wrong", &e.to_string())),
        )
            .into_response()
    })
}

fn csrf_ok(s: &Shared, form: &HashMap<String, String>) -> bool {
    form.get("csrf").is_some_and(|t| same(t, &s.csrf))
}

fn forbidden() -> Response {
    (
        StatusCode::FORBIDDEN,
        Html(pages::message(
            "Refused",
            "The form is out of date: reload the page and try again.",
        )),
    )
        .into_response()
}

async fn accounts(State(s): State<Arc<Shared>>, Query(q): Params) -> Response {
    page(move || aws::accounts(&s, &q)).await
}

async fn setup(State(s): State<Arc<Shared>>, Query(q): Params) -> Response {
    page(move || aws::setup(&s, &q)).await
}

async fn setup_post(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    page(move || aws::setup_post(&s, &form)).await
}

async fn change_role(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    page(move || aws::change_role(&s, &form)).await
}

async fn check_roles(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    super::start_check(s);
    Redirect::to("/accounts").into_response()
}

async fn analyze(State(s): State<Arc<Shared>>, Query(q): Params) -> Response {
    page(move || pages::analyze(&s, &q)).await
}

async fn sample(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    super::start_sample(s);
    Redirect::to("/analyze").into_response()
}

async fn check(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    super::start_check(s);
    Redirect::to("/runs").into_response()
}

async fn forget(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    super::forget_sample(&s);
    Redirect::to("/analyze").into_response()
}

async fn approve(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    page(move || match pages::approve(&s) {
        Ok(()) => Redirect::to("/bundles").into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Html(pages::message("Not approved", &format!("{e:#}"))),
        )
            .into_response(),
    })
    .await
}

async fn load_snapshot(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    let label = form.get("snapshot").cloned().unwrap_or_default();
    page(move || match super::load_sample(&s, &label) {
        Ok(()) => Redirect::to("/analyze").into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Html(pages::message("Not loaded", &format!("{e:#}"))),
        )
            .into_response(),
    })
    .await
}

async fn rules(State(s): State<Arc<Shared>>, Query(q): Params) -> Response {
    page(move || pages::rules(&s, None, &q)).await
}

async fn rules_draft(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    page(move || pages::rules(&s, Some(&form), &HashMap::new())).await
}

async fn rules_preview(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    page(move || pages::rules_preview(&s, &form)).await
}

async fn rules_save(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    page(move || pages::rules_save(&s, &form)).await
}

async fn rules_download(State(s): State<Arc<Shared>>, axum::Form(form): Form) -> Response {
    if !csrf_ok(&s, &form) {
        return forbidden();
    }
    page(move || pages::rules_download(&s, &form)).await
}

async fn bundles(State(s): State<Arc<Shared>>) -> Response {
    page(move || pages::bundles(&s)).await
}

async fn bundle(State(s): State<Arc<Shared>>, UrlPath(name): UrlPath<String>, Query(q): Params) -> Response {
    page(move || pages::bundle(&s, &name, &q)).await
}

async fn runs(State(s): State<Arc<Shared>>) -> Response {
    page(move || pages::runs(&s)).await
}

/// The status strip alone: the page's script asks for it every few seconds.
async fn status(State(s): State<Arc<Shared>>) -> Response {
    pages::status(&s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    fn app() -> (Arc<Shared>, Router) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.keep().join("c.toml");
        std::fs::write(&path, crate::config::starter()).unwrap();
        let s = Arc::new(Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], None));
        (s.clone(), router(s))
    }

    fn call(app: Router, req: axum::http::Request<Body>) -> Response {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(app.oneshot(req))
            .unwrap()
    }

    fn get(uri: &str, host: &str, cookie: Option<&str>) -> axum::http::Request<Body> {
        let mut b = axum::http::Request::get(uri).header("host", host);
        if let Some(c) = cookie {
            b = b.header("cookie", format!("{COOKIE}={c}"));
        }
        b.body(Body::empty()).unwrap()
    }

    #[test]
    fn needs_our_host_and_the_token() {
        let (s, app) = app();
        let r = call(app.clone(), get("/analyze", "evil.example:7781", Some(&s.token)));
        assert_eq!(r.status(), StatusCode::MISDIRECTED_REQUEST);
        let r = call(app.clone(), get("/analyze", "127.0.0.1:7781", None));
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(r.headers()[header::CONTENT_SECURITY_POLICY], CSP);
        let r = call(app.clone(), get("/analyze", "127.0.0.1:7781", Some("wrong")));
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        let r = call(
            app.clone(),
            get(&format!("/runs?token={}", s.token), "127.0.0.1:7781", None),
        );
        assert_eq!(r.status(), StatusCode::SEE_OTHER);
        assert_eq!(r.headers()[header::LOCATION], "/runs");
        let set = r.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(set.contains("HttpOnly") && set.contains("SameSite=Strict"), "{set}");
        let r = call(app.clone(), get("/runs", "localhost:7781", Some(&s.token)));
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::X_FRAME_OPTIONS], "DENY");
        let r = call(app, get("/assets/app.css", "127.0.0.1:7781", None));
        assert_eq!(r.status(), StatusCode::OK, "assets need no session");
    }

    #[test]
    fn a_chosen_token_opens_the_ui_and_is_never_printed() {
        let mut s = Shared::new("c.toml".into(), "127.0.0.1:7781".parse().unwrap(), vec![], None);
        assert!(
            super::super::address(&s, "x").contains(&s.token),
            "a new token is printed"
        );
        s.token = "chosen-".repeat(6);
        s.token_chosen = true;
        assert!(!super::super::address(&s, "x").contains(&s.token));
        let s = Arc::new(s);
        let app = router(s.clone());
        let r = call(app.clone(), get("/runs", "127.0.0.1:7781", None));
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        let page = body(r);
        assert!(page.contains("--ui-token") && !page.contains(&s.token), "{page}");
        let r = call(app, get(&format!("/runs?token={}", s.token), "127.0.0.1:7781", None));
        assert_eq!(r.status(), StatusCode::SEE_OTHER);
    }

    fn body(r: Response) -> String {
        let bytes = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(axum::body::to_bytes(r.into_body(), usize::MAX))
            .unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    fn without_a_config() -> (Arc<Shared>, Router) {
        let path = tempfile::tempdir().unwrap().keep().join("qloudpulse-collect.toml");
        let s = Arc::new(Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], None));
        (s.clone(), router(s))
    }

    fn page(s: &Shared, app: &Router, uri: &str) -> String {
        let r = call(app.clone(), get(uri, "127.0.0.1:7781", Some(&s.token)));
        assert_eq!(r.status(), StatusCode::OK, "{uri}");
        body(r)
    }

    /// Posts `fields` as a page of this UI does.
    fn post_form(s: &Shared, app: &Router, uri: &str, fields: &[(&str, &str)]) -> Response {
        let base = super::super::setup_form::base_of(&s.config_path);
        let mut all = vec![("csrf", s.csrf.as_str()), ("base", base.as_str())];
        all.extend(fields);
        let encoded = |v: &str| -> String { v.bytes().map(|b| format!("%{b:02X}")).collect() };
        let form: Vec<String> = all.iter().map(|(k, v)| format!("{k}={}", encoded(v))).collect();
        let req = axum::http::Request::post(uri)
            .header("host", "127.0.0.1:7781")
            .header("origin", "http://127.0.0.1:7781")
            .header("cookie", format!("{COOKIE}={}", s.token))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form.join("&")))
            .unwrap();
        call(app.clone(), req)
    }

    fn saved(s: &Shared) -> super::super::setup_form::Saved {
        use super::super::state::{Saving, lock};
        for _ in 0..500 {
            if let Saving::Done { saved, .. } = &*lock(&s.saving) {
                return saved.clone();
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the save does not end");
    }

    const A: &str = "111122223333";
    const B: &str = "444455556666";
    const C: &str = "123456789012";

    fn organization() -> (Arc<Shared>, Router) {
        let (s, app) = app();
        let text = format!(
            "source_id = \"main\"\noutput_dir = \"out\"\n[organization]\nrole_arn = \
             \"arn:aws:iam::{A}:role/qloudpulse-collect\"\nmember_role = \"reader\"\n[[accounts]]\nid = \
             \"{B}\"\nrole_arn = \"arn:aws:iam::{B}:role/audit\"\n[cur]\naccount = \"{A}\"\n"
        );
        std::fs::write(&s.config_path, text).unwrap();
        let (config, _) = crate::config::Config::load(&s.config_path).unwrap();
        std::fs::create_dir_all(&config.output_dir).unwrap();
        let seen = |id: &str, role: &str, state: &str, missing: &[&str]| {
            serde_json::json!({"role": format!("arn:aws:iam::{id}:role/{role}"), "state": state,
                "checked_at": "2026-12-16T08:00:00Z", "read_at": "2026-12-16T07:05:00Z", "missing": missing})
        };
        let roles = serde_json::json!({"management": A, "members": [A, B, C], "names": {B: "dev", C: "prod <1>"},
            "accounts": {A: seen(A, "reader", "works", &[]), B: seen(B, "audit", "works", &["kms:ListKeys"]),
                C: seen(C, "reader", "refused", &[])}});
        std::fs::write(config.output_dir.join(".roles.json"), roles.to_string()).unwrap();
        (s, app)
    }

    #[test]
    fn without_a_config_the_ui_opens_on_the_setup_and_writes_one() {
        let (s, app) = without_a_config();
        for path in ["/", "/analyze", "/rules", "/bundles", "/runs"] {
            let r = call(app.clone(), get(path, "127.0.0.1:7781", Some(&s.token)));
            assert_eq!(r.status(), StatusCode::SEE_OTHER, "{path}");
            assert_eq!(r.headers()[header::LOCATION], "/accounts", "{path}");
        }
        assert!(page(&s, &app, "/accounts").contains("Who reads your AWS accounts?"));
        for step in 1..=6 {
            page(&s, &app, &format!("/accounts/setup?step={step}"));
        }
        let answers = [
            ("scope", "list"),
            ("accounts", "444455556666"),
            ("role", "ours"),
            ("step", "2"),
        ];
        let wrong = [("scope", "org"), ("management", "12"), ("step", "2"), ("go", "3")];
        let again = body(post_form(&s, &app, "/accounts/setup", &wrong));
        assert!(again.contains("Enter the management account id."), "{again}");
        assert!(again.contains(r#"value="12""#), "what was typed is kept");
        let mut next = answers.to_vec();
        next.push(("go", "3"));
        assert!(body(post_form(&s, &app, "/accounts/setup", &next)).contains("Where is the bill?"));
        assert!(!s.config_path.exists(), "nothing is written before the save");

        let mut save = answers.to_vec();
        save.extend([("go", "save"), ("account_ids", "pseudonymize")]);
        let r = post_form(&s, &app, "/accounts/setup", &save);
        assert_eq!(r.headers()[header::LOCATION], "/accounts/setup?step=6");
        assert!(saved(&s).wrote);
        let (config, _) = crate::config::Config::load(&s.config_path).unwrap();
        assert_eq!(config.accounts[0].id, B);
        assert!(config.key_file.exists() && config.deliver.qloudpulse.is_none());
        assert!(page(&s, &app, "/accounts/setup?step=6").contains("Roles checked"));
        let list = page(&s, &app, "/accounts");
        assert!(list.contains("1 account. 1 not checked yet."), "{list}");
    }

    #[test]
    fn the_list_says_what_each_role_needs_first() {
        let (s, app) = organization();
        let list = page(&s, &app, "/accounts");
        assert!(list.contains("3 accounts. 2 roles need a change."), "{list}");
        let at = |text: &str| list.find(text).unwrap_or_else(|| panic!("no {text}: {list}"));
        assert!(
            at("<b>dev</b>") < at(&format!("<b>{A}</b>")),
            "those that need a change are first"
        );
        for text in [
            "1 read missing",
            "Add kms:ListKeys to the role",
            "used",
            "2026-12-16 07:05 UTC",
            "Works",
        ] {
            at(text);
        }
        assert!(!list.contains("prod <1>"), "a name from AWS is text, never markup");
        let bad = page(&s, &app, "/accounts?show=bad&q=DEV");
        assert!(bad.contains("<b>dev</b>") && !bad.contains(&format!("<b>{A}</b>")));

        // The role is another now: what was seen of the old one says nothing of it.
        let text = std::fs::read_to_string(&s.config_path).unwrap();
        std::fs::write(&s.config_path, text.replace("role/audit", "role/other")).unwrap();
        assert!(page(&s, &app, "/accounts").contains("Not checked yet"));
    }

    #[test]
    fn the_list_shows_what_exclude_leaves_out_as_not_read() {
        let (s, app) = organization();
        assert!(!page(&s, &app, "/accounts").contains("Not read"), "nothing is left out");
        // B has a role of its own, so it is read all the same. C, whose role AWS refused, is left out.
        let text = std::fs::read_to_string(&s.config_path).unwrap();
        let excluded = format!("exclude = [\"{B}\", \"{C}\"]\nmember_role");
        std::fs::write(&s.config_path, text.replace("member_role", &excluded)).unwrap();
        let list = page(&s, &app, "/accounts");
        assert!(
            list.contains("2 accounts read, 1 not read. 1 role needs a change."),
            "{list}"
        );
        for filter in [
            r#"show=all">All 3<"#,
            r#"show=bad">Needs a change 1<"#,
            r#"show=other">Other role 1<"#,
            r#"show=excluded">Not read 1<"#,
        ] {
            assert!(list.contains(filter), "{filter}: {list}");
        }
        let at = |text: &str| list.find(text).unwrap_or_else(|| panic!("no {text}: {list}"));
        assert!(
            at(&format!("<b>{A}</b>")) < at(&format!("<small>{C}</small>")),
            "it is last"
        );
        assert!(at(&format!("<small>{C}</small>")) < at("Left out by exclude in the config file."));
        #[cfg(feature = "upload")]
        {
            let text = std::fs::read_to_string(&s.config_path).unwrap();
            let synced = format!("{text}\n[deliver.qloudpulse]\nendpoint = \"https://api.example.test\"\n");
            std::fs::write(&s.config_path, synced).unwrap();
            assert!(page(&s, &app, "/accounts").contains("exclude in the config file, which the web can change too."));
            std::fs::write(&s.config_path, text).unwrap();
        }
        assert!(
            !list.contains("Can't be used"),
            "what was seen of its role is not its status"
        );
        let change = |id: &str| format!("change=account%3A{id}");
        assert!(
            list.contains(&change(B)) && !list.contains(&change(C)),
            "it has no role to change"
        );
        assert!(!page(&s, &app, &format!("/accounts?{}", change(C))).contains("New role for"));

        let only = page(&s, &app, "/accounts?show=excluded");
        assert!(only.contains(C) && !only.contains("<b>dev</b>") && !only.contains(&format!("<b>{A}</b>")));
        for other in ["bad", "other"] {
            let shown = page(&s, &app, &format!("/accounts?show={other}"));
            assert!(shown.contains("<b>dev</b>") && !shown.contains(C), "{other}: {shown}");
        }

        // An id the organization's listing does not have: an account that was closed, or a typo.
        let (config, _) = crate::config::Config::load(&s.config_path).unwrap();
        let kept = config.output_dir.join(".roles.json");
        let roles = std::fs::read_to_string(&kept).unwrap();
        let without = format!(r#""members":["{A}","{B}"]"#);
        std::fs::write(
            &kept,
            roles.replace(&format!(r#""members":["{A}","{B}","{C}"]"#), &without),
        )
        .unwrap();
        let list = page(&s, &app, "/accounts");
        assert!(
            list.contains("the organization lists no active account with this id"),
            "{list}"
        );

        // Before the organization is listed, the config's ids are shown without a name.
        std::fs::remove_file(&kept).unwrap();
        let list = page(&s, &app, "/accounts");
        assert!(list.contains("2 accounts read, 1 not read."), "{list}");
        assert!(list.contains(&format!("<b>{C}</b>")) && list.contains("Left out by exclude"));
        assert!(list.contains("once its hub role has listed them"));
    }

    #[test]
    fn an_excluded_account_the_organization_lists_can_be_read_from_the_list() {
        use super::super::state::{Saving, lock};
        let (s, app) = organization();
        let text = std::fs::read_to_string(&s.config_path).unwrap();
        let excluded = format!("exclude = [\"{C}\"] # not ours\nmember_role");
        let text = text.replace("member_role", &excluded);
        std::fs::write(&s.config_path, &text).unwrap();
        let key = format!("read:{C}");
        let open = format!("/accounts?change=read%3A{C}");
        let nothing_began = |why: &str| {
            assert!(matches!(*lock(&s.saving), Saving::No), "{why}");
            assert_eq!(std::fs::read_to_string(&s.config_path).unwrap(), text, "{why}");
        };

        // The row has the action, and no longer sends the person to the file.
        let list = page(&s, &app, "/accounts");
        assert!(list.contains(&format!("{open}#read:{C}")), "{list}");
        assert!(list.contains(">Read account</a>") && list.contains("aria-label=\"Read account prod"));
        assert!(!list.contains("Remove its id there"), "{list}");
        // It opens the form: the default role, named, or a role of its own.
        let form = page(&s, &app, &open);
        for part in [
            "Role to read prod",
            "Leave it empty for the default role, reader.",
            ">Check and read</button>",
            &format!("name=\"key\" value=\"{key}\""),
        ] {
            assert!(form.contains(part), "{part}: {form}");
        }
        assert!(!form.contains("Check and change"));
        // A role that cannot be one is said in the form, and nothing is tried.
        for (role, why) in [
            ("a b", "A role name has letters"),
            ("arn:aws:iam::111122223333:role/x", "not in account"),
        ] {
            let fields = [("key", key.as_str()), ("role", role), ("go", "change")];
            let again = body(post_form(&s, &app, "/accounts/role", &fields));
            assert!(
                again.contains(why) && again.contains("Check and read"),
                "{role}: {again}"
            );
            nothing_began(role);
        }

        // No action where it cannot be done: an id the organization does not list, no listing yet, and a config
        // that cannot be written. A request for it all the same changes nothing.
        let (config, _) = crate::config::Config::load(&s.config_path).unwrap();
        let kept = config.output_dir.join(".roles.json");
        let roles = std::fs::read_to_string(&kept).unwrap();
        let unlisted = roles.replace(&format!(r#","{C}"]"#), "]");
        assert_ne!(unlisted, roles);
        let no_action = |why: &str| {
            let list = page(&s, &app, "/accounts");
            assert!(
                list.contains("Not read 1") && !list.contains("Read account"),
                "{why}: {list}"
            );
            assert!(!page(&s, &app, &open).contains("Check and read"), "{why}");
            let fields = [("key", key.as_str()), ("role", ""), ("go", "change")];
            let r = post_form(&s, &app, "/accounts/role", &fields);
            assert_eq!(r.headers()[header::LOCATION], "/accounts", "{why}");
            nothing_began(why);
            list
        };
        std::fs::write(&kept, unlisted).unwrap();
        no_action("not listed");
        std::fs::remove_file(&kept).unwrap();
        no_action("no listing yet");
        std::fs::write(&kept, roles).unwrap();
        s.config_read_only();
        assert!(no_action("read-only").contains("Remove its id there to read it."));
    }

    #[test]
    fn a_role_that_cannot_be_one_changes_nothing() {
        let (s, app) = organization();
        let before = std::fs::read(&s.config_path).unwrap();
        let key = format!("account:{B}");
        assert!(page(&s, &app, &format!("/accounts?change=account%3A{B}")).contains("New role for dev"));
        for (role, why) in [
            ("a b", "A role name has letters"),
            ("arn:aws:iam::123456789012:role/x", "not in account"),
        ] {
            let fields = [("key", key.as_str()), ("role", role), ("go", "change")];
            let again = body(post_form(&s, &app, "/accounts/role", &fields));
            assert!(again.contains(why) && again.contains(role), "{again}");
        }
        let there = format!("arn:aws:iam::{B}:role/lister");
        assert!(page(&s, &app, "/accounts?change=listingRole").contains("New role to list the accounts"));
        let fields = [("key", "listingRole"), ("role", there.as_str()), ("go", "change")];
        assert!(body(post_form(&s, &app, "/accounts/role", &fields)).contains("not in account"));
        let r = post_form(
            &s,
            &app,
            "/accounts/role",
            &[("key", "managementAccount"), ("role", "x")],
        );
        assert_eq!(r.status(), StatusCode::SEE_OTHER, "only a role is changed here");
        assert_eq!(std::fs::read(&s.config_path).unwrap(), before);
    }

    #[test]
    fn a_pasted_role_is_compared_and_kept_nowhere() {
        let (s, app) = organization();
        let before = std::fs::read(&s.config_path).unwrap();
        let pasted = serde_json::json!({"Role": {"Arn": format!("arn:aws:iam::{B}:role/audit"),
            "AssumeRolePolicyDocument": {"Statement": [{"Effect": "Allow", "Action": "sts:AssumeRole",
                "Principal": {"AWS": format!("arn:aws:iam::{C}:role/ci")}}]}}})
        .to_string();
        let runner = format!("arn:aws:iam::{A}:role/collect-runner");
        let key = format!("account:{B}");
        let fields = [
            ("key", key.as_str()),
            ("pasted", &pasted),
            ("runner", &runner),
            ("go", "paste"),
        ];
        let report = body(post_form(&s, &app, "/accounts/role", &fields));
        assert!(
            report.contains("changes needed") && report.contains("collect-runner"),
            "{report}"
        );
        assert!(report.contains("role/ci"), "statements for others stay");
        // Ours in a member account: the role that lists assumes it, so the collector is not what it has to trust.
        let ours = pasted.replace("role/audit", "role/qloudpulse-collect");
        let fields = [
            ("step", "4"),
            ("scope", "org"),
            ("role", "ours"),
            ("management", A),
            ("pasted", &ours),
            ("runner", &runner),
            ("go", "paste"),
        ];
        let report = body(post_form(&s, &app, "/accounts/setup", &fields));
        assert!(
            report.contains("Let the role trust the role that lists the accounts"),
            "{report}"
        );
        let (_, report) = report.split_once("needed</h3>").expect("a report");
        assert!(!report.contains("organizations:ListAccounts"), "{report}");
        let fields = [("step", "4"), ("pasted", "hello"), ("runner", &runner), ("go", "paste")];
        let report = body(post_form(&s, &app, "/accounts/setup", &fields));
        assert!(report.contains(r#"role="alert""#), "{report}");
        assert_eq!(std::fs::read(&s.config_path).unwrap(), before);
        assert!(!page(&s, &app, "/accounts?change=memberRole").contains("role/ci"));
    }

    #[test]
    fn every_help_button_opens_a_text_that_is_there() {
        let (s, app) = organization();
        let mut seen = std::collections::BTreeSet::new();
        for step in 1..=6 {
            let page = page(&s, &app, &format!("/accounts/setup?step={step}"));
            for button in page.split("<button").skip(1).filter(|b| b.contains(r#"class="help""#)) {
                let tag = button.split('>').next().unwrap();
                assert!(
                    tag.contains(r#"type="button""#) && tag.contains(r#"aria-expanded="false""#),
                    "{tag}"
                );
                let id = tag
                    .split(r#"aria-controls=""#)
                    .nth(1)
                    .and_then(|r| r.split('"').next())
                    .unwrap();
                assert_eq!(
                    page.matches(&format!(r#"id="{id}" hidden"#)).count(),
                    1,
                    "step {step}: {id}"
                );
                seen.insert(id.to_string());
            }
        }
        let want = [
            "database",
            "default-role",
            "ids",
            "listing",
            "management",
            "others",
            "payer",
            "runner",
            "table",
            "who",
        ];
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), want.map(|w| format!("help-{w}")));
    }

    #[test]
    fn what_changes_the_setup_needs_the_pages_token_and_origin() {
        let (s, app) = organization();
        let before = std::fs::read(&s.config_path).unwrap();
        let send = |uri: &str, host: &str, origin: &str, cookie: &str, csrf: &str| {
            let form = format!("csrf={csrf}&key=account%3A{B}&go=save&role=x&scope=list&accounts={B}");
            let req = axum::http::Request::post(uri)
                .header("host", host)
                .header("origin", origin)
                .header("cookie", format!("{COOKIE}={cookie}"))
                .header("content-type", "application/x-www-form-urlencoded")
                .body(Body::from(form))
                .unwrap();
            call(app.clone(), req).status()
        };
        let (host, here) = ("127.0.0.1:7781", "http://127.0.0.1:7781");
        for uri in ["/accounts/role", "/accounts/setup", "/accounts/check"] {
            assert_eq!(send(uri, host, here, &s.token, "wrong"), StatusCode::FORBIDDEN, "{uri}");
            assert_eq!(
                send(uri, host, "http://evil.example", &s.token, &s.csrf),
                StatusCode::FORBIDDEN
            );
            assert_eq!(send(uri, host, here, "wrong", &s.csrf), StatusCode::UNAUTHORIZED);
            let rebound = send(uri, "evil.example:7781", here, &s.token, &s.csrf);
            assert_eq!(rebound, StatusCode::MISDIRECTED_REQUEST);
        }
        use super::super::state::{Checked, Saving, lock};
        assert!(matches!(*lock(&s.saving), Saving::No) && matches!(*lock(&s.check), Checked::No));
        assert_eq!(std::fs::read(&s.config_path).unwrap(), before);
    }

    /// Every `<a ...>` of a page that leaves this server.
    fn outside_links(page: &str) -> Vec<&str> {
        page.split("<a ")
            .skip(1)
            .map(|a| a.split('>').next().unwrap_or(""))
            .filter(|a| a.contains("href=\"http"))
            .collect()
    }

    #[cfg(feature = "upload")]
    #[test]
    fn links_to_qloudpulse_carry_nothing_of_this_page() {
        let (s, app) = app();
        for path in ["/accounts", "/analyze", "/rules", "/bundles", "/runs"] {
            let page = body(call(app.clone(), get(path, "127.0.0.1:7781", Some(&s.token))));
            let links = outside_links(&page);
            // The header's two come first: the app and its collectors page. A page may add its own after them,
            // as /bundles does with Offline collection.
            assert!(links.len() >= 2, "{path}: the app and its collectors page: {links:?}");
            assert!(links[0].contains(r#"href="https://app.qloudpulse.com""#), "{links:?}");
            assert!(
                links[1].contains(r#"href="https://app.qloudpulse.com/account/aws""#),
                "{links:?}"
            );
            for link in links {
                // The UI's first address carries the session token: no Referer may ever reach qloudpulse, and the
                // page it opens gets no handle on this one.
                let rel = link
                    .split(r#"rel=""#)
                    .nth(1)
                    .and_then(|r| r.split('"').next())
                    .unwrap_or("");
                let rel: Vec<&str> = rel.split_whitespace().collect();
                assert!(rel.contains(&"noreferrer") && rel.contains(&"noopener"), "{link}");
                assert!(link.contains(r#"target="_blank""#), "{link}");
            }
            assert!(!page.contains(&s.token), "the token is in no page");
        }
        let r = call(app, get("/runs", "127.0.0.1:7781", Some(&s.token)));
        assert_eq!(r.headers()[header::REFERRER_POLICY], "same-origin");
    }

    #[cfg(feature = "upload")]
    #[test]
    fn the_app_comes_from_the_config() {
        let (s, app) = app();
        let starter = crate::config::starter();
        let own = starter.replacen("source_id", "app_url = \"https://qp.example.com\"\nsource_id", 1);
        std::fs::write(&s.config_path, own).unwrap();
        let page = body(call(app.clone(), get("/runs", "127.0.0.1:7781", Some(&s.token))));
        let links = outside_links(&page);
        assert!(links[0].contains(r#"href="https://qp.example.com""#), "{links:?}");
        assert!(
            links[1].contains(r#"href="https://qp.example.com/account/aws""#),
            "{links:?}"
        );
        let none = starter.replacen("source_id", "app_url = \"\"\nsource_id", 1);
        std::fs::write(&s.config_path, none).unwrap();
        let page = body(call(app, get("/runs", "127.0.0.1:7781", Some(&s.token))));
        assert!(outside_links(&page).is_empty(), "{page}");
    }

    #[cfg(not(feature = "upload"))]
    #[test]
    fn a_build_without_the_upload_links_nowhere() {
        let (s, app) = app();
        for path in ["/accounts", "/analyze", "/rules", "/bundles", "/runs"] {
            let page = body(call(app.clone(), get(path, "127.0.0.1:7781", Some(&s.token))));
            assert!(outside_links(&page).is_empty(), "{path}: {page}");
        }
    }

    fn at(s: &str) -> jiff::Timestamp {
        s.parse().unwrap()
    }

    fn under_run() -> (Arc<Shared>, Router) {
        use super::super::state::RunLog;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.keep().join("c.toml");
        std::fs::write(&path, crate::config::starter()).unwrap();
        let run = RunLog {
            every_hours: 1,
            since: at("2026-11-26T17:27:00Z"),
            next: None,
            cycles: Default::default(),
        };
        let s = Arc::new(Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], Some(run)));
        (s.clone(), router(s))
    }

    #[test]
    fn the_checklist_says_from_when_the_bill_is_read() {
        let (s, app) = under_run();
        let config = format!(
            "source_id = \"main\"\n[[accounts]]\nid = \"{A}\"\nrole_arn = \"arn:aws:iam::{A}:role/reader\"\n\
             [cur]\naccount = \"{A}\"\n[run]\ndaily_hour = 20\n"
        );
        std::fs::write(&s.config_path, config).unwrap();
        let says = |text: &str| {
            let p = page(&s, &app, "/accounts/setup?step=6");
            assert!(p.contains(text), "{p}");
        };
        says("Read by the first run from 20:00 UTC on.");
        // `run --every 6h --ui`: none starts after 18:00.
        super::super::state::lock(s.run.as_ref().unwrap()).every_hours = 6;
        says("Read by the first run from 18:00 UTC on.");
    }

    #[test]
    fn the_status_strip_says_where_a_cycle_is_and_how_the_last_went() {
        use super::super::state::{Cycle, lock};
        use crate::run::Phase;
        let (s, app) = under_run();
        let strip = |path: &str| body(call(app.clone(), get(path, "127.0.0.1:7781", Some(&s.token))));
        let run = s.run.as_ref().unwrap();
        lock(run).cycles.push_front(Cycle {
            started: at("2026-11-26T17:27:00Z"),
            phase: Phase::Collecting {
                part: "inventory",
                account: 2,
                accounts: 2,
                region: 3,
                regions: 4,
                region_name: "eu-north-1".into(),
                records: 1284,
            },
            finished: None,
            bundle: None,
            already_collected: false,
            error: None,
            pending: vec![],
            no_role: String::new(),
            missing: Default::default(),
        });
        let running = strip("/status");
        assert!(
            running.starts_with(r#"<div id="status" class="status running""#),
            "{running}"
        );
        assert!(running.contains("<b>Cycle running</b>"), "{running}");
        assert!(
            running.contains("collecting inventory: account 2 of 2, region 3 of 4 (eu-north-1), 1284 records so far"),
            "{running}"
        );
        // 4 regions done of the first account, 2 of the second, of two passes over 2 x 4.
        assert!(running.contains(r#"<progress max="16" value="6">"#), "{running}");
        assert!(
            running.contains(r#"<time datetime="2026-11-26T17:27:00Z" data-local data-elapsed>17:27 UTC</time>"#),
            "{running}"
        );
        // The same strip is part of every page.
        for path in ["/accounts", "/analyze", "/rules", "/bundles", "/runs"] {
            assert!(strip(path).contains("account 2 of 2, region 3 of 4"), "{path}");
        }
        assert!(
            strip("/runs").contains("account 2 of 2, region 3 of 4"),
            "the cycle's row says it too"
        );

        {
            let mut log = lock(run);
            let c = log.cycles.front_mut().unwrap();
            c.finished = Some(at("2026-11-26T17:28:10Z"));
            c.bundle = Some("qloudpulse-main-20261126T1600Z.tgz".into());
            log.next = Some(at("2026-11-26T18:05:00Z"));
        }
        let waiting = strip("/status");
        assert!(
            waiting.starts_with(r#"<div id="status" class="status waiting""#),
            "{waiting}"
        );
        assert!(
            waiting.contains(
                r#"next run <time datetime="2026-11-26T18:05:00Z" data-local data-countdown>18:05 UTC</time>"#
            ),
            "{waiting}"
        );
        assert!(waiting.contains(r#"last cycle <b class="ok">ok</b>"#), "{waiting}");
        assert!(waiting.contains("qloudpulse-main-20261126T1600Z.tgz"), "{waiting}");
        assert_ne!(
            running.split("data-rev=").nth(1).and_then(|r| r.split('"').nth(1)),
            waiting.split("data-rev=").nth(1).and_then(|r| r.split('"').nth(1)),
            "the pages that list cycles load again when one ends"
        );

        lock(run).cycles.push_front(Cycle {
            started: at("2026-11-26T18:05:00Z"),
            phase: Phase::Delivering,
            finished: Some(at("2026-11-26T18:05:01Z")),
            bundle: None,
            already_collected: false,
            error: Some("no account could be read".into()),
            pending: vec![],
            no_role: String::new(),
            missing: Default::default(),
        });
        let failed = strip("/status");
        assert!(failed.contains(r#"last cycle <b class="bad">failed</b>"#), "{failed}");
        assert!(failed.contains("no account could be read"), "{failed}");
    }

    #[test]
    fn a_cycle_without_the_management_account_or_the_bill_is_red() {
        use super::super::state::{Cycle, lock};
        use crate::run::{Bill, Missing, Phase};
        let (s, app) = under_run();
        let page = |path: &str| body(call(app.clone(), get(path, "127.0.0.1:7781", Some(&s.token))));
        let run = s.run.as_ref().unwrap();
        let cycle = |started: &str, missing: Missing| Cycle {
            started: at(started),
            phase: Phase::Delivering,
            finished: Some(at(started)),
            bundle: Some("qloudpulse-main-20261126T2300Z.tgz".into()),
            already_collected: false,
            error: None,
            pending: vec![],
            no_role: String::new(),
            missing,
        };
        lock(run).cycles.push_front(cycle(
            "2026-11-27T00:05:00Z",
            Missing {
                accounts: vec!["the management account 111122223333: no role".into()],
                bill: Bill::Missing("the bill of 111122223333: refused".into()),
            },
        ));
        let p = page("/status");
        assert!(p.contains(r#"last cycle <b class="bad">incomplete</b>"#), "{p}");
        assert!(
            p.contains("packed without the management account 111122223333: no role; the bill of"),
            "{p}"
        );
        assert!(!p.contains("the bill was not read at"), "said once: {p}");
        let p = page("/runs");
        assert!(p.contains(r#"<span class="st bad">incomplete</span>"#), "{p}");
        assert!(
            p.contains(r#"<td class="small bad">packed without the management account"#),
            "{p}"
        );

        // The hour after reads no bill: its cycle is fine, and the strip still says that the bill is missing.
        lock(run)
            .cycles
            .push_front(cycle("2026-11-27T01:05:00Z", Missing::default()));
        let p = page("/status");
        assert!(p.contains(r#"last cycle <b class="ok">ok</b>"#), "{p}");
        assert!(
            p.contains(r#"<b class="bad">the bill was not read at 00:05 UTC</b>"#),
            "{p}"
        );

        // Until a daily run reads it.
        lock(run).cycles.push_front(cycle(
            "2026-11-28T00:05:00Z",
            Missing {
                accounts: vec![],
                bill: Bill::Read,
            },
        ));
        assert!(!page("/status").contains("the bill was not read"));
    }

    #[test]
    fn the_status_strip_says_in_red_that_the_first_bundle_is_not_approved_yet() {
        use super::super::state::{Cycle, lock};
        use crate::run::Phase;
        let (s, app) = under_run();
        let out = s.config_path.parent().unwrap().join("bundles");
        std::fs::create_dir_all(&out).unwrap();
        let config = crate::config::starter().replacen(
            "source_id",
            &format!("output_dir = {:?}\nsource_id", out.display().to_string()),
            1,
        ) + "\n[deliver.qloudpulse]\nendpoint = \"https://api.qp.example.com\"\nhold_first = true\n";
        std::fs::write(&s.config_path, config).unwrap();
        let name = "qloudpulse-main-20261126T1600Z.tgz";
        std::fs::write(out.join(name), b"packed").unwrap();
        lock(s.run.as_ref().unwrap()).cycles.push_front(Cycle {
            started: at("2026-11-26T17:27:00Z"),
            phase: Phase::Delivering,
            finished: Some(at("2026-11-26T17:28:10Z")),
            bundle: Some(name.into()),
            already_collected: false,
            error: None,
            pending: vec![format!("{name}: qloudpulse")],
            no_role: String::new(),
            missing: Default::default(),
        });
        let status = || body(call(app.clone(), get("/status", "127.0.0.1:7781", Some(&s.token))));
        let p = status();
        assert!(p.contains(r#"<b class="bad">first bundle not approved yet</b>"#), "{p}");
        assert!(p.contains(r#"<b class="bad">held for approval</b>"#), "{p}");
        assert!(p.contains(r#"<a class="btn go" href="/bundles">"#), "{p}");

        crate::deliver::approve(&crate::config::Config::load(&s.config_path).unwrap().0).unwrap();
        let p = status();
        assert!(!p.contains("not approved yet"), "{p}");
        assert!(p.contains(r#"<b class="warn">delivery pending</b>"#), "{p}");
        assert!(!p.contains("btn go"), "nothing to approve: {p}");

        // Sent, and qloudpulse has an admin confirm it: the strip links to the page where that is done.
        let waiting = out.join(".waiting-for-admin.json");
        std::fs::write(&waiting, format!(r#"{{"{name}":"https://app.qp.example.com/s/r1"}}"#)).unwrap();
        let p = status();
        assert!(p.contains(r#"<b class="warn">waiting for approval</b>"#), "{p}");
        assert!(
            p.contains(r#"<a class="btn go" href="https://app.qp.example.com/s/r1" target="_blank""#),
            "{p}"
        );
        // A bundle that is gone waits for nobody.
        std::fs::remove_file(out.join(name)).unwrap();
        assert!(!status().contains("btn go"));
    }

    #[test]
    fn a_cycles_bundle_links_while_it_is_there_and_reads_delivered_once_deleted() {
        use super::super::state::{Cycle, lock};
        use crate::run::Phase;
        let (s, app) = under_run();
        let out = s.config_path.parent().unwrap().join("bundles");
        std::fs::create_dir_all(&out).unwrap();
        let config = crate::config::starter().replacen(
            "source_id",
            &format!("output_dir = {:?}\nsource_id", out.display().to_string()),
            1,
        ) + "\n[deliver.qloudpulse]\nendpoint = \"https://api.qp.example.com\"\n";
        std::fs::write(&s.config_path, config).unwrap();
        let name = "qloudpulse-main-20261126T1600Z.tgz";
        lock(s.run.as_ref().unwrap()).cycles.push_front(Cycle {
            started: at("2026-11-26T17:27:00Z"),
            phase: Phase::Delivering,
            finished: Some(at("2026-11-26T17:28:10Z")),
            bundle: Some(name.into()),
            already_collected: false,
            error: None,
            pending: vec![],
            no_role: String::new(),
            missing: Default::default(),
        });
        let page = |path: &str| body(call(app.clone(), get(path, "127.0.0.1:7781", Some(&s.token))));
        let link = format!(r#"href="/bundles/{name}""#);

        std::fs::write(out.join(name), b"packed").unwrap();
        for path in ["/status", "/runs"] {
            let p = page(path);
            assert!(p.contains(&link), "{path}: {p}");
            assert!(!p.contains("delivered, deleted"), "{path}: {p}");
        }

        // Delivered everywhere, and deleted (`delete_delivered`): the name stays, without a link to a missing page.
        std::fs::remove_file(out.join(name)).unwrap();
        for path in ["/status", "/runs"] {
            let p = page(path);
            assert!(!p.contains(&link), "{path}: {p}");
            assert!(p.contains(name), "{path}: {p}");
            assert!(p.contains("delivered, deleted"), "{path}: {p}");
            assert_eq!(
                p.contains(r#"href="https://api.qp.example.com/account/aws#aws-offline""#),
                cfg!(feature = "upload"),
                "{path}: qloudpulse has it, so its page follows it: {p}"
            );
            assert_eq!(
                p.contains(r#"title="Offline collection on qloudpulse">qloudpulse ↗</a>"#),
                cfg!(feature = "upload"),
                "{path}: {p}"
            );
        }
        let gone = page(&format!("/bundles/{name}"));
        assert!(
            gone.contains("no bundle"),
            "the page the link would have led to: {gone}"
        );
    }

    #[test]
    fn access_is_checked_from_the_run_history() {
        use super::super::state::{Checked, lock};
        let (s, app) = under_run();
        let page = |path: &str| body(call(app.clone(), get(path, "127.0.0.1:7781", Some(&s.token))));
        let first = page("/runs");
        assert!(first.contains(r#"action="/check""#), "{first}");
        let post = axum::http::Request::post("/check")
            .header(header::HOST, "127.0.0.1:7781")
            .header(header::COOKIE, format!("{COOKIE}={}", s.token))
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from("csrf=wrong"))
            .unwrap();
        assert_eq!(call(app.clone(), post).status(), StatusCode::FORBIDDEN);
        assert!(matches!(*lock(&s.check), Checked::No), "nothing started");
        *lock(&s.check) = Checked::Running {
            since: at("2026-12-16T07:00:00Z"),
        };
        assert!(page("/runs").contains("Checking since"));
        *lock(&s.check) = Checked::Done {
            at: at("2026-12-16T07:00:02Z"),
            ok: false,
            text: "the bill's role <x> could not be assumed".into(),
        };
        let done = page("/runs");
        assert!(done.contains("role &#60;x&#62; could not be assumed"), "{done}");
    }

    #[test]
    fn a_check_does_not_wait_for_a_cycle() {
        use super::super::state::{Checked, lock};
        // No config there: the check ends without a call to AWS.
        let path = tempfile::tempdir().unwrap().keep().join("none.toml");
        let s = Arc::new(Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], None));
        let _cycle = lock(&s.collector);
        super::super::start_check(s.clone());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while matches!(*lock(&s.check), Checked::Running { .. }) {
            assert!(std::time::Instant::now() < until, "the check waits for the cycle");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(matches!(*lock(&s.check), Checked::Done { ok: false, .. }));
    }

    #[test]
    fn the_run_history_says_run_starts_with_a_cycle() {
        let (s, app) = under_run();
        let page = body(call(app, get("/runs", "127.0.0.1:7781", Some(&s.token))));
        assert!(page.contains("<code>run</code> starts with a cycle"), "{page}");
        assert!(!page.contains("starts at the next run time"));
    }

    #[test]
    fn the_status_strip_needs_the_session_and_says_ui_only_without_a_loop() {
        let (s, app) = app();
        let r = call(app.clone(), get("/status", "127.0.0.1:7781", None));
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        let strip = body(call(app, get("/status", "127.0.0.1:7781", Some(&s.token))));
        assert!(strip.contains("<b>UI only</b>"), "{strip}");
    }

    #[test]
    fn the_held_first_bundle_is_approved_from_bundles() {
        let dir = tempfile::tempdir().unwrap().keep();
        let path = dir.join("c.toml");
        let out = dir.join("out");
        std::fs::write(
            &path,
            format!(
                "source_id = \"main\"\noutput_dir = \"{}\"\n[deliver.qloudpulse]\nendpoint = \"http://127.0.0.1:9\"\nhold_first = true\n",
                out.display()
            ),
        )
        .unwrap();
        let s = Arc::new(Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], None));
        let app = router(s.clone());
        let page = body(call(app.clone(), get("/bundles", "127.0.0.1:7781", Some(&s.token))));
        assert!(page.contains("The first bundle waits for you"), "{page}");
        let post = |csrf: &str| {
            axum::http::Request::post("/bundles/approve")
                .header("host", "127.0.0.1:7781")
                .header("origin", "https://127.0.0.1:7781")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("{COOKIE}={}", s.token))
                .body(Body::from(format!("csrf={csrf}")))
                .unwrap()
        };
        assert_eq!(call(app.clone(), post("wrong")).status(), StatusCode::FORBIDDEN);
        assert_eq!(
            call(app.clone(), post(&s.csrf)).status(),
            StatusCode::BAD_REQUEST,
            "no bundle to look at yet"
        );
        assert!(!out.join(crate::deliver::APPROVED).exists());
        std::fs::create_dir_all(&out).unwrap();
        let bundles = || body(call(app.clone(), get("/bundles", "127.0.0.1:7781", Some(&s.token))));
        // Two hours: one packed with the config as it is, one before it was changed.
        let (config, bytes) = crate::config::Config::load(&s.config_path).unwrap();
        let pack = |hour: &str, bytes: &[u8]| {
            let now = at(hour);
            let snapshot = crate::snapshot::Snapshot {
                dir: out.join("raw"),
                meta: crate::snapshot::SnapshotMeta {
                    tool_version: "test".into(),
                    call_plan_version: "test".into(),
                    window: crate::window::Window::last_full_hour(now),
                    collected_at: now,
                    outcome: Default::default(),
                },
                records: vec![],
            };
            let pseudonyms = crate::pseudonym::Pseudonymizer::new(vec![3; 32], false);
            crate::bundle::pack(&config, bytes, &pseudonyms, snapshot, false).unwrap();
        };
        pack("2026-11-21T03:05:00Z", &bytes);
        assert!(!bundles().contains("Before you approve"), "nothing to warn of");
        pack("2026-11-21T02:05:00Z", b"another config");
        let page = bundles();
        assert!(
            page.contains("1 of 2 waiting bundle(s) were packed with an earlier config"),
            "{page}"
        );
        assert!(
            page.contains(r#"<li><a href="/bundles/qloudpulse-main-20261121T0100Z.tgz">"#)
                && !page.contains(r#"<li><a href="/bundles/qloudpulse-main-20261121T0200Z.tgz">"#),
            "{page}"
        );
        std::fs::write(out.join("qloudpulse-main-20261121T0300Z.tgz"), b"x").unwrap();
        assert!(bundles().contains("1 of 3 waiting bundle(s) cannot be opened here"));
        // One qloudpulse has already is not sent again, so it is not warned of.
        let sent = out.join(".delivered.json");
        std::fs::write(&sent, r#"{"qloudpulse-main-20261121T0100Z.tgz":["qloudpulse"]}"#).unwrap();
        assert!(!bundles().contains("earlier config,"));
        std::fs::remove_file(sent).unwrap();

        assert_eq!(call(app.clone(), post(&s.csrf)).status(), StatusCode::SEE_OTHER);
        assert!(out.join(crate::deliver::APPROVED).exists());
        let page = body(call(app, get("/bundles", "127.0.0.1:7781", Some(&s.token))));
        assert!(!page.contains("The first bundle waits for you"), "{page}");
    }

    #[test]
    fn through_port_forward_on_another_port() {
        let (s, app) = app();
        let r = call(app, get("/runs", "localhost:8080", Some(&s.token)));
        assert_eq!(r.status(), StatusCode::OK, "kubectl port-forward 8080:7781");
    }

    #[test]
    fn a_read_only_config_is_offered_as_a_download() {
        let (s, app) = app();
        s.config_read_only();
        let r = call(app.clone(), get("/rules", "127.0.0.1:7781", Some(&s.token)));
        let page = body(r);
        assert!(page.contains("The config is read-only here"), "{page}");
        assert!(!page.contains("Save to config"));
        let r = call(
            app,
            axum::http::Request::post("/rules/download")
                .header("host", "127.0.0.1:7781")
                .header("origin", "https://127.0.0.1:7781")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("{COOKIE}={}", s.token))
                .body(Body::from(format!("csrf={}&default=deny&k0=Team&a0=drop", s.csrf)))
                .unwrap(),
        );
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(
            r.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"c.toml\""
        );
        let file = body(r);
        let config: crate::config::Config = toml::from_str(&file).unwrap();
        assert_eq!(config.tag_action("Team"), crate::config::TagAction::Drop);
        assert!(file.contains("# Names this client."), "the file keeps its comments");
    }

    #[test]
    fn a_newer_release_is_said_on_every_page_once_found() {
        let (s, app) = app();
        let text = |r: Response| {
            let bytes = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap()
                .block_on(axum::body::to_bytes(r.into_body(), usize::MAX))
                .unwrap();
            String::from_utf8(bytes.to_vec()).unwrap()
        };
        let before = text(call(app.clone(), get("/runs", "127.0.0.1:7781", Some(&s.token))));
        assert!(!before.contains("is out"), "{before}");
        *super::super::state::lock(&s.newer) =
            Some("qloudpulse-collect 9.9.9 is out (this is 0.1.0): `qloudpulse-collect update` installs it".into());
        let after = text(call(app, get("/runs", "127.0.0.1:7781", Some(&s.token))));
        assert!(
            after.contains(r#"<div class="note warn">qloudpulse-collect 9.9.9 is out (this is 0.1.0): "#),
            "{after}"
        );
    }

    #[cfg(feature = "upload")]
    #[test]
    fn a_bundle_qloudpulse_has_links_to_where_it_is_followed() {
        let dir = tempfile::tempdir().unwrap().keep();
        let path = dir.join("c.toml");
        let config = format!(
            "{}\n[deliver.qloudpulse]\nendpoint = \"https://api.qloudpulse.com\"\n\n[deliver.command]\nargv = [\"true\"]\n",
            crate::config::starter()
        );
        std::fs::write(&path, config).unwrap();
        let bundles = dir.join("bundles");
        std::fs::create_dir_all(&bundles).unwrap();
        for name in ["main-2026112702.tgz", "main-2026112703.tgz"] {
            std::fs::write(bundles.join(name), b"not read for the list").unwrap();
        }
        std::fs::write(
            bundles.join(".delivered.json"),
            r#"{"main-2026112702.tgz":["qloudpulse","command"],"main-2026112703.tgz":["command"]}"#,
        )
        .unwrap();
        let s = Arc::new(Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], None));
        let app = router(s.clone());
        let text = |r: Response| {
            let bytes = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap()
                .block_on(axum::body::to_bytes(r.into_body(), usize::MAX))
                .unwrap();
            String::from_utf8(bytes.to_vec()).unwrap()
        };
        let page = "https:&#x2f;&#x2f;app.qloudpulse.com&#x2f;account&#x2f;aws#aws-offline";
        let page = |html: &str| {
            html.replace(page, "PAGE")
                .replace("https://app.qloudpulse.com/account/aws#aws-offline", "PAGE")
        };
        for uri in ["/bundles", "/runs"] {
            let html = page(&text(call(app.clone(), get(uri, "127.0.0.1:7781", Some(&s.token)))));
            // The one bundle qloudpulse has links there; the one it lacks, and the command's, do not.
            assert_eq!(
                html.matches(r#"<a class="dv ok" href="PAGE" target="_blank" rel="noopener noreferrer""#)
                    .count(),
                1,
                "{uri}: {html}"
            );
            assert!(html.contains("qloudpulse ✓ ↗</a>"), "{uri}: {html}");
            assert!(html.contains(r#"<span class="dv bad">qloudpulse ✗"#), "{uri}: {html}");
        }
        // The bundle's own page says so too, for one that can be read.
        let now = at("2026-11-27T04:05:00Z");
        let snapshot = crate::snapshot::Snapshot {
            dir: dir.join("raw"),
            meta: crate::snapshot::SnapshotMeta {
                tool_version: "test".into(),
                call_plan_version: "test".into(),
                window: crate::window::Window::last_full_hour(now),
                collected_at: now,
                outcome: Default::default(),
            },
            records: vec![],
        };
        let config = crate::config::Config::load(&s.config_path).unwrap().0;
        let pseudonyms = crate::pseudonym::Pseudonymizer::new(vec![3; 32], false);
        let packed = crate::bundle::pack(&config, b"", &pseudonyms, snapshot, false).unwrap();
        let name = packed.file_name().unwrap().to_str().unwrap();
        std::fs::write(
            bundles.join(".delivered.json"),
            format!(r#"{{"{name}":["qloudpulse"]}}"#),
        )
        .unwrap();
        for uri in ["/bundles", &format!("/bundles/{name}")] {
            let html = page(&text(call(app.clone(), get(uri, "127.0.0.1:7781", Some(&s.token)))));
            assert!(
                html.contains(
                    r#"under <b>Uploads</b> on the page <a href="PAGE" target="_blank" rel="noopener noreferrer">Offline collection on qloudpulse ↗</a>"#
                ),
                "{uri}: {html}"
            );
        }
    }

    /// A page of the UI over the starter config with `extra` after it, signed in as `sign_in` says.
    #[cfg(feature = "upload")]
    fn page_signed_in(
        uri: &str,
        extra: &str,
        sign_in: fn(&str) -> anyhow::Result<crate::deliver::qloudpulse::SignIn>,
    ) -> String {
        let path = tempfile::tempdir().unwrap().keep().join("c.toml");
        std::fs::write(&path, format!("{}\n{extra}", crate::config::starter())).unwrap();
        let mut s = Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], None);
        s.sign_in = sign_in;
        let s = Arc::new(s);
        body(call(router(s.clone()), get(uri, "127.0.0.1:7781", Some(&s.token))))
    }

    #[cfg(feature = "upload")]
    #[test]
    fn the_header_names_the_company_the_bundles_go_to() {
        use crate::deliver::qloudpulse::SignIn;
        let target = "[deliver.qloudpulse]\nendpoint = \"https://qloudpulse.example.com/api\"\n";
        let page = page_signed_in("/analyze", target, |endpoint| {
            assert_eq!(
                endpoint, "https://qloudpulse.example.com/api",
                "the target's own endpoint"
            );
            Ok(SignIn::Kept {
                company: "acme".into(),
                until: Some("17 Feb 2027".into()),
            })
        });
        assert!(page.contains("company <b>acme</b></span>"), "{page}");
        assert!(page.contains("kept on this machine, until 17 Feb 2027."), "{page}");
        // Every page has the header.
        for uri in ["/rules", "/bundles", "/runs"] {
            let page = page_signed_in(uri, target, |_| {
                Ok(SignIn::Env {
                    company: Some("acme".into()),
                })
            });
            assert!(page.contains("company <b>acme</b></span>"), "{uri}: {page}");
        }
        let page = page_signed_in("/runs", target, |_| Ok(SignIn::None));
        assert!(
            page.contains(r#"company <b class="bad">not signed in</b></span>"#),
            "{page}"
        );
        let page = page_signed_in("/runs", target, |_| Ok(SignIn::Env { company: None }));
        assert!(page.contains(r#"company <b class="warn">unknown</b></span>"#), "{page}");
        let page = page_signed_in("/runs", target, |_| Err(anyhow::anyhow!("not https")));
        assert!(page.contains(r#"company <b class="bad">unknown</b></span>"#), "{page}");
        assert!(page.contains("not usable: not https"), "{page}");

        // No qloudpulse target: a machine signed in to hosted qloudpulse still names its company, and says that no
        // bundle goes there.
        let page = page_signed_in("/runs", "", |endpoint| {
            assert_eq!(endpoint, crate::config::QLOUDPULSE_ENDPOINT, "where `login` signs in");
            Ok(SignIn::Kept {
                company: "acme".into(),
                until: None,
            })
        });
        assert!(page.contains("company <b>acme</b> · not uploading</span>"), "{page}");
        let page = page_signed_in("/runs", "", |_| Ok(SignIn::None));
        assert!(
            page.contains(r#"company <b class="muted">none</b> · not uploading</span>"#),
            "{page}"
        );
    }

    #[cfg(feature = "upload")]
    #[test]
    fn the_bundles_page_says_which_company_an_upload_signs_in_to() {
        use crate::deliver::qloudpulse::SignIn;
        let target = "[deliver.qloudpulse]\nendpoint = \"https://api.qloudpulse.com\"\n";
        let page = page_signed_in("/bundles", target, |_| {
            Ok(SignIn::Env {
                company: Some("acme".into()),
            })
        });
        assert!(page.contains("signed in to acme via QLOUDPULSE_TOKEN"), "{page}");
        let page = page_signed_in("/bundles", target, |_| {
            Ok(SignIn::Kept {
                company: "acme".into(),
                until: Some("17 Feb 2027".into()),
            })
        });
        assert!(
            page.contains("signed in to acme via `qloudpulse login`, until 17 Feb 2027"),
            "{page}"
        );
        let page = page_signed_in("/bundles", target, |_| Ok(SignIn::None));
        assert!(page.contains("not signed in: run `qloudpulse-collect login`"), "{page}");
    }

    #[test]
    fn a_delivered_and_deleted_bundle_is_still_listed() {
        let dir = tempfile::tempdir().unwrap().keep();
        let path = dir.join("c.toml");
        let config = format!("{}\n[deliver.command]\nargv = [\"true\"]\n", crate::config::starter());
        std::fs::write(&path, config).unwrap();
        let bundles = dir.join("bundles");
        std::fs::create_dir_all(&bundles).unwrap();
        std::fs::write(
            bundles.join("qloudpulse-main-20261127T0300Z.tgz"),
            b"not read for the list",
        )
        .unwrap();
        let gone = crate::deliver::history::Delivered {
            bundle: "qloudpulse-main-20261127T0200Z.tgz".into(),
            targets: vec!["command".into()],
            details: [("command".to_string(), "true exited 0".to_string())].into(),
            deleted_at: at("2026-11-27T03:06:00Z"),
            window: Some(crate::window::Window::last_full_hour(at("2026-11-27T03:05:00Z"))),
            collected_at: Some(at("2026-11-27T03:05:30Z")),
            records: Some(1234),
            accounts: Some(2),
            failures: vec![],
        };
        crate::deliver::history::append(&bundles, [gone]).unwrap();
        let s = Arc::new(Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], None));
        let app = router(s.clone());

        let page = body(call(app.clone(), get("/bundles", "127.0.0.1:7781", Some(&s.token))));
        let (on_disk, deleted) = page
            .split_once("Delivered and deleted</h2>")
            .expect("the section is there");
        assert!(on_disk.contains("qloudpulse-main-20261127T0300Z.tgz"), "{page}");
        assert!(deleted.contains("qloudpulse-main-20261127T0200Z.tgz"), "{page}");
        assert!(
            deleted.contains("1,234") && deleted.contains("true exited 0"),
            "{deleted}"
        );
        assert!(deleted.contains(r#"<span class="dv ok">command ✓</span>"#), "{deleted}");
        assert!(
            !deleted.contains("/bundles/qloudpulse-main-20261127T0200Z.tgz"),
            "no page for a deleted bundle"
        );

        let page = body(call(app, get("/runs", "127.0.0.1:7781", Some(&s.token))));
        let newer = page.find("qloudpulse-main-20261127T0300Z.tgz").unwrap();
        let older = page.find("qloudpulse-main-20261127T0200Z.tgz").unwrap();
        assert!(newer < older, "newest first, the deleted one among them");
        assert!(
            page.contains(r#"<span title="Delivered and deleted">qloudpulse-main-20261127T0200Z.tgz</span>"#),
            "{page}"
        );
        assert!(page.contains(r#"<td class="st ok">delivered</td>"#), "{page}");
    }

    #[test]
    fn a_bundle_kept_as_its_encrypted_copy_alone_is_listed_and_says_so() {
        let dir = tempfile::tempdir().unwrap().keep();
        let path = dir.join("c.toml");
        let config = format!("{}\n[deliver.command]\nargv = [\"true\"]\n", crate::config::starter());
        std::fs::write(&path, config).unwrap();
        let bundles = dir.join("bundles");
        std::fs::create_dir_all(&bundles).unwrap();
        // Packed with [encrypt] and no keep_plaintext: the .tgz.jwe and nothing else.
        let name = "qloudpulse-main-20261127T0300Z.tgz";
        std::fs::write(bundles.join(format!("{name}.jwe")), b"a.b.c.d.e").unwrap();
        let s = Arc::new(Shared::new(path, "127.0.0.1:7781".parse().unwrap(), vec![], None));
        let app = router(s.clone());
        let page = |uri: &str| body(call(app.clone(), get(uri, "127.0.0.1:7781", Some(&s.token))));

        let list = page("/bundles");
        assert!(
            list.contains(&format!(r#"<a href="/bundles/{name}">{name}</a>"#)),
            "{list}"
        );
        assert!(list.contains("encrypted only</span>"), "{list}");
        assert!(
            list.contains("2026-11-27 03:00 – 04:00 UTC"),
            "the window its name says: {list}"
        );
        assert!(
            list.contains("plaintext not kept") && !list.contains("unreadable"),
            "{list}"
        );
        assert!(
            list.contains(r#"<span class="dv bad">command ✗ pending</span>"#),
            "{list}"
        );

        let one = page(&format!("/bundles/{name}"));
        assert!(
            one.contains("Only the encrypted copy of this bundle is kept") && one.contains("keep_plaintext = true"),
            "{one}"
        );
        assert!(!one.contains("does not check out"), "it is not a broken bundle: {one}");
        assert!(one.contains("command ✗ pending"), "{one}");

        let runs = page("/runs");
        assert!(
            runs.contains(&format!(r#"<a href="/bundles/{name}">{name}</a>"#)),
            "{runs}"
        );
        assert!(runs.contains(r#"<td class="st warn">delivery pending</td>"#), "{runs}");
        assert!(!runs.contains("unreadable"), "{runs}");

        // Analyze offers only what it can read, and says why when asked for this one anyway.
        let analyze = page("/analyze");
        assert!(!analyze.contains(&format!("{name}, as it left")), "{analyze}");
        let asked = page(&format!("/analyze?source={name}"));
        assert!(asked.contains("keep_plaintext"), "{asked}");
    }

    #[test]
    fn a_post_needs_the_form_token_and_our_origin() {
        let (s, app) = app();
        let post = |origin: &str, body: String| {
            axum::http::Request::post("/sample/forget")
                .header("host", "127.0.0.1:7781")
                .header("origin", origin)
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("{COOKIE}={}", s.token))
                .body(Body::from(body))
                .unwrap()
        };
        let r = call(app.clone(), post("http://evil.example", format!("csrf={}", s.csrf)));
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
        let r = call(app.clone(), post("null", format!("csrf={}", s.csrf)));
        assert_eq!(r.status(), StatusCode::FORBIDDEN, "an opaque origin is not ours");
        let r = call(app.clone(), post("http://127.0.0.1:7781", "csrf=nope".into()));
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
        let r = call(app, post("http://127.0.0.1:7781", format!("csrf={}", s.csrf)));
        assert_eq!(r.status(), StatusCode::SEE_OTHER);
    }
}
