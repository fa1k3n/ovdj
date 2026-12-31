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
    fn verify_server_cert(
        &self,
        c: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let key = ParsedCertificate::try_from(c)?.subject_public_key_info();
        let key: String = Sha256::digest(key.as_ref()).iter().map(|b| format!("{b:02x}")).collect();
        if key == self.key {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(Error::General("another key than the Engine this computer paired with".into()))
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::pki_types::PrivateKeyDer;
    use rustls::pki_types::pem::PemObject;
    use rustls::{ServerConfig, ServerConnection};
    use std::net::TcpListener;

    // of clients/qt/tests/boxkeys.h, made for these tests only
    const CERTIFICATE: &str = "-----BEGIN CERTIFICATE-----\nMIIBWzCCAQCgAwIBAgIBATAKBggqhkjOPQQDAjAQMQ4wDAYDVQQDDAVPViBESjAg\nFw0yNjEyMzEwNjM3MjJaGA8yMTI2MTIwNzA2MzcyMlowEDEOMAwGA1UEAwwFT1Yg\nREowWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAATugr4aXUC037aSu8d0R4GmnXZ0\n4EFEQoeOS6Ob5WOq5tglACKk9riqtnBKS10Fzpo2mMt85kbFrh1gBbrthtjoo0kw\nRzAdBgNVHQ4EFgQUVDVWk+dmCaHMmbFthOvvqGrCVWAwDwYDVR0TAQH/BAUwAwEB\n/zAVBgNVHREEDjAMggpvdmRqLmxvY2FsMAoGCCqGSM49BAMCA0kAMEYCIQDX7qGI\nUb1BTCx5B7qQ9Y5qYSbch0NoZOMoSWyM51XeMgIhAMN6diL7vWO7wQT6xvr/T5US\nO+bloXN2nJtLjFFNtFUO\n-----END CERTIFICATE-----";
    const KEY: &str = "-----BEGIN PRIVATE KEY-----\nMIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg3fz9GflqbB5cHhbw\n8W4hyS3XGjlbe9JQM1pEsdU9vpChRANCAATugr4aXUC037aSu8d0R4GmnXZ04EFE\nQoeOS6Ob5WOq5tglACKk9riqtnBKS10Fzpo2mMt85kbFrh1gBbrthtjo\n-----END PRIVATE KEY-----";
    const IS: &str = "ff462ff6a38883a4a56826f922b82300d11f4071837a96c17e406a9b9fadbe05";

    /// Requirements: DC-188.
    #[test]
    fn the_sound_goes_encrypted_and_only_to_the_box_with_the_key() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let config = ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions().unwrap().with_no_client_auth();
            let certificate = CertificateDer::from_pem_slice(CERTIFICATE.as_bytes()).unwrap();
            let config = Arc::new(config.with_single_cert(vec![certificate], PrivateKeyDer::from_pem_slice(KEY.as_bytes()).unwrap()).unwrap());
            // what each of the two connections said
            [(); 2].map(|()| {
                let mut s = StreamOwned::new(ServerConnection::new(config.clone()).unwrap(), l.accept().unwrap().0);
                let mut said = [0u8; 5];
                s.read_exact(&mut said).ok().map(|()| said)
            })
        });
        let mut w = way(TcpStream::connect(at).unwrap(), IS).unwrap();
        w.write_all(b"token").unwrap();
        w.flush().unwrap();
        let other = way(TcpStream::connect(at).unwrap(), &IS.replace('f', "0"));
        assert!(other.err().is_some_and(|e| e.contains("another key")));
        assert_eq!(server.join().unwrap(), [Some(*b"token"), None]);
    }
}
