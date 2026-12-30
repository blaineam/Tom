//! Tom Plus outside Apple's store: the licence this computer holds. The licensing service (`plus/endpoints.json`) is the
//! source of truth. This module holds the licence it issues (`TOM1.<claims>.<signature>`), verifies it **offline** against
//! the pinned Ed25519 keys, refreshes it in the background, sends the person to Stripe's own page in their browser, and
//! claims what they bought. A failed or refused call never takes a licence away: it runs out on its own date plus a week.
//!
//! The same rules as SnapEye's `snapeye-licence` crate. Nothing here runs while the release switch is off
//! (`plus/release.json`): the app then never makes a [`Manager`].
pub mod b64u;
pub mod http;
pub mod verify;

use crate::plus::Entitlement;
use crate::store;
use http::{split_url, Http, Request, Response};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tom_core::json::{parse, J};
use verify::{Reason, RevocationStore, Status, Verifier, DEFAULT_GRACE_SECONDS};

const ENDPOINTS: &str = include_str!("../../../plus/endpoints.json");
pub const PRODUCT: &str = "tom";
pub const PREFIX: &str = "TOM1";
/// The licence feature that is Tom Plus.
pub const FEATURE: &str = "plus";
/// In the order the Plus screen lists them, as on Apple.
pub const PLANS: [&str; 3] = ["plus-monthly", "plus-yearly", "plus-lifetime"];
/// The client this build is: a licence is for one of them.
pub const APP: &str = if cfg!(windows) { "tom-windows" } else { "tom-linux" };
/// Where Stripe's page sends the browser afterwards.
const RETURN_URL: &str = "https://wemiller.com/tools/tom/";
/// The only places the app opens from the service's answer.
const CHECKOUT_HOSTS: [&str; 2] = ["checkout.stripe.com", "billing.stripe.com"];
/// Ask for a fresh licence when fewer than this many seconds of the current one remain (they are 14 days long).
const REFRESH_BEFORE: i64 = 7 * 86_400;
/// A checkout can be claimed for this long.
const CLAIM_FOR: i64 = 7 * 86_400;
const NEVER: i64 = i64::MAX;

/// A plan as the service lists it. Prices are the service's, never written into the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanInfo {
    pub id: String,
    pub price: Option<(i64, String)>,
    pub trial_days: Option<i64>,
}

impl PlanInfo {
    pub fn title(&self) -> &'static str {
        match self.id.as_str() { "plus-monthly" => "Tom Plus, monthly", "plus-yearly" => "Tom Plus, yearly", _ => "Tom Plus, once, for good" }
    }
    /// The price with its currency code; `None` when the service gave none (Stripe's page then shows it).
    pub fn price_text(&self) -> Option<String> {
        let (amount, currency) = self.price.as_ref()?;
        let code = currency.to_uppercase();
        // Stripe counts these currencies in whole units.
        let whole = matches!(code.as_str(), "BIF" | "CLP" | "DJF" | "GNF" | "JPY" | "KMF" | "KRW" | "MGA" | "PYG" | "RWF" | "UGX" | "VND" | "VUV" | "XAF" | "XOF" | "XPF");
        Some(if whole { format!("{amount} {code}") } else { format!("{}.{:02} {code}", amount / 100, amount % 100) })
    }
}

/// What a restore or a claim came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome { Active, Pending, Nothing, Invalid, Offline }

impl Outcome {
    pub fn message(self) -> &'static str {
        match self {
            Outcome::Active => "Tom Plus is on. Thank you for supporting Tom.",
            Outcome::Pending => "The payment isn't confirmed yet. Tom keeps checking by itself.",
            Outcome::Nothing => "There is no Tom Plus key or purchase on this computer yet.",
            Outcome::Invalid => "That key isn't valid for Tom on this system.",
            Outcome::Offline => "Tom couldn't reach the licensing service. Check the connection and try again.",
        }
    }
}

/// What the Plus screen shows.
#[derive(Clone, Debug, Default)]
pub struct Screen {
    pub plans: Vec<PlanInfo>,
    /// The plans were asked for and the answer is in (it may be empty).
    pub plans_loaded: bool,
    pub busy: bool,
    pub message: Option<String>,
    /// A Stripe page to open in the browser, once.
    pub open_url: Option<String>,
}

