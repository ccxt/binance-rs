use error_chain::bail;
use crate::errors::{BinanceContentError, ErrorKind, Result};
use crate::config::Config;
use crate::signer::Signer;
use crate::util::percent_encode;
use reqwest::StatusCode;
use reqwest::blocking::Response;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, USER_AGENT, CONTENT_TYPE};
use serde::de::DeserializeOwned;
use crate::api::API;

#[derive(Clone)]
pub struct Client {
    api_key: String,
    secret_key: String,
    signer: Signer,
    host: String,
    extra_headers: HeaderMap,
    inner_client: reqwest::blocking::Client,
    verbose: bool,
}

impl Client {
    pub fn new(api_key: Option<String>, secret_key: Option<String>, host: String) -> Self {
        let secret_key = secret_key.unwrap_or_default();
        Client {
            api_key: api_key.unwrap_or_default(),
            signer: Signer::Hmac(secret_key.clone()),
            secret_key,
            host,
            extra_headers: HeaderMap::new(),
            inner_client: reqwest::blocking::Client::builder()
                .pool_idle_timeout(None)
                .build()
                .unwrap(),
            verbose: false,
        }
    }

    /// Apply the key type, extra headers and proxy of `config`.
    pub fn with_config(mut self, config: &Config) -> Self {
        self.signer = Signer::new(config.key_type, &self.secret_key);
        // An unusable proxy URL keeps the direct client; the first request then fails
        // against Binance instead of panicking here.
        if let Some(proxy) = &config.proxy &&
            let Ok(proxy) = reqwest::Proxy::all(proxy) &&
            let Ok(client) = reqwest::blocking::Client::builder()
                .pool_idle_timeout(None)
                .proxy(proxy)
                .build()
        {
            self.inner_client = client;
        }
        for (name, value) in &config.headers {
            if let (Ok(name), Ok(value)) = (
                HeaderName::from_bytes(name.as_bytes()),
                HeaderValue::from_str(value),
            ) {
                self.extra_headers.insert(name, value);
            }
        }
        self
    }

    /// Add or replace a header sent with every request.
    pub fn set_header(&mut self, name: &str, value: &str) -> Result<()> {
        self.extra_headers.insert(
            HeaderName::from_bytes(name.as_bytes())?,
            HeaderValue::from_str(value)?,
        );
        Ok(())
    }

    /// Use a different signing key.
    pub fn set_signer(&mut self, signer: Signer) {
        self.signer = signer;
    }

    pub fn signer(&self) -> &Signer {
        &self.signer
    }

    pub fn set_verbose(&mut self, verbose: bool) {
        self.verbose = verbose;
    }

    pub fn set_host(&mut self, host: String) {
        self.host = host;
    }

    pub fn get_signed<T: DeserializeOwned>(
        &self, endpoint: API, request: Option<String>,
    ) -> Result<T> {
        let url = self.sign_request(endpoint, request)?;
        let headers = self.build_headers(true)?;
        if self.verbose {
            println!("Request URL: {}", url);
            println!("Request Headers: {:?}", headers);
        }
        let response = self.send_get(&url, Some(headers))?;

        self.handler(response)
    }

    pub fn post_signed<T: DeserializeOwned>(&self, endpoint: API, request: String) -> Result<T> {
        let url = self.sign_request(endpoint, Some(request))?;
        let client = &self.inner_client;

        let headers = self.build_headers(true)?;
        if self.verbose {
            println!("Request URL: {}", url);
            println!("Request Headers: {:?}", headers);
        }
        let response = client.post(url.as_str()).headers(headers).send()?;

        self.handler(response)
    }

    pub fn put_signed<T: DeserializeOwned>(&self, endpoint: API, request: String) -> Result<T> {
        let url = self.sign_request(endpoint, Some(request))?;
        let client = &self.inner_client;

        let headers = self.build_headers(true)?;
        if self.verbose {
            println!("Request URL: {}", url);
            println!("Request Headers: {:?}", headers);
        }
        let response = client.put(url.as_str()).headers(headers).send()?;

        self.handler(response)
    }

    pub fn delete_signed<T: DeserializeOwned>(
        &self, endpoint: API, request: Option<String>,
    ) -> Result<T> {
        let url = self.sign_request(endpoint, request)?;
        let headers = self.build_headers(true)?;
        if self.verbose {
            println!("Request URL: {}", url);
            println!("Request Headers: {:?}", headers);
        }
        let client = &self.inner_client;
        let response = client.delete(url.as_str()).headers(headers).send()?;

        self.handler(response)
    }

    pub fn get<T: DeserializeOwned>(&self, endpoint: API, request: Option<String>) -> Result<T> {
        let mut url: String = format!("{}{}", self.host, String::from(endpoint));
        if let Some(request) = request &&
            !request.is_empty()
        {
            url.push_str(format!("?{}", request).as_str());
        }

        if self.verbose {
            println!("Request URL: {}", url);
        }
        let extra = (!self.extra_headers.is_empty()).then(|| self.extra_headers.clone());
        let response = self.send_get(&url, extra)?;

        self.handler(response)
    }

