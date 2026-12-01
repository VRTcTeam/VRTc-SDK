//! Native, policy-constrained HTTP fetcher for VRTc.
//!
//! Requests are limited to public HTTP(S) endpoints, DNS results are checked
//! and pinned for each hop, redirects are revalidated, and response bodies are
//! bounded. The fetcher does not crawl, render JavaScript, or bypass access
//! controls; those concerns belong to separate VRTc engines.

use std::collections::BTreeMap;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use reqwest::header::{ACCEPT, CONTENT_LENGTH, CONTENT_TYPE, LOCATION};
use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode};
use url::Url;
use vrtc_core::{ErrorCategory, VrtCError};
use vrtc_network::{
    DnsResolution, NetworkConfig, NetworkEngine, NetworkRoute, RouteMode, TlsMinimumVersion,
};

#[derive(Debug, Clone)]
pub struct FetchConfig {
    pub timeout: Duration,
    pub max_body_bytes: usize,
    pub max_redirects: usize,
    pub user_agent: String,
}

impl Default for FetchConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(15),
            max_body_bytes: 5 * 1024 * 1024,
            max_redirects: 5,
            user_agent: "VRTc-Fetcher/0.1".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchResponse {
    pub requested_url: String,
    pub final_url: String,
    pub status: u16,
    pub content_type: Option<String>,
    pub headers: BTreeMap<String, String>,
    pub redirect_chain: Vec<String>,
    pub body: Vec<u8>,
    pub fetched_at: SystemTime,
}

pub struct FetchEngine {
    config: FetchConfig,
    network: Arc<NetworkEngine>,
}

#[derive(Clone, Copy, Default)]
struct FetchPortPolicy {
    #[cfg(test)]
    test_port: Option<u16>,
}

impl FetchPortPolicy {
    #[cfg(test)]
    fn allow_test_port(port: u16) -> Self {
        Self {
            test_port: Some(port),
        }
    }
}

trait FetchNetworkPolicy: Sync {
    fn plan_route(&self, raw_url: &str) -> Result<NetworkRoute, VrtCError>;

    fn resolve_public<'a>(
        &'a self,
        hostname: &'a str,
        port: u16,
    ) -> impl Future<Output = Result<DnsResolution, VrtCError>> + Send + 'a;
}

impl FetchNetworkPolicy for NetworkEngine {
    fn plan_route(&self, raw_url: &str) -> Result<NetworkRoute, VrtCError> {
        NetworkEngine::plan_route(self, raw_url)
    }

    fn resolve_public<'a>(
        &'a self,
        hostname: &'a str,
        port: u16,
    ) -> impl Future<Output = Result<DnsResolution, VrtCError>> + Send + 'a {
        NetworkEngine::resolve_public(self, hostname, port)
    }
}

impl FetchEngine {
    pub fn new(config: FetchConfig) -> Result<Self, VrtCError> {
        Self::with_network(
            config,
            Arc::new(NetworkEngine::new(NetworkConfig::default())?),
        )
    }

    /// Create a Fetcher that shares the runtime's configured network policy.
    pub fn with_network(
        config: FetchConfig,
        network: Arc<NetworkEngine>,
    ) -> Result<Self, VrtCError> {
        if config.timeout.is_zero()
            || config.max_body_bytes == 0
            || config.max_redirects > 10
            || config.user_agent.trim().is_empty()
        {
            return Err(VrtCError::new(
                "INVALID_FETCH_CONFIG",
                "Timeout, body limit, redirect limit, and user agent must be valid",
                ErrorCategory::Validation,
                false,
            ));
        }
        Ok(Self { config, network })
    }