/// The plan this computer has, for "Your plan".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan { pub key: String, pub holder: String, /// When it stops by itself, if it is not refreshed; `None` for one bought for good.
    pub until: Option<i64> }

#[derive(Clone, Debug, Default, PartialEq)]
struct Pending { session: String, started: i64 }
#[derive(Clone, Debug, Default, PartialEq)]
struct Saved { licence: Option<String>, revocations: Option<String>, install_id: Option<String>, pending: Option<Pending> }

impl Saved {
    fn from_json(j: &J) -> Saved {
        let s = |k: &str| j.get(k).and_then(J::as_str).map(str::to_owned);
        let pending = j.get("pending").and_then(|p| Some(Pending { session: p.get("session")?.as_str()?.into(), started: p.get("started")?.as_f64()? as i64 }));
        Saved { licence: s("licence"), revocations: s("revocations"), install_id: s("installId"), pending }
    }
    fn to_json(&self) -> J {
        let mut o = vec![];
        for (k, v) in [("licence", &self.licence), ("revocations", &self.revocations), ("installId", &self.install_id)] { if let Some(v) = v { o.push((k, J::s(v))); } }
        if let Some(p) = &self.pending { o.push(("pending", J::obj(vec![("session", J::s(&p.session)), ("started", J::Num(p.started as f64))]))); }
        J::obj(o)
    }
}

struct State { saved: Saved, revocations: RevocationStore }

/// Where the service is, which keys it signs with, and where this computer keeps its licence.
pub struct Setup {
    pub app: String,
    pub base: String,
    pub keys: Vec<String>,
    pub http: Box<dyn Http>,
    pub file: PathBuf,
    /// Called on every change, from any thread (the app repaints).
    pub changed: Box<dyn Fn() + Send + Sync>,
    pub now: Box<dyn Fn() -> i64 + Send + Sync>,
}

/// The pinned service address and keys. Only a debug or test build may point elsewhere (`LICENSING_ENV=test`).
pub fn endpoint(over: Option<&str>) -> Result<(String, Vec<String>), String> {
    let v = parse(ENDPOINTS)?;
    let env = over.filter(|_| cfg!(debug_assertions)).or_else(|| v.get("active").and_then(J::as_str)).ok_or("no environment")?;
    let e = v.get("environments").and_then(|x| x.get(env)).ok_or("unknown environment")?;
    let base = e.get("baseUrl").and_then(J::as_str).ok_or("no address")?.trim_end_matches('/').to_string();
    let keys: Vec<String> = e.get("publicKeys").and_then(J::as_arr).unwrap_or(&[]).iter().filter_map(|k| k.as_str().map(str::to_owned)).collect();
    if keys.is_empty() { return Err("no signing key".into()); }
    Ok((base, keys))
}

struct Inner {
    setup: Setup,
    verifier: Verifier,
    state: Mutex<State>,
    screen: Mutex<Screen>,
    /// Unlocked while the clock is before this; `NEVER` for a licence with no end, `i64::MIN` for none.
    until: AtomicI64,
    wake: Mutex<Option<Sender<()>>>,
}

#[derive(Clone)]
pub struct Manager(Arc<Inner>);

impl Entitlement for Manager { fn is_unlocked(&self) -> bool { self.now() < self.0.until.load(Relaxed) } }

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn field(body: &str, k: &str) -> Option<String> { parse(body).ok()?.get(k)?.as_str().map(str::to_owned) }

impl Manager {
    pub fn new(setup: Setup) -> Result<Manager, String> {
        let verifier = Verifier::new(&setup.keys, PREFIX, &setup.app, DEFAULT_GRACE_SECONDS)?;
        let mut revocations = RevocationStore::new(&setup.keys, PREFIX)?;
        let mut saved = store::read_json(&setup.file).map(|j| Saved::from_json(&j)).unwrap_or_default();
        if saved.revocations.as_ref().is_some_and(|l| !revocations.accept(l)) { saved.revocations = None; }
        let m = Manager(Arc::new(Inner { setup, verifier, state: Mutex::new(State { saved, revocations }), screen: Mutex::default(), until: AtomicI64::new(i64::MIN), wake: Mutex::new(None) }));
        m.apply();
        Ok(m)
    }

