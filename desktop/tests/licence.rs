//! Tom Plus licences: the shared vectors every client runs, and the manager against a scripted service.
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tom_core::json::{parse, J};
use tom_desktop::licence::http::{Http, Request, Response};
use tom_desktop::licence::verify::{Reason, RevocationStore, Status, Verifier};
use tom_desktop::licence::{b64u, endpoint, Manager, Outcome, Setup, APP, PLANS};
use tom_desktop::plus::Entitlement;

const DAY: i64 = 86_400;
const T0: i64 = 1_800_000_000;

fn vectors() -> J { parse(include_str!("data/licence-vectors.json")).unwrap() }
fn s<'a>(j: &'a J, k: &str) -> &'a str { j.get(k).and_then(J::as_str).unwrap_or_else(|| panic!("{k}")) }
fn n(j: &J, k: &str) -> i64 { j.get(k).and_then(J::as_f64).unwrap_or_else(|| panic!("{k}")) as i64 }
fn list(j: &J, k: &str) -> Vec<String> { j.get(k).and_then(J::as_arr).unwrap_or(&[]).iter().map(|x| x.as_str().unwrap().to_string()).collect() }

#[test]
fn every_shared_licence_vector_matches() {
    let v = vectors();
    let cases = v.get("licences").and_then(J::as_arr).unwrap();
    assert!(cases.len() >= 30);
    for c in cases {
        let name = s(c, "name");
        let verifier = Verifier::new(&list(c, "keys"), s(c, "prefix"), s(c, "product"), n(c, "graceSeconds")).unwrap();
        let revoked: HashSet<String> = list(c, "revoked").into_iter().collect();
        let got = verifier.verify(s(c, "token"), n(c, "now"), c.get("expectedAccount").and_then(J::as_str), &revoked);
        let e = c.get("expect").unwrap();
        match (&got, s(e, "status")) {
            (Status::Active(cl), "active") | (Status::Grace(cl, _), "grace") => {
                for (k, have) in [("id", &cl.id), ("account", &cl.account), ("holder", &cl.holder)] { if let Some(want) = e.get(k).and_then(J::as_str) { assert_eq!(have, want, "{name}: {k}"); } }
                if e.get("features").is_some() { assert_eq!(cl.features, list(e, "features"), "{name}"); }
                if let Status::Grace(_, end) = &got { assert_eq!(*end, n(e, "graceEndsAt"), "{name}"); }
            }
            (Status::Invalid(r, _), "invalid") => {
                let want = match s(e, "reason") { "malformed" => Reason::Malformed, "signature" => Reason::Signature, "product" => Reason::Product, "expired" => Reason::Expired, "revoked" => Reason::Revoked, "account_mismatch" => Reason::AccountMismatch, o => panic!("{name}: {o}") };
                assert_eq!(*r, want, "{name}");
            }
            (got, want) => panic!("{name}: got {got:?}, wanted {want}"),
        }
    }
}

#[test]
fn the_shared_revocation_sequence_matches() {
    let v = vectors();
    let r = v.get("revocations").unwrap();
    let mut store = RevocationStore::new(&list(r, "keys"), s(r, "prefix")).unwrap();
    for step in r.get("steps").and_then(J::as_arr).unwrap() {
        assert_eq!(store.accept(s(step, "text")), step.get("accepted").and_then(J::as_bool).unwrap(), "{}", s(step, "name"));
        let mut ids: Vec<_> = store.ids.iter().cloned().collect();
        ids.sort();
        assert_eq!((ids, store.issued), (list(step, "ids"), n(step, "issued")), "{}", s(step, "name"));
    }
}

#[test]
fn the_pinned_service_is_https_with_real_keys() {
    for env in [None, Some("test"), Some("live")] {
        let (base, keys) = endpoint(env).unwrap();
        assert!(base.starts_with("https://licensed"));
        Verifier::new(&keys, "TOM1", APP, 0).unwrap();
    }
    assert_eq!(endpoint(None).unwrap(), endpoint(Some("live")).unwrap());
    assert!(endpoint(Some("nope")).is_err());
}

// ── a scripted service ──────────────────────────────────────────────────────────────────────────────────────────────

