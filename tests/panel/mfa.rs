//! Signing in in two steps.

use activeadmin::ActiveAdmin;
use activeadmin::Mount;
use axum::{body::to_bytes, body::Body, http::Request, http::StatusCode, Router};
use hmac::{Hmac, KeyInit, Mac};
use loco_rs::auth::jwt::JWT;
use sea_orm::{ConnectionTrait, DbBackend, Schema};
use serde_json::{json, Value};
use sha1::Sha1;
use tower::ServiceExt;

use crate::support::{categories_resource, context, products_resource, SECRET};

pub mod admin_mfa {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "admin_mfa")]
    pub struct Model {
        #[sea_orm(primary_key)]
        pub id: i64,
        #[sea_orm(unique)]
        pub pid: String,
        pub secret: String,
        pub enabled: bool,
        pub recovery_codes: Json,
        pub last_step: Option<i64>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

struct Panel {
    router: Router,
    ctx: loco_rs::app::AppContext,
}

async fn panel(required: bool) -> Panel {
    let ctx = context().await;
    ctx.db
        .execute(&Schema::new(DbBackend::Sqlite).create_table_from_entity(admin_mfa::Entity))
        .await
        .unwrap();
    let mut active_admin = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .resource(categories_resource())
        .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
        .authorize(|_, _| async { true });
    if required {
        active_admin = active_admin.require_mfa();
    }
    let router = active_admin.mount(Router::new(), &ctx).unwrap();
    Panel { router, ctx }
}

/// A user's one sign-in: its token, and the proof of the second step once given.
struct SignIn {
    token: String,
    proof: Option<String>,
}

impl SignIn {
    fn of(user: &str, lifetime: u64) -> Self {
        let token = JWT::new(SECRET)
            .generate_token(lifetime, user.to_string(), serde_json::Map::new())
            .unwrap();
        Self { token, proof: None }
    }
}

impl Panel {
    async fn call(
        &self,
        who: &SignIn,
        method: &str,
        url: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(url)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", who.token));
        if let Some(proof) = &who.proof {
            request = request.header("x-mfa-token", proof);
        }
        let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }
}

fn unbase32(text: &str) -> Vec<u8> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut buffer, mut bits, mut out) = (0u32, 0, Vec::new());
    for c in text.bytes() {
        buffer = (buffer << 5) | alphabet.iter().position(|a| *a == c).unwrap() as u32;
        bits += 5;
        if bits >= 8 {
            out.push((buffer >> (bits - 8)) as u8);
            bits -= 8;
        }
    }
    out
}

