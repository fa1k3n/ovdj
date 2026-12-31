//! The way to a box is encrypted (#664). Its certificate is its own, so no issuer is asked: the key in it is to be the one that OV DJ Desktop
//! remembers from when it paired.

use std::io::{Read, Result as Io, Write};
use std::net::TcpStream;
use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::ParsedCertificate;
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, Error, SignatureScheme, StreamOwned};
use sha2::{Digest, Sha256};

pub enum Way {
    Plain(TcpStream),
    Secure(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Way {
    pub fn tcp(&self) -> &TcpStream {
        match self {
            Way::Plain(s) => s,
            Way::Secure(s) => &s.sock,
        }
    }
}

impl Read for Way {
    fn read(&mut self, buf: &mut [u8]) -> Io<usize> {
        match self {
            Way::Plain(s) => s.read(buf),
            Way::Secure(s) => s.read(buf),
        }
    }
}

impl Write for Way {
    fn write(&mut self, buf: &[u8]) -> Io<usize> {
        match self {
            Way::Plain(s) => s.write(buf),
            Way::Secure(s) => s.write(buf),
        }
    }
    fn flush(&mut self) -> Io<()> {
        match self {
            Way::Plain(s) => s.flush(),
            Way::Secure(s) => s.flush(),
        }
    }
}

/// Encrypt, and only with whoever has `key`: SHA-256 of the public key in the certificate, as hex.
pub fn way(tcp: TcpStream, key: &str) -> Result<Way, String> {
    // ring, as in the engine. It is marked as old only for having nothing against quantum computers yet
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Known { key: key.to_string(), provider }))
        .with_no_client_auth();
    let name = ServerName::try_from("ovdj.local").expect("a name");
    let c = ClientConnection::new(Arc::new(config), name).map_err(|e| e.to_string())?;
    let mut s = StreamOwned::new(c, tcp);
    // now, so that nothing is said before it is known whose it is
    while s.conn.is_handshaking() {
        s.conn.complete_io(&mut s.sock).map_err(|e| e.to_string())?;
    }
    Ok(Way::Secure(Box::new(s)))
}

#[derive(Debug)]
struct Known {
    key: String,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Known {
    fn verify_server_cert(&self, c: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> {
        let key = ParsedCertificate::try_from(c)?.subject_public_key_info();
        let key: String = Sha256::digest(key.as_ref()).iter().map(|b| format!("{b:02x}")).collect();
        if key == self.key { Ok(ServerCertVerified::assertion()) } else { Err(Error::General("another key than the Engine this computer paired with".into())) }
    }
    // that it has the key, and not only the certificate
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}