    async fn resolve_public_endpoint<P: FetchNetworkPolicy>(
        network: &P,
        url: &Url,
    ) -> Result<(String, SocketAddr), VrtCError> {
        let host = url
            .host_str()
            .ok_or_else(|| {
                fetch_error(
                    "FETCH_HOST_MISSING",
                    "Fetch URL does not contain a hostname",
                    ErrorCategory::Validation,
                    false,
                )
            })?
            .to_ascii_lowercase();
        let port = url.port_or_known_default().ok_or_else(|| {
            fetch_error(
                "FETCH_PORT_MISSING",
                "Fetch URL does not contain a valid port",
                ErrorCategory::Validation,
                false,
            )
        })?;

        let resolution = network.resolve_public(&host, port).await?;
        let address = resolution.addresses.into_iter().next().ok_or_else(|| {
            fetch_error(
                "FETCH_DNS_EMPTY",
                "The network engine returned no validated addresses",
                ErrorCategory::PolicyDenied,
                false,
            )
        })?;
        Ok((host, address))
    }

    /// Fetch one public HTTP(S) resource with bounded redirects and body size.
    pub async fn fetch(&self, raw_url: &str) -> Result<FetchResponse, VrtCError> {
        self.fetch_with_policy(raw_url, self.network.as_ref(), FetchPortPolicy::default())
            .await
    }

    async fn fetch_with_policy<P: FetchNetworkPolicy>(
        &self,
        raw_url: &str,
        network: &P,
        port_policy: FetchPortPolicy,
    ) -> Result<FetchResponse, VrtCError> {
        let requested = validate_url_with_port_policy(raw_url, port_policy)?;
        let requested_url = requested.to_string();
        let mut current = requested;
        let mut redirect_chain = Vec::new();

        for hop in 0..=self.config.max_redirects {
            let route = network.plan_route(current.as_str())?;
            if !matches!(route.mode, RouteMode::Direct) {
                return Err(fetch_error(
                    "PROXY_TRANSPORT_NOT_AVAILABLE",
                    "The selected proxy route cannot be applied safely by this Fetcher transport",
                    ErrorCategory::PolicyDenied,
                    false,
                ));
            }
            let (host, address) = Self::resolve_public_endpoint(network, &current).await?;
            let client = http_client_builder(
                self.config.timeout,
                &self.config.user_agent,
                &host,
                address,
                route.tls,
            )
            .build()
            .map_err(|_| {
                fetch_error(
                    "HTTP_CLIENT_INIT_FAILED",
                    "The HTTP client could not be initialized",
                    ErrorCategory::Internal,
                    true,
                )
            })?;

            let response = client
                .get(current.clone())
                .header(ACCEPT, "text/html,application/xhtml+xml,application/json,text/plain,application/pdf,*/*;q=0.5")
                .send()
                .await
                .map_err(|error| {
                    let category = if error.is_timeout() {
                        ErrorCategory::Timeout
                    } else {
                        ErrorCategory::Internal
                    };
                    fetch_error(
                        "HTTP_FETCH_FAILED",
                        "The HTTP request failed before a response was received",
                        category,
                        true,
                    )
                })?;

            if is_redirect(response.status()) {
                if hop == self.config.max_redirects {
                    return Err(fetch_error(
                        "FETCH_REDIRECT_LIMIT",
                        "The response exceeded the configured redirect limit",
                        ErrorCategory::ResourceExhausted,
                        false,
                    ));
                }
                let location = response
                    .headers()
                    .get(LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .ok_or_else(|| {
                        fetch_error(
                            "INVALID_REDIRECT",
                            "A redirect response did not contain a valid Location header",
                            ErrorCategory::Validation,
                            false,
                        )
                    })?;
                current = resolve_redirect_target_with_port_policy(
                    &current,
                    location,
                    port_policy,
                )?;
                redirect_chain.push(current.to_string());
                continue;
            }

            let content_length = response
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse::<usize>().ok());
            if content_length.is_some_and(|length| length > self.config.max_body_bytes) {
                return Err(fetch_error(
                    "FETCH_BODY_TOO_LARGE",
                    "The response declares a body larger than the configured limit",
                    ErrorCategory::ResourceExhausted,
                    false,
                ));
            }

            let status = response.status().as_u16();
            let content_type = response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            let headers = selected_headers(response.headers());
            let mut response = response;
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|_| {
                fetch_error(
                    "HTTP_BODY_READ_FAILED",
                    "The response body could not be read completely",
                    ErrorCategory::Internal,
                    true,
                )
            })? {
                if body.len().saturating_add(chunk.len()) > self.config.max_body_bytes {
                    return Err(fetch_error(
                        "FETCH_BODY_TOO_LARGE",
                        "The response body exceeded the configured byte limit",
                        ErrorCategory::ResourceExhausted,
                        false,
                    ));
                }
                body.extend_from_slice(&chunk);
            }

            return Ok(FetchResponse {
                requested_url,
                final_url: current.to_string(),
                status,
                content_type,
                headers,
                redirect_chain,
                body,
                fetched_at: SystemTime::now(),
            });
        }

