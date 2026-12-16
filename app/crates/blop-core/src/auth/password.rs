//! Password change of the Blop account (F-59). Drasl takes it through its own API: `POST /login` with the current
//! password gives an API token, `PATCH /user` sets the new one. Drasl then drops every Yggdrasil session of the account,
//! so the launcher signs in again right away; other computers have to use the new password.

use serde::Deserialize;
use serde_json::json;

use super::{AuthClient, AuthKind, DraslError, Session, classify_drasl};
use crate::{Error, Result, http::Http};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Login {
    api_token: String,
    user: User,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    #[serde(default)]
    is_admin: bool,
}

/// Sets the new password. Wrong current one = `auth.invalid`, refused new one = `auth.rules`. The session is dead
/// afterwards: call [`AuthClient::login`]. Returns whether this is the admin's account: its API token stays valid and is
/// replaced on the server (`blopctl admin rotate-token`).
pub async fn change(http: &Http, session: &Session, current: &str, new: &str) -> Result<bool> {
    let client = AuthClient::new(http, &session.auth_server);
    let api = format!("{}/drasl/api/v3", client.base());
    let resp = http
        .client()
        .post(format!("{api}/login"))
        .json(&json!({ "username": session.username, "password": current }))
        .send()
        .await?;
    if matches!(resp.status().as_u16(), 401 | 403) {
        return Err(Error::Auth {
            kind: AuthKind::Invalid,
            message: "wrong current password".into(),
        });
    }
    let login: Login = resp.error_for_status()?.json().await?;
    let mut body = json!({ "password": new });
    // Old API tokens go too, except the admin's: `blopctl` and the panel on the server work with that one.
    if !login.user.is_admin {
        body["resetApiToken"] = json!(true);
    }
    let resp = http
        .client()
        .patch(format!("{api}/user"))
        .bearer_auth(&login.api_token)
        .json(&body)
        .send()
        .await?;
    if resp.status().is_client_error() {
        let message = resp
            .json::<DraslError>()
            .await
            .ok()
            .and_then(|e| e.message)
            .unwrap_or_default();
        return Err(Error::Auth {
            kind: classify_drasl(&message),
            message,
        });
    }
    resp.error_for_status()?;
    Ok(login.user.is_admin)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the dev stack: BLOP_EXTRA_CA_FILE, BLOP_TEST_USER and BLOP_TEST_PASSWORD of a throw-away account.
    #[test]
    #[ignore]
    fn live_change() {
        let var = |n| std::env::var(n).unwrap();
        let (user, old) = (var("BLOP_TEST_USER"), var("BLOP_TEST_PASSWORD"));
        let new = format!("{old}-new");
        let http = Http::from_env().unwrap();
        let client = AuthClient::new(&http, "https://auth.localhost");
        let kind = |r: Result<bool>| match r {
            Err(Error::Auth { kind, .. }) => Some(kind),
            _ => None,
        };
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let mut s = client.login(&user, &old).await.unwrap();
                let wrong = change(&http, &s, "not-the-password", &new).await;
                assert_eq!(kind(wrong), Some(AuthKind::Invalid));
                let short = change(&http, &s, &old, "short").await;
                assert_eq!(kind(short), Some(AuthKind::Rules));
                client.ensure_fresh(&mut s).await.unwrap(); // refusals change nothing
                assert!(!change(&http, &s, &old, &new).await.unwrap());
                assert!(client.ensure_fresh(&mut s).await.is_err());
                assert!(client.login(&user, &old).await.is_err());
                let mut s = client.login(&user, &new).await.unwrap();
                client.ensure_fresh(&mut s).await.unwrap();
            });
    }
}
