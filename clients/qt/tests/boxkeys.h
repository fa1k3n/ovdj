#pragma once
#include <QSslCertificate>
#include <QSslConfiguration>
#include <QSslKey>
#include <QSslSocket>

/// A box's keys and certificates (#664), made for these tests only: One is Renewed later, with the same key, and Other has another key.
static const char *OneKey = R"(-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg3fz9GflqbB5cHhbw
8W4hyS3XGjlbe9JQM1pEsdU9vpChRANCAATugr4aXUC037aSu8d0R4GmnXZ04EFE
QoeOS6Ob5WOq5tglACKk9riqtnBKS10Fzpo2mMt85kbFrh1gBbrthtjo
-----END PRIVATE KEY-----)";
static const char *OtherKey = R"(-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgeyrVocV4Bas6TUcc
24Yor6br+j7wdkQtZwR7uP2haZ2hRANCAAR/OrDcrfWVW1jsPglqr8aU1N21SwvD
g/3PU5PdSRzpjAsrq/a6/rV3SWnz/iht9SjC+rHFuB0mJOw2tb8Zto1d
-----END PRIVATE KEY-----)";
static const char *One = R"(-----BEGIN CERTIFICATE-----
MIIBWzCCAQCgAwIBAgIBATAKBggqhkjOPQQDAjAQMQ4wDAYDVQQDDAVPViBESjAg
Fw0yNjEyMzEwNjM3MjJaGA8yMTI2MTIwNzA2MzcyMlowEDEOMAwGA1UEAwwFT1Yg
REowWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAATugr4aXUC037aSu8d0R4GmnXZ0
4EFEQoeOS6Ob5WOq5tglACKk9riqtnBKS10Fzpo2mMt85kbFrh1gBbrthtjoo0kw
RzAdBgNVHQ4EFgQUVDVWk+dmCaHMmbFthOvvqGrCVWAwDwYDVR0TAQH/BAUwAwEB
/zAVBgNVHREEDjAMggpvdmRqLmxvY2FsMAoGCCqGSM49BAMCA0kAMEYCIQDX7qGI
Ub1BTCx5B7qQ9Y5qYSbch0NoZOMoSWyM51XeMgIhAMN6diL7vWO7wQT6xvr/T5US
O+bloXN2nJtLjFFNtFUO
-----END CERTIFICATE-----)";
static const char *Renewed = R"(-----BEGIN CERTIFICATE-----
MIIBWjCCAQCgAwIBAgIBAjAKBggqhkjOPQQDAjAQMQ4wDAYDVQQDDAVPViBESjAg
Fw0yNjEyMzEwNjM3MjJaGA8yMTI2MTIwNzA2MzcyMlowEDEOMAwGA1UEAwwFT1Yg
REowWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAATugr4aXUC037aSu8d0R4GmnXZ0
4EFEQoeOS6Ob5WOq5tglACKk9riqtnBKS10Fzpo2mMt85kbFrh1gBbrthtjoo0kw
RzAdBgNVHQ4EFgQUVDVWk+dmCaHMmbFthOvvqGrCVWAwDwYDVR0TAQH/BAUwAwEB
/zAVBgNVHREEDjAMggpvdmRqLmxvY2FsMAoGCCqGSM49BAMCA0gAMEUCIQC4RHK/
2R3VjtUK2jiEteYfEQTN5SRSuCv53H4E70+dVAIgRdBW/YjiYm4bktBJ2s+i3U3Y
2T5TKXEwUUjGdrq73/A=
-----END CERTIFICATE-----)";
static const char *Other = R"(-----BEGIN CERTIFICATE-----
MIIBWTCCAQCgAwIBAgIBAzAKBggqhkjOPQQDAjAQMQ4wDAYDVQQDDAVPViBESjAg
Fw0yNjEyMzEwNjM3MjJaGA8yMTI2MTIwNzA2MzcyMlowEDEOMAwGA1UEAwwFT1Yg
REowWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAAR/OrDcrfWVW1jsPglqr8aU1N21
SwvDg/3PU5PdSRzpjAsrq/a6/rV3SWnz/iht9SjC+rHFuB0mJOw2tb8Zto1do0kw
RzAdBgNVHQ4EFgQUI/gxsvHwO4lhBegRMIIQUM/wliIwDwYDVR0TAQH/BAUwAwEB
/zAVBgNVHREEDjAMggpvdmRqLmxvY2FsMAoGCCqGSM49BAMCA0cAMEQCIAyHMOAy
zJF1x+UcRVMqOy5va8E8d6OnSCItFKswaemYAiBqL+94q9T3xPbRuYTFiU4k2fug
9qpPBDWt4I3ubvgEMw==
-----END CERTIFICATE-----)";

/// What a server is, that is a box with these.
inline QSslConfiguration boxOf(const char *certificate, const char *key) {
    QSslConfiguration c = QSslConfiguration::defaultConfiguration();
    c.setLocalCertificate(QSslCertificate(QByteArray(certificate)));
    c.setPrivateKey(QSslKey(QByteArray(key), QSsl::Ec));
    c.setPeerVerifyMode(QSslSocket::VerifyNone);
    return c;
}