        Err(fetch_error(
            "FETCH_REDIRECT_LIMIT",
            "The response exceeded the configured redirect limit",
            ErrorCategory::ResourceExhausted,
            false,
        ))
    }
}

fn http_client_builder(
    timeout: Duration,
    user_agent: &str,
    host: &str,
    address: SocketAddr,
    tls_minimum: TlsMinimumVersion,
) -> reqwest::ClientBuilder {
    Client::builder()
        .timeout(timeout)
        .redirect(Policy::none())
        .no_proxy()
        .min_tls_version(reqwest_tls_version(tls_minimum))
        .user_agent(user_agent)
        .resolve(host, address)
}

fn reqwest_tls_version(minimum: TlsMinimumVersion) -> reqwest::tls::Version {
    match minimum {
        TlsMinimumVersion::Tls12 => reqwest::tls::Version::TLS_1_2,
        TlsMinimumVersion::Tls13 => reqwest::tls::Version::TLS_1_3,
    }
}

#[cfg(test)]
fn validate_url(raw_url: &str) -> Result<Url, VrtCError> {
    validate_url_with_port_policy(raw_url, FetchPortPolicy::default())
}

fn validate_url_with_port_policy(
    raw_url: &str,
    _port_policy: FetchPortPolicy,
) -> Result<Url, VrtCError> {
    let url = Url::parse(raw_url).map_err(|_| {
        fetch_error(
            "INVALID_FETCH_URL",
            "Fetch URL must be an absolute HTTP or HTTPS URL",
            ErrorCategory::Validation,
            false,
        )
    })?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(fetch_error(
            "UNSUPPORTED_FETCH_URL",
            "Only absolute HTTP and HTTPS URLs are accepted",
            ErrorCategory::PolicyDenied,
            false,
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(fetch_error(
            "URL_CREDENTIALS_NOT_ALLOWED",
            "URLs containing embedded credentials are not accepted",
            ErrorCategory::PolicyDenied,
            false,
        ));
    }
    let standard_port = matches!(url.port_or_known_default(), Some(80 | 443));
    #[cfg(test)]
    let test_port = _port_policy
        .test_port
        .is_some_and(|port| url.port() == Some(port));
    #[cfg(not(test))]
    let test_port = false;
    if !standard_port && !test_port {
        return Err(fetch_error(
            "FETCH_PORT_NOT_ALLOWED",
            "The HTTP fetcher only permits standard HTTP and HTTPS ports",
            ErrorCategory::PolicyDenied,
            false,
        ));
    }
    Ok(url)
}

#[cfg(test)]
fn resolve_redirect_target(current: &Url, location: &str) -> Result<Url, VrtCError> {
    resolve_redirect_target_with_port_policy(current, location, FetchPortPolicy::default())
}

fn resolve_redirect_target_with_port_policy(
    current: &Url,
    location: &str,
    port_policy: FetchPortPolicy,
) -> Result<Url, VrtCError> {
    let next = current.join(location).map_err(|_| {
        fetch_error(
            "INVALID_REDIRECT_URL",
            "The redirect target is not a valid URL",
            ErrorCategory::Validation,
            false,
        )
    })?;
    if current.scheme() == "https" && next.scheme() == "http" {
        return Err(fetch_error(
            "HTTPS_DOWNGRADE_BLOCKED",
            "HTTPS redirects to plain HTTP are not allowed",
            ErrorCategory::PolicyDenied,
            false,
        ));
    }
    validate_url_with_port_policy(next.as_str(), port_policy)
}

fn is_redirect(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::SEE_OTHER
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
    )
}

