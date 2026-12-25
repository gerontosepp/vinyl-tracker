pub use vinyl_mcp::tls::{ensure_crypto_provider, http_client_builder};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ensure_crypto_provider_is_idempotent_and_installs_a_default() {
        ensure_crypto_provider();
        ensure_crypto_provider();
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());
    }

    #[test]
    fn test_http_client_builds_after_provider_install() {
        http_client_builder()
            .build()
            .expect("A client must build once the provider is installed");
    }
}
