//! HTTP client abstraction for clank.sh.
//!
//! Provides a target-agnostic [`HttpClient`] trait with two implementations:
//! - [`NativeHttpClient`] — backed by `reqwest`, used on native targets
//! - [`WasiHttpClient`] — backed by `wstd`, used on `wasm32-wasip2`
//!
//! All call sites outside this crate interact only with the trait; no
//! `#[cfg(target_arch = "wasm32")]` guards appear outside this crate for
//! HTTP-related code.
//!
//! # Examples
//!
//! ```rust
//! use clank_http::{HttpClient, HttpRequest};
//!
//! fn accepts_client(_client: &dyn HttpClient) {
//!     // Consumers depend only on the trait; the concrete implementation
//!     // is selected at compile time via cfg in this crate.
//! }
//! ```

#![forbid(unsafe_code)]

#[cfg(test)]
test_r::enable!();

use std::{future::Future, pin::Pin};

use thiserror::Error;

/// An outbound HTTP request.
#[derive(Debug, Clone)]
pub struct HttpRequest {
    /// HTTP method (e.g. `"GET"`, `"POST"`).
    pub method: String,
    /// Target URL.
    pub url: String,
    /// Request headers as `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// Optional request body.
    pub body: Option<Vec<u8>>,
}

/// An HTTP response received from a remote server.
#[derive(Debug)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response headers as `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// Response body bytes.
    pub body: Vec<u8>,
}

/// Errors that can occur when sending an HTTP request.
#[derive(Debug, Error)]
pub enum HttpError {
    /// The request could not be sent due to a connection or transport failure.
    #[error("HTTP transport error: {0}")]
    Transport(String),

    /// The server returned a response that could not be parsed.
    #[error("HTTP response error: {0}")]
    Response(String),
}

/// Boxed future returned by [`HttpClient::send`].
pub type SendFuture<'a> =
    Pin<Box<dyn Future<Output = Result<HttpResponse, HttpError>> + Send + 'a>>;

/// Target-agnostic HTTP client.
///
/// Implemented by [`NativeHttpClient`] (native targets) and [`WasiHttpClient`]
/// (`wasm32-wasip2`). Consumers depend on this trait only; target-specific
/// code lives exclusively in this crate.
///
/// The return type uses a boxed future so the trait is dyn-compatible and
/// can be used as `Arc<dyn HttpClient>` or `&dyn HttpClient` at call sites.
///
/// # Errors
///
/// [`HttpClient::send`] returns [`HttpError`] when the request cannot be sent
/// or the response cannot be received.
pub trait HttpClient: Send + Sync {
    /// Send an HTTP request and return the response.
    ///
    /// # Errors
    ///
    /// Returns [`HttpError::Transport`] on connection or I/O failure.
    /// Returns [`HttpError::Response`] if the response cannot be parsed.
    fn send(&self, request: HttpRequest) -> SendFuture<'_>;
}

// ---------------------------------------------------------------------------
// Native implementation
// ---------------------------------------------------------------------------

/// HTTP client backed by `reqwest` for native (`aarch64`/`x86_64`) targets.
#[cfg(not(target_arch = "wasm32"))]
pub struct NativeHttpClient;

#[cfg(not(target_arch = "wasm32"))]
impl HttpClient for NativeHttpClient {
    fn send(&self, request: HttpRequest) -> SendFuture<'_> {
        Box::pin(async move {
            // Stub: native reqwest implementation to be completed in a future plan.
            Err(HttpError::Transport(format!(
                "NativeHttpClient not yet implemented (request to {})",
                request.url
            )))
        })
    }
}

// ---------------------------------------------------------------------------
// WASM implementation
// ---------------------------------------------------------------------------

/// HTTP client backed by `wstd` for `wasm32-wasip2` targets.
#[cfg(target_arch = "wasm32")]
pub struct WasiHttpClient;

#[cfg(target_arch = "wasm32")]
impl HttpClient for WasiHttpClient {
    fn send(&self, request: HttpRequest) -> SendFuture<'_> {
        Box::pin(async move {
            // Stub: wstd implementation to be completed in a future plan.
            Err(HttpError::Transport(format!(
                "WasiHttpClient not yet implemented (request to {})",
                request.url
            )))
        })
    }
}