fn selected_headers(headers: &reqwest::header::HeaderMap) -> BTreeMap<String, String> {
    [
        "content-type",
        "content-language",
        "last-modified",
        "etag",
        "cache-control",
    ]
    .into_iter()
    .filter_map(|name| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(|value| (name.to_owned(), value.to_owned()))
    })
    .collect()
}

fn fetch_error(code: &str, message: &str, category: ErrorCategory, retryable: bool) -> VrtCError {
    VrtCError::new(code, message, category, retryable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;
    use std::thread;
    use std::time::UNIX_EPOCH;

    struct TestTlsServer {
        child: Child,
        address: SocketAddr,
        root_certificate_path: PathBuf,
        directory: PathBuf,
    }

    impl Drop for TestTlsServer {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
            let _ = fs::remove_dir_all(&self.directory);
        }
    }

    fn start_tls_server(version_flag: &str) -> TestTlsServer {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("vrtc-fetcher-tls-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&directory).expect("test TLS directory should be created");

        let root_certificate_path = directory.join("test-ca.pem");
        let root_key_path = directory.join("test-ca-key.pem");
        let server_certificate_path = directory.join("localhost-cert.pem");
        let server_key_path = directory.join("localhost-key.pem");
        let server_request_path = directory.join("localhost.csr");
        let extensions_path = directory.join("localhost.ext");

        let root = Command::new("openssl")
            .args(["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout"])
            .arg(&root_key_path)
            .arg("-out")
            .arg(&root_certificate_path)
            .args([
                "-days",
                "2",
                "-sha256",
                "-subj",
                "/CN=VRTc-Test-CA",
                "-addext",
                "basicConstraints=critical,CA:TRUE",
                "-addext",
                "keyUsage=critical,keyCertSign,cRLSign",
            ])
            .output()
            .expect("OpenSSL CLI is required for local TLS handshake tests");
        assert!(
            root.status.success(),
            "OpenSSL could not generate the test CA: {}",
            String::from_utf8_lossy(&root.stderr)
        );

        let request = Command::new("openssl")
            .args(["req", "-new", "-newkey", "rsa:2048", "-nodes", "-keyout"])
            .arg(&server_key_path)
            .arg("-out")
            .arg(&server_request_path)
            .args(["-subj", "/CN=localhost"])
            .output()
            .expect("OpenSSL should generate the test server key");
        assert!(
            request.status.success(),
            "OpenSSL could not generate the test server request: {}",
            String::from_utf8_lossy(&request.stderr)
        );

        fs::write(
            &extensions_path,
            "basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost\n",
        )
        .expect("test certificate extensions should be written");
        let signed = Command::new("openssl")
            .arg("x509")
            .arg("-req")
            .arg("-in")
            .arg(&server_request_path)
            .arg("-CA")
            .arg(&root_certificate_path)
            .arg("-CAkey")
            .arg(&root_key_path)
            .arg("-CAcreateserial")
            .arg("-out")
            .arg(&server_certificate_path)
            .args(["-days", "2", "-sha256", "-extfile"])
            .arg(&extensions_path)
            .output()
            .expect("OpenSSL should sign the test server certificate");
        assert!(
            signed.status.success(),
            "OpenSSL could not sign the test server certificate: {}",
            String::from_utf8_lossy(&signed.stderr)
        );

        let listener =
            TcpListener::bind(("127.0.0.1", 0)).expect("test server port should be available");
        let address = listener
            .local_addr()
            .expect("test server address should be available");
        drop(listener);

        let mut child = Command::new("openssl")
            .arg("s_server")
            .arg("-accept")
            .arg(format!("127.0.0.1:{}", address.port()))
            .arg("-cert")
            .arg(&server_certificate_path)
            .arg("-key")
            .arg(&server_key_path)
            .args(["-www", "-quiet", version_flag, "-naccept", "2"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("OpenSSL TLS test server should start");

        let mut ready = false;
        for _ in 0..100 {
            if child
                .try_wait()
                .expect("test server status should be readable")
                .is_some()
            {
                panic!("OpenSSL TLS test server exited before accepting connections");
            }
            if TcpStream::connect(address).is_ok() {
                ready = true;
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(ready, "OpenSSL TLS test server did not become ready");

        TestTlsServer {
            child,
            address,
            root_certificate_path,
            directory,
        }
    }

    async fn request_from_test_server_with_identity(
        server: &TestTlsServer,
        minimum: TlsMinimumVersion,
        hostname: &str,
        trust_test_ca: bool,
    ) -> Result<StatusCode, reqwest::Error> {
        let builder = http_client_builder(
            Duration::from_secs(5),
            "VRTc-Fetcher-TLS-Test/0.1",
            hostname,
            server.address,
            minimum,
        );

        let builder = if trust_test_ca {
            let certificate = reqwest::Certificate::from_pem(
                &fs::read(&server.root_certificate_path)
                    .expect("test root certificate should be readable"),
            )
            .expect("test certificate should parse");
            builder.add_root_certificate(certificate)
        } else {
            builder
        };

        let client = builder.build().expect("test client should build");
        client
            .get(format!("https://{hostname}:{}/", server.address.port()))
            .send()
            .await
            .map(|response| response.status())
    }

    async fn request_from_test_server(
        server: &TestTlsServer,
        minimum: TlsMinimumVersion,
    ) -> Result<StatusCode, reqwest::Error> {
        request_from_test_server_with_identity(server, minimum, "localhost", true).await
    }

    struct RecordingNetworkPolicy {
        address: SocketAddr,
        blocked_host: Option<String>,
        route_targets: Mutex<Vec<String>>,
        resolutions: Mutex<Vec<(String, u16)>>,
    }

    impl RecordingNetworkPolicy {
        fn new(address: SocketAddr, blocked_host: Option<String>) -> Self {
            Self {
                address,
                blocked_host,
                route_targets: Mutex::new(Vec::new()),
                resolutions: Mutex::new(Vec::new()),
            }
        }

        fn route_targets(&self) -> Vec<String> {
            self.route_targets.lock().unwrap().clone()
        }

        fn resolutions(&self) -> Vec<(String, u16)> {
            self.resolutions.lock().unwrap().clone()
        }
    }

    impl FetchNetworkPolicy for RecordingNetworkPolicy {
        fn plan_route(&self, raw_url: &str) -> Result<NetworkRoute, VrtCError> {
            self.route_targets.lock().unwrap().push(raw_url.to_owned());
            let url = Url::parse(raw_url).expect("Fetcher should plan only validated URLs");
            Ok(NetworkRoute {
                target_origin: url.origin().ascii_serialization(),
                mode: RouteMode::Direct,
                tls: TlsMinimumVersion::Tls12,
            })
        }

        async fn resolve_public(
            &self,
            hostname: &str,
            port: u16,
        ) -> Result<DnsResolution, VrtCError> {
            self.resolutions
                .lock()
                .unwrap()
                .push((hostname.to_owned(), port));
            if self.blocked_host.as_deref() == Some(hostname) {
                return Err(fetch_error(
                    "DNS_NON_PUBLIC_ADDRESS_BLOCKED",
                    "The test network policy rejected a non-public DNS answer set",
                    ErrorCategory::PolicyDenied,
                    false,
                ));
            }
            Ok(DnsResolution {
                hostname: hostname.to_ascii_lowercase(),
                port,
                addresses: vec![self.address],
            })
        }
    }

    fn read_http_request(stream: &mut TcpStream) -> String {
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("test HTTP read timeout should be configured");
        let mut request = Vec::new();
        let mut buffer = [0_u8; 1024];
        loop {
            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    request.extend_from_slice(&buffer[..read]);
                    if request.windows(4).any(|window| window == &b"\r\n\r\n"[..]) {
                        break;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => panic!("test HTTP request could not be read: {error}"),
            }
        }
        String::from_utf8_lossy(&request).into_owned()
    }

    fn start_two_hop_http_server() -> (SocketAddr, thread::JoinHandle<Vec<String>>) {
        let listener =
            TcpListener::bind(("127.0.0.1", 0)).expect("test HTTP port should be available");
        let address = listener
            .local_addr()
            .expect("test HTTP server address should be available");
        let location = format!("http://second.test:{}/final", address.port());
        let handle = thread::spawn(move || {
            let mut requests = Vec::new();
            for hop in 0..2 {
                let (mut stream, _) = listener
                    .accept()
                    .expect("test HTTP server should receive the expected request");
                requests.push(read_http_request(&mut stream));
                let response = if hop == 0 {
                    format!(
                        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_owned()
                };
                stream
                    .write_all(response.as_bytes())
                    .expect("test HTTP response should be written");
            }
            requests
        });
        (address, handle)
    }

    fn start_http_redirect_server() -> (SocketAddr, thread::JoinHandle<String>) {
        let listener =
            TcpListener::bind(("127.0.0.1", 0)).expect("test HTTP port should be available");
        let address = listener
            .local_addr()
            .expect("test HTTP server address should be available");
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener
                .accept()
                .expect("test HTTP server should receive one request");
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .expect("test HTTP read timeout should be configured");

            let mut request = Vec::new();
            let mut buffer = [0_u8; 1024];
            loop {
                match stream.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => {
                        request.extend_from_slice(&buffer[..read]);
                        if request.windows(4).any(|window| window == &b"\r\n\r\n"[..]) {
                            break;
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(error) => panic!("test HTTP request could not be read: {error}"),
                }
            }

            stream
                .write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: /final\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .expect("test HTTP redirect response should be written");
            String::from_utf8_lossy(&request).into_owned()
        });
        (address, handle)
    }

    #[tokio::test]
    async fn reqwest_client_does_not_automatically_follow_redirects() {
        let (address, request_handle) = start_http_redirect_server();
        let client = http_client_builder(
            Duration::from_secs(2),
            "VRTc-Fetcher-Redirect-Test/0.1",
            "redirect.test",
            address,
            TlsMinimumVersion::Tls12,
        )
        .build()
        .expect("test HTTP client should build");

        let response = client
            .get(format!("http://redirect.test:{}/start", address.port()))
            .send()
            .await
            .expect("the initial redirect response should be returned");

        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(
            response
                .headers()
                .get(LOCATION)
                .and_then(|value| value.to_str().ok()),
            Some("/final")
        );

        let request = request_handle
            .join()
            .expect("test HTTP server thread should complete");
        assert!(request.starts_with("GET /start HTTP/1.1"), "{request}");
        assert!(!request.contains("GET /final"), "{request}");
    }

    #[test]
    fn rejects_non_http_schemes_and_embedded_credentials() {
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("https://user:secret@example.org/").is_err());
    }

    #[test]
    fn rejects_non_standard_ports() {
        assert!(validate_url("https://example.org:8443/").is_err());
        assert!(validate_url("http://example.org/").is_ok());
    }

    #[test]
    fn resolves_relative_redirect_targets_against_the_current_url() {
        let current = Url::parse("https://example.org/articles/current").unwrap();
        let target = resolve_redirect_target(&current, "../next?lang=en").unwrap();

        assert_eq!(target.as_str(), "https://example.org/next?lang=en");
    }

    #[test]
    fn allows_cross_origin_http_to_https_redirects() {
        let current = Url::parse("http://example.org/start").unwrap();
        let target = resolve_redirect_target(&current, "https://cdn.example.net/assets").unwrap();

        assert_eq!(target.as_str(), "https://cdn.example.net/assets");
    }

    #[test]
    fn blocks_https_to_http_redirects() {
        let current = Url::parse("https://example.org/start").unwrap();
        let error = resolve_redirect_target(&current, "http://example.org/next").unwrap_err();

        assert_eq!(error.code, "HTTPS_DOWNGRADE_BLOCKED");
    }

    #[test]
    fn rejects_unsafe_redirect_targets() {
        let current = Url::parse("https://example.org/start").unwrap();
        let cases = [
            ("file:///etc/passwd", "UNSUPPORTED_FETCH_URL"),
            (
                "https://user:secret@example.org/private",
                "URL_CREDENTIALS_NOT_ALLOWED",
            ),
            ("https://example.org:8443/private", "FETCH_PORT_NOT_ALLOWED"),
        ];

        for (location, expected_code) in cases {
            let error = resolve_redirect_target(&current, location).unwrap_err();
            assert_eq!(error.code, expected_code, "location: {location}");
        }

        let error = resolve_redirect_target(&current, "http://[::1").unwrap_err();
        assert_eq!(error.code, "INVALID_REDIRECT_URL");
    }

    #[test]
    fn recognizes_only_supported_redirect_status_codes() {
        for status in [
            StatusCode::MOVED_PERMANENTLY,
            StatusCode::FOUND,
            StatusCode::SEE_OTHER,
            StatusCode::TEMPORARY_REDIRECT,
            StatusCode::PERMANENT_REDIRECT,
        ] {
            assert!(is_redirect(status), "status: {status}");
        }

        for status in [
            StatusCode::OK,
            StatusCode::BAD_REQUEST,
            StatusCode::NOT_FOUND,
        ] {
            assert!(!is_redirect(status), "status: {status}");
        }
    }

    #[test]
    fn network_tls_minimum_maps_to_reqwest_tls_versions() {
        assert_eq!(
            reqwest_tls_version(TlsMinimumVersion::Tls12),
            reqwest::tls::Version::TLS_1_2
        );
        assert_eq!(
            reqwest_tls_version(TlsMinimumVersion::Tls13),
            reqwest::tls::Version::TLS_1_3
        );
    }

    #[test]
    fn reqwest_client_accepts_both_supported_tls_minimums() {
        for minimum in [TlsMinimumVersion::Tls12, TlsMinimumVersion::Tls13] {
            Client::builder()
                .min_tls_version(reqwest_tls_version(minimum))
                .build()
                .expect("configured rustls TLS minimum should build");
        }
    }

    #[tokio::test]
    async fn minimum_tls_is_enforced_during_real_handshakes() {
        let tls12_server = start_tls_server("-tls1_2");
        assert_eq!(
            request_from_test_server(&tls12_server, TlsMinimumVersion::Tls12)
                .await
                .expect("TLS 1.2 handshake should succeed"),
            StatusCode::OK,
            "a TLS 1.2 minimum should accept a TLS 1.2 server"
        );
        drop(tls12_server);

        let tls12_server = start_tls_server("-tls1_2");
        assert!(
            request_from_test_server(&tls12_server, TlsMinimumVersion::Tls13)
                .await
                .is_err(),
            "a TLS 1.3 minimum must reject a TLS 1.2-only server"
        );
        drop(tls12_server);

        let tls13_server = start_tls_server("-tls1_3");
        assert_eq!(
            request_from_test_server(&tls13_server, TlsMinimumVersion::Tls13)
                .await
                .expect("TLS 1.3 handshake should succeed"),
            StatusCode::OK,
            "a TLS 1.3 minimum should accept a TLS 1.3 server"
        );
    }

    #[tokio::test]
    async fn certificate_and_hostname_validation_remain_enforced() {
        let untrusted_server = start_tls_server("-tls1_3");
        assert!(
            request_from_test_server_with_identity(
                &untrusted_server,
                TlsMinimumVersion::Tls13,
                "localhost",
                false,
            )
            .await
            .is_err(),
            "a valid TLS certificate from an untrusted test CA must be rejected"
        );
        drop(untrusted_server);

        let mismatched_hostname_server = start_tls_server("-tls1_3");
        assert!(
            request_from_test_server_with_identity(
                &mismatched_hostname_server,
                TlsMinimumVersion::Tls13,
                "wrong.localhost",
                true,
            )
            .await
            .is_err(),
            "a trusted certificate for localhost must not authenticate another hostname"
        );
    }

    #[tokio::test]
    async fn fetcher_replans_and_resolves_every_redirect_hop() {
        let (address, server) = start_two_hop_http_server();
        let port = address.port();
        let start_url = format!("http://first.test:{port}/start");
        let final_url = format!("http://second.test:{port}/final");
        let policy = RecordingNetworkPolicy::new(address, None);
        let fetcher = FetchEngine::new(FetchConfig::default()).unwrap();

        let response = fetcher
            .fetch_with_policy(&start_url, &policy, FetchPortPolicy::allow_test_port(port))
            .await
            .expect("both redirect hops should pass the test network policy");

        assert_eq!(response.status, StatusCode::OK.as_u16());
        assert_eq!(response.final_url, final_url);
        assert_eq!(response.redirect_chain, vec![final_url.clone()]);
        assert_eq!(response.body.as_slice(), b"ok");

        let requests = server.join().expect("test server should complete");
        assert!(
            requests[0].starts_with("GET /start HTTP/1.1"),
            "{requests:?}"
        );
        assert!(
            requests[1].starts_with("GET /final HTTP/1.1"),
            "{requests:?}"
        );
        assert_eq!(policy.route_targets(), vec![start_url, final_url]);
        assert_eq!(
            policy.resolutions(),
            vec![
                ("first.test".to_owned(), port),
                ("second.test".to_owned(), port),
            ]
        );
    }

    #[tokio::test]
    async fn fetcher_stops_before_requesting_a_redirect_rejected_by_network_policy() {
        let listener =
            TcpListener::bind(("127.0.0.1", 0)).expect("test HTTP port should be available");
        let address = listener
            .local_addr()
            .expect("test HTTP server address should be available");
        let port = address.port();
        let location = format!("http://blocked.test:{port}/private");
        let server = thread::spawn(move || {
            let (mut stream, _) = listener
                .accept()
                .expect("test server should receive the first-hop request");
            let request = read_http_request(&mut stream);
            let response = format!(
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream
                .write_all(response.as_bytes())
                .expect("test redirect response should be written");
            request
        });
        let start_url = format!("http://first.test:{port}/start");
        let blocked_url = format!("http://blocked.test:{port}/private");
        let policy = RecordingNetworkPolicy::new(address, Some("blocked.test".to_owned()));
        let fetcher = FetchEngine::new(FetchConfig::default()).unwrap();

        let error = fetcher
            .fetch_with_policy(&start_url, &policy, FetchPortPolicy::allow_test_port(port))
            .await
            .expect_err("the rejected second hop must fail closed");

        assert_eq!(error.code, "DNS_NON_PUBLIC_ADDRESS_BLOCKED");
        let request = server.join().expect("first-hop server should complete");
        assert!(request.starts_with("GET /start HTTP/1.1"), "{request}");
        assert_eq!(policy.route_targets(), vec![start_url, blocked_url]);
        assert_eq!(
            policy.resolutions(),
            vec![
                ("first.test".to_owned(), port),
                ("blocked.test".to_owned(), port),
            ]
        );
    }

    #[test]
    fn fetcher_accepts_the_runtime_network_engine() {
        let network = Arc::new(NetworkEngine::new(NetworkConfig::default()).unwrap());
        assert!(FetchEngine::with_network(FetchConfig::default(), network).is_ok());
    }
}