    fn now(&self) -> i64 { (self.0.setup.now)() }
    fn check(&self, st: &State, token: &str) -> Status { self.0.verifier.verify(token, self.now(), None, &st.revocations.ids) }
    /// The claims of a licence that is Tom Plus now, and when it stops unlocking.
    fn plus_until(status: &Status) -> Option<i64> {
        match status {
            Status::Active(c) if c.features.iter().any(|f| f == FEATURE) => Some(if c.expires == 0 { NEVER } else { c.expires + DEFAULT_GRACE_SECONDS }),
            Status::Grace(c, end) if c.features.iter().any(|f| f == FEATURE) => Some(*end),
            _ => None,
        }
    }

    /// Work out again what the stored licence proves, and tell the app.
    fn apply(&self) {
        let until = { let st = lock(&self.0.state); st.saved.licence.as_deref().and_then(|t| Self::plus_until(&self.check(&st, t))) };
        self.0.until.store(until.unwrap_or(i64::MIN), Relaxed);
        (self.0.setup.changed)();
    }
    fn save(&self, f: impl FnOnce(&mut Saved)) {
        let mut st = lock(&self.0.state);
        f(&mut st.saved);
        let _ = store::write_private(&self.0.setup.file, &st.saved.to_json().to_string());
    }

    /// The plan that is on, for the top of the Plus screen.
    pub fn plan(&self) -> Option<Plan> {
        let st = lock(&self.0.state);
        let key = st.saved.licence.clone()?;
        let status = self.check(&st, &key);
        Self::plus_until(&status)?;
        let (Status::Active(c) | Status::Grace(c, _)) = status else { return None };
        Some(Plan { key, holder: c.holder, until: (c.expires != 0).then_some(c.expires) })
    }
    pub fn has_pending(&self) -> bool { lock(&self.0.state).saved.pending.is_some() }
    pub fn screen(&self) -> Screen { lock(&self.0.screen).clone() }
    pub fn take_url(&self) -> Option<String> { lock(&self.0.screen).open_url.take() }

    // ── what the buttons do (each on its own thread) ────────────────────────────────────────────────────────────────

    fn task(&self, work: impl FnOnce(&Manager) -> Option<String> + Send + 'static) {
        { let mut s = lock(&self.0.screen); if s.busy { return; } s.busy = true; s.message = None; }
        let me = self.clone();
        let spawned = std::thread::Builder::new().name("tom-licence".into()).spawn(move || {
            let message = work(&me);
            { let mut s = lock(&me.0.screen); s.busy = false; s.message = message; }
            (me.0.setup.changed)();
        });
        if spawned.is_err() { lock(&self.0.screen).busy = false; }
    }
    /// The Plus screen opened: ask for the plans and their prices, unless they are here.
    pub fn show_plans(&self) {
        if lock(&self.0.screen).plans.is_empty() {
            self.task(|m| {
                let plans = m.plans();
                let failed = plans.is_err();
                { let mut s = lock(&m.0.screen); s.plans = plans.unwrap_or_default(); s.plans_loaded = true; }
                failed.then(|| Outcome::Offline.message().to_string())
            });
        }
    }
    pub fn buy(&self, plan: &str) {
        let plan = plan.to_string();
        self.task(move |m| match m.begin_checkout(&plan) {
            Ok(url) => { lock(&m.0.screen).open_url = Some(url); Some("Finish on Stripe's page in your browser. Tom Plus turns on here by itself once the payment is through.".into()) }
            Err(_) => Some("Tom couldn't open the payment page. Nothing was charged. Try again in a moment.".into()),
        });
    }
    pub fn enter(&self, text: &str) { let t = text.to_string(); self.task(move |m| Some(m.restore(&t).message().into())); }
    pub fn remove_key(&self) { self.save(|s| s.licence = None); lock(&self.0.screen).message = Some("The key was removed from this computer.".into()); self.apply(); }

    // ── background ──────────────────────────────────────────────────────────────────────────────────────────────────

