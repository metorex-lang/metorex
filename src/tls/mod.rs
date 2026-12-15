//! TLS 1.0 to 1.3 and the cryptography under them, for OpenSSL::SSL.

pub mod certificate;
pub mod chacha20_poly1305;
pub mod connection;
pub mod crypto;
pub mod gcm;
pub mod session;
pub mod x25519;

pub use connection::{Connection, Progress, TlsError};