fn key() -> Ed25519KeyPair { Ed25519KeyPair::from_seed_unchecked(&[7u8; 32]).unwrap() }
fn sign(prefix: &str, body: J) -> String {
    let head = format!("{prefix}.{}", b64u::encode(body.to_string().as_bytes()));
    format!("{head}.{}", b64u::encode(key().sign(head.as_bytes()).as_ref()))
}
fn licence(id: &str, app: &str, feature: &str, exp: i64) -> String {
    sign("TOM1", J::obj(vec![("v", J::Num(1.0)), ("id", J::s(id)), ("p", J::s(app)), ("f", J::Arr(vec![J::s(feature)])), ("a", J::s("acct_1")), ("iat", J::Num(T0 as f64)), ("exp", J::Num(exp as f64)), ("h", J::s("j***@example.com"))]))
}
fn revocations(iat: i64, ids: &[&str]) -> String { sign("TOMR1", J::obj(vec![("iat", J::Num(iat as f64)), ("ids", J::Arr(ids.iter().map(|i| J::s(i)).collect()))])) }
fn issued(token: &str) -> String { J::obj(vec![("licence", J::s(token))]).to_string() }

/// Answers each path in the order given; anything else is a network failure. Remembers what was asked.
#[derive(Clone, Default)]
struct Script { answers: Arc<Mutex<Vec<(String, u16, String)>>>, seen: Arc<Mutex<Vec<(String, Option<String>, String)>>> }
impl Script {
    fn on(&self, path: &str, status: u16, body: &str) { self.answers.lock().unwrap().push((path.into(), status, body.into())); }
    fn paths(&self) -> Vec<String> { self.seen.lock().unwrap().iter().map(|x| x.0.clone()).collect() }
    fn body(&self, path: &str) -> J { let s = self.seen.lock().unwrap(); parse(&s.iter().rev().find(|x| x.0 == path).unwrap().2).unwrap() }
}
impl Http for Script {
    fn send(&self, r: &Request) -> Result<Response, String> {
        let path = r.url.strip_prefix("https://svc.test").unwrap().to_string();
        self.seen.lock().unwrap().push((path.clone(), r.bearer.map(str::to_owned), r.json.unwrap_or("").to_string()));
        let mut a = self.answers.lock().unwrap();
        let i = a.iter().position(|x| x.0 == path).ok_or("offline")?;
        let (_, status, body) = a.remove(i);
        Ok(Response { status, body })
    }
}

struct Rig { m: Manager, script: Script, clock: Arc<Mutex<i64>>, file: PathBuf }
fn open(file: PathBuf, script: Script, clock: Arc<Mutex<i64>>) -> Rig {
    let c = clock.clone();
    let m = Manager::new(Setup { app: APP.into(), base: "https://svc.test".into(), keys: vec![b64u::encode(key().public_key().as_ref())], http: Box::new(script.clone()), file: file.clone(), changed: Box::new(|| {}), now: Box::new(move || *c.lock().unwrap()) }).unwrap();
    Rig { m, script, clock, file }
}
fn rig(name: &str) -> Rig {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("licence-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    open(d.join("plus.json"), Script::default(), Arc::new(Mutex::new(T0)))
}
impl Rig {
    fn at(&self, t: i64) { *self.clock.lock().unwrap() = t; }
    /// The app started again on the same files.
    fn again(&self) -> Rig { open(self.file.clone(), Script::default(), self.clock.clone()) }
}
fn wait(what: &str, f: impl Fn() -> bool) { for _ in 0..500 { if f() { return; } std::thread::sleep(Duration::from_millis(10)); } panic!("waited too long: {what}"); }

#[test]
fn a_pasted_key_is_checked_offline_and_survives_a_restart() {
    let r = rig("paste");
    assert!(!r.m.is_unlocked() && r.m.plan().is_none());
    for bad in ["TOM1.x.y", "hello there", &licence("lic_1", "tom-android", "plus", 0), &licence("lic_1", APP, "studio", 0), &licence("lic_1", APP, "plus", 0).replace("TOM1", "SNP1"), &licence("lic_old", APP, "plus", T0 - 8 * DAY)] {
        assert_ne!(r.m.restore(bad), Outcome::Active, "{bad}");
        assert!(!r.m.is_unlocked());
    }
    // One letter of the signature changed.
    let mut forged = licence("lic_1", APP, "plus", 0).into_bytes();
    let i = forged.len() - 40;
    forged[i] = if forged[i] == b'A' { b'B' } else { b'A' };
    let forged = String::from_utf8(forged).unwrap();
    assert_eq!(r.m.restore(&forged), Outcome::Invalid);
    let good = licence("lic_1", APP, "plus", 0);
    let before = r.script.paths().len();
    assert_eq!(r.m.restore(&format!("  {good}\n")), Outcome::Active);
    assert_eq!(r.script.paths().len(), before, "a key bought for good needs no network");
    assert!(r.m.is_unlocked());
    assert_eq!(r.m.plan().unwrap().until, None);
    assert_eq!(r.m.plan().unwrap().holder, "j***@example.com");
    let r2 = r.again();
    assert!(r2.m.is_unlocked() && r2.m.plan().unwrap().key == good);
    r2.at(T0 + 4000 * DAY);
    assert!(r2.m.is_unlocked(), "for good is for good");
    r2.m.remove_key();
    assert!(!r2.m.is_unlocked() && !r2.again().m.is_unlocked());
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&r2.file).unwrap().permissions()) & 0o777, 0o600);
}