    /// Keep the licence current: refresh it before it ends, fetch the signed revocation list, and claim a purchase that
    /// was started here. Someone who never bought and never started a purchase costs no call at all.
    pub fn start(&self) {
        let (tx, rx) = channel();
        *lock(&self.0.wake) = Some(tx);
        let weak = Arc::downgrade(&self.0);
        let _ = std::thread::Builder::new().name("tom-licence-sync".into()).spawn(move || {
            let mut waiting = false;
            loop {
                let Some(m) = weak.upgrade().map(Manager) else { return };
                if waiting { m.claim_and_tell(); } else if m.has_pending() || lock(&m.0.state).saved.licence.is_some() { m.maintain(); }
                // Quickly while someone is paying, then rarely.
                let since = lock(&m.0.state).saved.pending.as_ref().map(|p| m.now() - p.started);
                waiting = since.is_some();
                let pause = match since { Some(s) if s < 15 * 60 => 5, Some(s) if s < 2 * 3600 => 60, _ => 30 * 60 };
                drop(m);
                if rx.recv_timeout(Duration::from_secs(pause)) == Err(RecvTimeoutError::Disconnected) { return; }
            }
        });
    }
    fn claim_and_tell(&self) { if self.claim_pending() == Outcome::Active { lock(&self.0.screen).message = Some(Outcome::Active.message().into()); (self.0.setup.changed)(); } }

    /// One round of background work; every step is best effort and none can lock anyone out. Says what a waiting
    /// purchase came to.
    pub fn maintain(&self) -> Outcome {
        if let Ok(r) = self.call("GET", &format!("/v1/revocations/{PRODUCT}"), None, None) {
            let kept = r.status == 200 && lock(&self.0.state).revocations.accept(&r.body);
            if kept { self.save(|s| s.revocations = Some(r.body.trim().to_string())); }
        }
        self.refresh_if_due();
        let claimed = self.claim_pending();
        self.apply();
        claimed
    }

    fn call(&self, method: &str, path: &str, bearer: Option<&str>, body: Option<J>) -> Result<Response, String> {
        let (url, text) = (format!("{}{path}", self.0.setup.base), body.map(|b| b.to_string()));
        self.0.setup.http.send(&Request { method, url: &url, bearer, json: text.as_deref() })
    }

    fn refresh_if_due(&self) {
        let token = {
            let st = lock(&self.0.state);
            let Some(t) = st.saved.licence.clone() else { return };
            let due = match self.check(&st, &t) {
                Status::Active(c) => c.expires != 0 && self.now() > c.expires - REFRESH_BEFORE,
                Status::Grace(..) | Status::Invalid(Reason::Expired, _) => true,
                _ => false,
            };
            if !due { return; }
            t
        };
        // Offline or refused (the plan ended, a refund): the stored licence keeps working until its own end and grace.
        if let Ok(r) = self.call("POST", "/v1/licence/refresh", Some(&token), Some(J::obj(vec![("app", J::s(&self.0.setup.app))]))) {
            if r.status == 200 { if let Some(t) = field(&r.body, "licence") { self.accept(&t); } }
        }
    }

    /// Keep a licence if it verifies here, for this app, with Tom Plus in it.
    fn accept(&self, token: &str) -> bool {
        let token = token.trim();
        let good = { let st = lock(&self.0.state); Self::plus_until(&self.check(&st, token)).is_some() };
        if good { self.save(|s| { s.licence = Some(token.to_string()); s.pending = None; }); self.apply(); }
        good
    }

    /// The plans on sale, in the screen's order, with the service's prices.
    pub fn plans(&self) -> Result<Vec<PlanInfo>, String> {
        let r = self.call("GET", &format!("/v1/plans/{PRODUCT}"), None, None)?;
        if r.status != 200 { return Err(format!("status {}", r.status)); }
        let v = parse(&r.body)?;
        let mut out: Vec<PlanInfo> = v.get("plans").and_then(J::as_arr).unwrap_or(&[]).iter().filter_map(|p| {
            let id = p.get("plan")?.as_str().filter(|id| PLANS.contains(id))?;
            let price = p.get("price_cents").and_then(J::as_f64).zip(p.get("currency").and_then(J::as_str)).map(|(n, c)| (n as i64, c.to_string()));
            Some(PlanInfo { id: id.to_string(), price, trial_days: p.get("free_trial_days").and_then(J::as_f64).map(|d| d as i64).filter(|d| *d > 0) })
        }).collect();
        out.sort_by_key(|p| PLANS.iter().position(|x| *x == p.id));
        Ok(out)
    }