    /// Unsigned GET that still sends the `X-MBX-APIKEY` header.
    ///
    /// Used for `MARKET_DATA` endpoints such as `historicalTrades`, which require an
    /// API key but no signature.
    pub fn get_with_api_key<T: DeserializeOwned>(
        &self, endpoint: API, request: Option<String>,
    ) -> Result<T> {
        let mut url: String = format!("{}{}", self.host, String::from(endpoint));
        if let Some(request) = request &&
            !request.is_empty()
        {
            url.push_str(format!("?{}", request).as_str());
        }

        let headers = self.build_headers(false)?;
        if self.verbose {
            println!("Request URL: {}", url);
            println!("Request Headers: {:?}", headers);
        }
        let response = self.send_get(&url, Some(headers))?;

        self.handler(response)
    }

    pub fn post<T: DeserializeOwned>(&self, endpoint: API) -> Result<T> {
        let url: String = format!("{}{}", self.host, String::from(endpoint));

        let client = &self.inner_client;
        let response = client
            .post(url.as_str())
            .headers(self.build_headers(false)?)
            .send()?;

        self.handler(response)
    }

    pub fn put<T: DeserializeOwned>(&self, endpoint: API, listen_key: &str) -> Result<T> {
        let url: String = format!("{}{}", self.host, String::from(endpoint));
        let data: String = format!("listenKey={}", listen_key);

        let client = &self.inner_client;

        let headers = self.build_headers(true)?;
        if self.verbose {
            println!("Request URL: {}", url);
            println!("Request Headers: {:?}", headers);
            println!("Request Body: {}", data);
        }
        let response = client
            .put(url.as_str())
            .headers(headers)
            .body(data)
            .send()?;

        self.handler(response)
    }

    pub fn delete<T: DeserializeOwned>(&self, endpoint: API, listen_key: &str) -> Result<T> {
        let url: String = format!("{}{}", self.host, String::from(endpoint));
        let data: String = format!("listenKey={}", listen_key);

        let client = &self.inner_client;
        let response = client
            .delete(url.as_str())
            .headers(self.build_headers(false)?)
            .body(data)
            .send()?;

        self.handler(response)
    }

    /// Send a GET, retrying once when the connection fails before a response arrives.
    ///
    /// Binance closes idle keep-alive connections; reusing one that was just closed fails
    /// with an incomplete message. GETs are idempotent, so they are simply sent again on a
    /// fresh connection. Requests that place or change orders are never retried.
    fn send_get(&self, url: &str, headers: Option<HeaderMap>) -> Result<Response> {
        let send = || {
            let mut request = self.inner_client.get(url);
            if let Some(headers) = &headers {
                request = request.headers(headers.clone());
            }
            request.send()
        };
        match send() {
            Err(e) if (e.is_request() || e.is_connect()) && !e.is_timeout() => Ok(send()?),
            other => Ok(other?),
        }
    }

    // Request must be signed
    fn sign_request(&self, endpoint: API, request: Option<String>) -> Result<String> {
        let request = request.unwrap_or_default();
        // RSA and Ed25519 signatures are base64, which must be percent-encoded in a URL
        // (hex HMAC signatures are unaffected).
        let signature = percent_encode(&self.signer.sign(&request)?);
        let request_body: String = if request.is_empty() {
            format!("&signature={}", signature)
        } else {
            format!("{}&signature={}", request, signature)
        };
        Ok(format!(
            "{}{}?{}",
            self.host,
            String::from(endpoint),
            request_body
        ))
    }

    fn build_headers(&self, content_type: bool) -> Result<HeaderMap> {
        let mut custom_headers = self.extra_headers.clone();

        custom_headers.insert(USER_AGENT, HeaderValue::from_static("binance-rs"));
        if content_type {
            custom_headers.insert(
                CONTENT_TYPE,
                HeaderValue::from_static("application/x-www-form-urlencoded"),
            );
        }
        custom_headers.insert(
            HeaderName::from_static("x-mbx-apikey"),
            HeaderValue::from_str(self.api_key.as_str())?,
        );

        Ok(custom_headers)
    }

    fn handler<T: DeserializeOwned>(&self, response: Response) -> Result<T> {
        match response.status() {
            StatusCode::OK => {
                let headers = response.headers().clone();
                let response_bytes = response.bytes()?;

                if self.verbose {
                    println!("Response Headers: {:?}", headers);
                    let pretty =
                        serde_json::from_slice::<serde_json::Value>(&response_bytes).unwrap();
                    println!("Response: {}", pretty);
                }
                let json: T = serde_json::from_slice(&response_bytes)?;
                Ok(json)
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                bail!("Internal Server Error");
            }
            StatusCode::SERVICE_UNAVAILABLE => {
                bail!("Service Unavailable");
            }
            status => {
                // Binance answers 4xx (400 bad request, 401 bad key, 403 WAF, 418 IP ban,
                // 429 rate limit) with a `{"code": ..., "msg": ...}` body; surface it so the
                // caller sees the reason instead of only the status.
                let body = response.text().unwrap_or_default();
                match serde_json::from_str::<BinanceContentError>(&body) {
                    Ok(error) => Err(ErrorKind::BinanceError(error).into()),
                    Err(_) => bail!(format!("Received response: {:?} {}", status, body)),
                }
            }
        }
    }
}
