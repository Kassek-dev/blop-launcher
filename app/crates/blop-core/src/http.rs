//! Shared HTTP client: rustls (ring) with the OS trust store, retries with backoff, User-Agent.

use std::{sync::Once, time::Duration};

use serde::{Serialize, de::DeserializeOwned};

use crate::{Error, Result};

pub const USER_AGENT: &str = concat!(
    "blop-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Kassek-dev/blop-launcher)"
);
const ATTEMPTS: u32 = 4;

#[derive(Clone)]
pub struct Http {
    client: reqwest::Client,
}

static CRYPTO: Once = Once::new();

impl Http {
    /// `extra_ca_pem`: additional trusted root (dev: Caddy's local CA, see server/README).
    pub fn new(extra_ca_pem: Option<&[u8]>) -> Result<Self> {
        CRYPTO.call_once(|| {
            // ring keeps the build free of C toolchains (aws-lc); newer rustls marks it deprecated (no post-quantum KX).
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
        let mut builder = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60));
        if let Some(pem) = extra_ca_pem {
            let cert = reqwest::Certificate::from_pem(pem)
                .map_err(|e| Error::Invalid(format!("extra CA: {e}")))?;
            builder = builder.add_root_certificate(cert);
        }
        Ok(Self {
            client: builder.build()?,
        })
    }

    /// Reads `BLOP_EXTRA_CA_FILE` (PEM) if set.
    pub fn from_env() -> Result<Self> {
        match std::env::var_os("BLOP_EXTRA_CA_FILE") {
            Some(path) => {
                let pem = std::fs::read(&path).map_err(|e| Error::io_at(path.as_ref(), e))?;
                Self::new(Some(&pem))
            }
            None => Self::new(None),
        }
    }

    pub fn client(&self) -> &reqwest::Client {
        &self.client
    }

    /// GET with retries on connection errors, 429 and 5xx. Returns a response with a success status.
    pub async fn get(&self, url: &str) -> Result<reqwest::Response> {
        self.send("GET", url, || self.client.get(url)).await
    }

    /// POST of a JSON body with the same retries as [`Http::get`] (idempotent queries only, e.g. Modrinth lookups).
    pub async fn post_json<B: Serialize + ?Sized, T: DeserializeOwned>(
        &self,
        url: &str,
        body: &B,
    ) -> Result<T> {
        let res = self
            .send("POST", url, || self.client.post(url).json(body))
            .await?;
        Ok(serde_json::from_slice(&res.bytes().await?)?)
    }

    async fn send(
        &self,
        method: &str,
        url: &str,
        req: impl Fn() -> reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        let mut last = None;
        for attempt in 0..ATTEMPTS {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(400 * 2u64.pow(attempt - 1))).await;
            }
            match req().send().await {
                Ok(res) if res.status().is_success() => return Ok(res),
                Ok(res) if res.status().as_u16() == 429 || res.status().is_server_error() => {
                    last = Some(Error::Network(format!(
                        "{method} {url}: HTTP {}",
                        res.status()
                    )));
                }
                Ok(res) => {
                    return Err(Error::Network(format!(
                        "{method} {url}: HTTP {}",
                        res.status()
                    )));
                }
                Err(e) if e.is_connect() || e.is_timeout() || e.is_request() => {
                    last = Some(Error::Network(format!(
                        "{method} {url}: {}",
                        e.without_url()
                    )));
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(last.unwrap_or_else(|| Error::Network(format!("{method} {url} failed"))))
    }

    pub async fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        Ok(self.get(url).await?.bytes().await?.to_vec())
    }

    pub async fn get_json<T: DeserializeOwned>(&self, url: &str) -> Result<T> {
        Ok(serde_json::from_slice(&self.get_bytes(url).await?)?)
    }
}