    /// Ask for a payment page, remember it so the licence can be claimed, and return the address to open in the browser.
    pub fn begin_checkout(&self, plan: &str) -> Result<String, String> {
        if !PLANS.contains(&plan) { return Err("unknown plan".into()); }
        let body = J::obj(vec![("product", J::s(PRODUCT)), ("plan", J::s(plan)), ("success_url", J::s(RETURN_URL)), ("cancel_url", J::s(RETURN_URL))]);
        let r = self.call("POST", "/v1/checkout", None, Some(body))?;
        if r.status != 200 { return Err(format!("status {}", r.status)); }
        let (Some(url), Some(session)) = (field(&r.body, "url"), field(&r.body, "session_id")) else { return Err("no page".into()) };
        // Only ever send the person to Stripe's own pages, whatever the answer said.
        if !CHECKOUT_HOSTS.contains(&split_url(&url)?.0.as_str()) { return Err("not Stripe's page".into()); }
        let started = self.now();
        self.save(|s| s.pending = Some(Pending { session, started }));
        if let Some(w) = lock(&self.0.wake).as_ref() { let _ = w.send(()); }
        Ok(url)
    }

    /// Claim the licence for a purchase that was started here.
    pub fn claim_pending(&self) -> Outcome {
        let Some(p) = lock(&self.0.state).saved.pending.clone() else { return Outcome::Nothing };
        if self.now() - p.started > CLAIM_FOR { self.save(|s| s.pending = None); return Outcome::Nothing; }
        self.claim("session_id", &p.session)
    }
    fn claim(&self, kind: &str, value: &str) -> Outcome {
        let body = J::obj(vec![(kind, J::s(value)), ("app", J::s(&self.0.setup.app)), ("install_id", J::s(&self.install_id())), ("label", J::s("Tom"))]);
        match self.call("POST", "/v1/claim", None, Some(body)) {
            Ok(r) if r.status == 200 => if field(&r.body, "licence").is_some_and(|t| self.accept(&t)) { Outcome::Active } else { Outcome::Invalid },
            Ok(r) if r.status == 202 => Outcome::Pending,
            Ok(r) if matches!(r.status, 400 | 403 | 404) => {
                if r.status == 404 && field(&r.body, "error").as_deref() == Some("unknown_session") && kind == "session_id" {
                    self.save(|s| if s.pending.as_ref().is_some_and(|p| p.session == value) { s.pending = None });
                }
                Outcome::Invalid
            }
            _ => Outcome::Offline,
        }
    }
    fn install_id(&self) -> String {
        if let Some(id) = lock(&self.0.state).saved.install_id.clone() { return id; }
        let mut b = [0u8; 16];
        let _ = ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut b);
        let id: String = b.iter().map(|x| format!("{x:02x}")).collect();
        self.save(|s| s.install_id = Some(id.clone()));
        id
    }

    /// Turn on Tom Plus from what the person has: a key (`TOM1.…`, verified here, offline), a purchase's session id
    /// (`cs_…`) or a one-time code. With nothing typed it checks the stored key and any purchase waiting.
    pub fn restore(&self, input: &str) -> Outcome {
        let t = input.trim();
        if t.is_empty() {
            let claimed = self.maintain();
            return if self.is_unlocked() { Outcome::Active } else { claimed };
        }
        if t.starts_with(PREFIX) && t.contains('.') {
            if !self.accept(t) { return Outcome::Invalid; }
            self.refresh_if_due();
            return Outcome::Active;
        }
        if t.len() > 200 || t.bytes().any(|b| b <= b' ' || b > 0x7e) { return Outcome::Invalid; }
        self.claim(if t.starts_with("cs_") { "session_id" } else { "code" }, t)
    }

    /// Ids on the newest signed revocation list.
    pub fn revoked(&self) -> HashSet<String> { lock(&self.0.state).revocations.ids.clone() }
}