/// What an authenticator app shows, `later` steps of 30 seconds from now.
pub(super) fn code(secret: &str, later: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 30;
    let mut mac = Hmac::<Sha1>::new_from_slice(&unbase32(secret)).unwrap();
    mac.update(&(now + later).to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let at = (hash[19] & 15) as usize;
    let number = u32::from_be_bytes([hash[at] & 127, hash[at + 1], hash[at + 2], hash[at + 3]]);
    format!("{:06}", number % 1_000_000)
}

const META: &str = "/admin/api/meta";

/// Turn it on for `user`, as they would: the secret, and the codes shown once.
async fn turn_on(panel: &Panel, who: &mut SignIn) -> (String, Vec<String>) {
    let (status, setup) = panel.call(who, "POST", "/admin/api/mfa/setup", None).await;
    assert_eq!(status, StatusCode::OK, "{setup}");
    let secret = setup["secret"].as_str().unwrap().to_string();
    assert!(setup["uri"]
        .as_str()
        .unwrap()
        .starts_with("otpauth://totp/Test:"));
    assert!(setup["qr"].as_str().unwrap().contains("<svg"));
    let right = code(&secret, 0);
    let (status, done) = panel
        .call(
            who,
            "POST",
            "/admin/api/mfa/enable",
            Some(json!({ "code": right })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    who.proof = Some(done["token"].as_str().unwrap().to_string());
    let codes = done["recovery_codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_string())
        .collect();
    (secret, codes)
}

#[tokio::test]
async fn two_step_proof_is_specific_to_the_panel() {
    let mut panel = panel(true).await;
    panel.router = ActiveAdmin::new("Seller")
        .open_by_default()
        .path("/seller")
        .mfa::<admin_mfa::Entity, admin_mfa::ActiveModel>()
        .require_mfa()
        .authorize(|_, _| async { true })
        .mount(panel.router, &panel.ctx)
        .unwrap();
    let mut user = SignIn::of("admin", 3600);
    let (_, recovery) = turn_on(&panel, &mut user).await;
    assert_eq!(panel.call(&user, "GET", META, None).await.0, StatusCode::OK);
    let (status, reject) = panel.call(&user, "GET", "/seller/api/meta", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{reject}");
    let (status, proof) = panel
        .call(
            &user,
            "POST",
            "/seller/api/mfa/verify",
            Some(json!({"code": recovery[0]})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{proof}");
    user.proof = Some(proof["token"].as_str().unwrap().to_string());
    assert_eq!(
        panel.call(&user, "GET", "/seller/api/meta", None).await.0,
        StatusCode::OK
    );
    assert_eq!(
        panel.call(&user, "GET", META, None).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn it_is_off_until_a_user_turns_it_on_and_then_asks_for_a_code_each_sign_in() {
    let panel = panel(false).await;
    let mut ann = SignIn::of("ann", 3600);
    let (status, meta) = panel.call(&ann, "GET", META, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(meta["mfa"], json!({ "enabled": false, "required": false }));

    // A wrong code doesn't turn it on.
    let (_, setup) = panel.call(&ann, "POST", "/admin/api/mfa/setup", None).await;
    let secret = setup["secret"].as_str().unwrap().to_string();
    let wrong = if code(&secret, 0) == "000000" {
        "000001"
    } else {
        "000000"
    };
    let (status, body) = panel
        .call(
            &ann,
            "POST",
            "/admin/api/mfa/enable",
            Some(json!({ "code": wrong })),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(
        panel.call(&ann, "GET", META, None).await.1["mfa"]["enabled"],
        false
    );

    let (secret, codes) = turn_on(&panel, &mut ann).await;
    assert_eq!(codes.len(), 10);
    let (status, meta) = panel.call(&ann, "GET", META, None).await;
    assert_eq!(status, StatusCode::OK, "{meta}");
    assert_eq!(meta["mfa"]["enabled"], true);

    // The next sign-in has to give the code, which can't be the one just used.
    let mut next = SignIn::of("ann", 3601);
    let (status, body) = panel.call(&next, "GET", META, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["mfa"], "verify");
    // The proof of the other sign-in is no use in this one.
    next.proof = ann.proof.clone();
    assert_eq!(
        panel.call(&next, "GET", META, None).await.0,
        StatusCode::FORBIDDEN
    );
    next.proof = None;
    let (status, _) = panel
        .call(
            &next,
            "POST",
            "/admin/api/mfa/verify",
            Some(json!({ "code": code(&secret, 0) })),
        )
        .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "a code works once"
    );
    let (status, proved) = panel
        .call(
            &next,
            "POST",
            "/admin/api/mfa/verify",
            Some(json!({ "code": code(&secret, 1) })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{proved}");
    next.proof = proved["token"].as_str().map(str::to_string);
    assert_eq!(panel.call(&next, "GET", META, None).await.0, StatusCode::OK);

    // Someone else is not asked.
    let bob = SignIn::of("bob", 3600);
    assert_eq!(panel.call(&bob, "GET", META, None).await.0, StatusCode::OK);
    // Nor is a made-up proof good.
    next.proof = Some("99999999999.abc".into());
    assert_eq!(
        panel.call(&next, "GET", META, None).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_recovery_code_stands_in_once_and_is_kept_only_as_a_hash() {
    let panel = panel(false).await;
    let mut ann = SignIn::of("ann", 3600);
    let (_, codes) = turn_on(&panel, &mut ann).await;
    let row = <admin_mfa::Entity as sea_orm::EntityTrait>::find()
        .one(&panel.ctx.db)
        .await
        .unwrap()
        .unwrap();
    let stored = row.recovery_codes.to_string();
    assert!(codes.iter().all(|c| !stored.contains(c)), "{stored}");

    let again = SignIn::of("ann", 3601);
    let body = json!({ "code": codes[0].to_uppercase() });
    let (status, proved) = panel
        .call(&again, "POST", "/admin/api/mfa/verify", Some(body.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{proved}");
    let (status, _) = panel
        .call(&again, "POST", "/admin/api/mfa/verify", Some(body))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn five_wrong_codes_in_a_row_lock_the_user_out() {
    let panel = panel(false).await;
    let mut ann = SignIn::of("ann", 3600);
    let (secret, _) = turn_on(&panel, &mut ann).await;
    let next = SignIn::of("ann", 3601);
    let verify = |code: String| json!({ "code": code });
    for _ in 0..5 {
        let (status, _) = panel
            .call(
                &next,
                "POST",
                "/admin/api/mfa/verify",
                Some(verify("123456".into())),
            )
            .await;
        assert_ne!(status, StatusCode::OK);
    }
    // Even the right code is then turned away.
    let (status, _) = panel
        .call(
            &next,
            "POST",
            "/admin/api/mfa/verify",
            Some(verify(code(&secret, 1))),
        )
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn codes_sent_at_once_count_one_by_one() {
    let panel = panel(false).await;
    let mut ann = SignIn::of("ann", 3600);
    let (secret, codes) = turn_on(&panel, &mut ann).await;
    let next = SignIn::of("ann", 3601);
    // The same code, from the app and then a recovery one, is taken once.
    for right in [code(&secret, 1), codes[0].clone()] {
        let verify = || {
            let body = json!({ "code": right });
            panel.call(&next, "POST", "/admin/api/mfa/verify", Some(body))
        };
        let (a, b, c) = tokio::join!(verify(), verify(), verify());
        let taken = [&a, &b, &c]
            .iter()
            .filter(|r| r.0 == StatusCode::OK)
            .count();
        assert_eq!(taken, 1, "{a:?} {b:?} {c:?}");
    }

    let panel = self::panel(false).await;
    let mut ann = SignIn::of("ann", 3600);
    turn_on(&panel, &mut ann).await;
    let wrong = || {
        let body = json!({ "code": "123456" });
        panel.call(&next, "POST", "/admin/api/mfa/verify", Some(body))
    };
    let answers = futures_util::future::join_all((0..12).map(|_| wrong())).await;
    let tried = answers
        .iter()
        .filter(|r| r.0 != StatusCode::TOO_MANY_REQUESTS)
        .count();
    assert_eq!(tried, 5);
}

#[tokio::test]
async fn when_required_nothing_works_before_it_is_set_up() {
    let panel = panel(true).await;
    let mut ann = SignIn::of("ann", 3600);
    let (status, body) = panel.call(&ann, "GET", META, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["mfa"], "setup");
    let (status, _) = panel
        .call(&ann, "GET", "/admin/api/resources/products", None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // It can be set up all the same, and then can't be turned off.
    let (secret, _) = turn_on(&panel, &mut ann).await;
    assert_eq!(panel.call(&ann, "GET", META, None).await.0, StatusCode::OK);
    let (status, _) = panel
        .call(
            &ann,
            "POST",
            "/admin/api/mfa/disable",
            Some(json!({ "code": code(&secret, 1) })),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_user_may_turn_it_off_with_a_code() {
    let panel = panel(false).await;
    let mut ann = SignIn::of("ann", 3600);
    let (secret, _) = turn_on(&panel, &mut ann).await;
    let (status, _) = panel
        .call(
            &ann,
            "POST",
            "/admin/api/mfa/disable",
            Some(json!({ "code": "000000" })),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _) = panel
        .call(
            &ann,
            "POST",
            "/admin/api/mfa/disable",
            Some(json!({ "code": code(&secret, 1) })),
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let next = SignIn::of("ann", 3601);
    assert_eq!(panel.call(&next, "GET", META, None).await.0, StatusCode::OK);
}

#[tokio::test]
async fn refuses_to_mount_with_a_table_that_cannot_hold_it() {
    let ctx = context().await;
    let wrong = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .mfa::<crate::support::categories::Entity, crate::support::categories::ActiveModel>()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(wrong.contains("mfa") && wrong.contains("column"), "{wrong}");
    let alone = ActiveAdmin::new("Test")
        .open_by_default()
        .resource(products_resource())
        .require_mfa()
        .authorize(|_, _| async { true })
        .mount(Router::new(), &ctx)
        .expect_err("mounted")
        .to_string();
    assert!(alone.contains("require_mfa"), "{alone}");
}