#[test]
fn a_subscription_refreshes_keeps_working_offline_and_then_ends() {
    let r = rig("subscription");
    let first = licence("lic_1", APP, "plus", T0 + 14 * DAY);
    assert_eq!(r.m.restore(&first), Outcome::Active);
    assert!(!r.script.paths().iter().any(|p| p.contains("refresh")), "fresh keys are left alone");
    // In its second week it is renewed, with the old key as proof.
    r.at(T0 + 8 * DAY);
    r.script.on("/v1/licence/refresh", 200, &issued(&licence("lic_2", APP, "plus", T0 + 22 * DAY)));
    r.m.maintain();
    assert_eq!(r.m.plan().unwrap().until, Some(T0 + 22 * DAY));
    assert_eq!(r.script.seen.lock().unwrap().iter().find(|x| x.0.contains("refresh")).unwrap().1.as_deref(), Some(first.as_str()));
    // A refusal or a dead network changes nothing until the date plus a week.
    r.at(T0 + 21 * DAY);
    r.script.on("/v1/licence/refresh", 403, r#"{"error":"not_entitled"}"#);
    r.m.maintain();
    assert!(r.m.is_unlocked());
    r.at(T0 + 28 * DAY);
    r.m.maintain();
    assert!(r.m.is_unlocked(), "the offline week");
    r.at(T0 + 29 * DAY);
    assert!(!r.m.is_unlocked(), "and then it stops by itself, without a call");
    // Paying again brings it back.
    r.script.on("/v1/licence/refresh", 200, &issued(&licence("lic_3", APP, "plus", T0 + 43 * DAY)));
    r.m.maintain();
    assert!(r.m.is_unlocked());
}

#[test]
fn a_signed_revocation_locks_and_a_forged_or_older_list_does_not() {
    let r = rig("revoked");
    r.m.restore(&licence("lic_9", APP, "plus", 0));
    r.script.on("/v1/revocations/tom", 200, &revocations(T0, &["lic_9"]).replace("TOMR1", "BLPR1"));
    r.m.maintain();
    assert!(r.m.is_unlocked());
    r.script.on("/v1/revocations/tom", 200, &revocations(T0 + 5, &["lic_9"]));
    r.m.maintain();
    assert!(!r.m.is_unlocked());
    r.script.on("/v1/revocations/tom", 200, &revocations(T0 + 4, &[]));
    r.m.maintain();
    assert!(!r.m.is_unlocked() && !r.again().m.is_unlocked(), "it is remembered");
    assert!(r.m.revoked().contains("lic_9"));
}

#[test]
fn the_plans_come_from_the_service_with_its_prices() {
    let r = rig("plans");
    assert!(r.m.plans().is_err());
    let (a, b) = (1234, 56_700);
    r.script.on("/v1/plans/tom", 200, &format!(r#"{{"product":"tom","plans":[{{"plan":"plus-lifetime","kind":"one-time","price_cents":{b},"currency":"jpy"}},{{"plan":"other","kind":"one-time"}},{{"plan":"plus-yearly","price_cents":{a},"currency":"cad","free_trial_days":7}},{{"plan":"plus-monthly","price_cents":null,"currency":null,"free_trial_days":null}}]}}"#));
    let p = r.m.plans().unwrap();
    assert_eq!(p.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), PLANS);
    assert_eq!(p.iter().map(|p| p.price_text()).collect::<Vec<_>>(), [None, Some("12.34 CAD".into()), Some("56700 JPY".into())]);
    assert_eq!(p[1].trial_days, Some(7));
}

#[test]
fn buying_opens_stripes_page_and_the_licence_arrives_by_itself() {
    let r = rig("buy");
    assert!(r.m.begin_checkout("pro").is_err(), "only Tom's own plans");
    // Only Stripe's own pages are ever opened.
    r.script.on("/v1/checkout", 200, r#"{"url":"https://checkout.stripe.com.evil.example/x","session_id":"cs_0"}"#);
    assert!(r.m.begin_checkout("plus-yearly").is_err() && !r.m.has_pending());
    r.script.on("/v1/checkout", 200, r#"{"url":"https://checkout.stripe.com/c/pay/x","session_id":"cs_1"}"#);
    assert_eq!(r.m.begin_checkout("plus-yearly").unwrap(), "https://checkout.stripe.com/c/pay/x");
    let asked = r.script.body("/v1/checkout");
    assert_eq!((s(&asked, "product"), s(&asked, "plan")), ("tom", "plus-yearly"));
    assert!(s(&asked, "success_url").starts_with("https://wemiller.com/"));
    // Not paid yet, then a restart, then paid.
    r.script.on("/v1/claim", 202, r#"{"status":"pending"}"#);
    assert_eq!(r.m.restore(""), Outcome::Pending);
    assert_eq!(r.m.restore(""), Outcome::Offline);
    let r = r.again();
    assert!(r.m.has_pending() && !r.m.is_unlocked());
    r.script.on("/v1/claim", 200, &issued(&licence("lic_5", APP, "plus", T0 + 14 * DAY)));
    r.m.start();
    wait("the background claim", || r.m.is_unlocked());
    let asked = r.script.body("/v1/claim");
    assert_eq!((s(&asked, "session_id"), s(&asked, "app")), ("cs_1", APP));
    assert!(s(&asked, "install_id").len() == 32);
    assert!(!r.m.has_pending());
}
#[test]
fn an_old_or_unknown_purchase_is_forgotten_and_a_code_or_session_can_be_typed() {
    let r = rig("codes");
    r.script.on("/v1/checkout", 200, r#"{"url":"https://checkout.stripe.com/c/pay/x","session_id":"cs_2"}"#);
    r.m.begin_checkout("plus-monthly").unwrap();
    r.script.on("/v1/claim", 404, r#"{"error":"unknown_session"}"#);
    assert_eq!(r.m.claim_pending(), Outcome::Invalid);
    assert!(!r.m.has_pending());
    r.script.on("/v1/checkout", 200, r#"{"url":"https://checkout.stripe.com/c/pay/x","session_id":"cs_3"}"#);
    r.m.begin_checkout("plus-monthly").unwrap();
    r.at(T0 + 8 * DAY);
    assert_eq!(r.m.claim_pending(), Outcome::Nothing);
    r.script.on("/v1/claim", 404, r#"{"error":"invalid_code"}"#);
    assert_eq!(r.m.restore("ABCD-EFGH"), Outcome::Invalid);
    r.script.on("/v1/claim", 200, &issued(&licence("lic_6", "tom-android", "plus", 0)));
    assert_eq!(r.m.restore("ABCD-EFGH"), Outcome::Invalid, "another app's licence is refused");
    r.script.on("/v1/claim", 200, &issued(&licence("lic_7", APP, "plus", 0)));
    assert_eq!(r.m.restore("cs_typed"), Outcome::Active);
    assert_eq!(s(&r.script.body("/v1/claim"), "session_id"), "cs_typed");
}

#[test]
fn someone_who_never_bought_costs_the_service_nothing() {
    let r = rig("quiet");
    r.m.start();
    std::thread::sleep(Duration::from_millis(150));
    assert!(r.script.paths().is_empty());
}

#[test]
fn a_damaged_file_means_no_licence_not_a_crash() {
    let r = rig("damaged");
    std::fs::create_dir_all(r.file.parent().unwrap()).unwrap();
    for text in ["", "{", r#"{"licence":5,"pending":{"session":1}}"#, r#"{"licence":"TOM1.a.b","revocations":"x"}"#] {
        std::fs::write(&r.file, text).unwrap();
        assert!(!r.again().m.is_unlocked());
    }
}
