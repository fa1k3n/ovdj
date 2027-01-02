#include "ovcpclient.h"
#include "language.h"
#include "ovcpline.h"

#include <utility>
#include <QCryptographicHash>
#include <QElapsedTimer>
#include <QHostAddress>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QDeadlineTimer>
#include <QSignalBlocker>
#include <QHostInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QRandomGenerator>
#include <QRegularExpression>
#include <QSaveFile>
#include <QSslCertificate>
#include <algorithm>
#ifdef Q_OS_WIN
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <winsock2.h>
#else
#include <sys/socket.h>
#endif

/// Where a box takes encrypted connections (#664), beside 5270.
static constexpr quint16 SecurePort = 5273;
/// How long one may take to agree on the encryption: where it may be that there is none, and where there is.
static constexpr int AgreeMs = 2500, SureMs = 10000;
/// For how long a PIN without an answer is asked with again: a little less than the minute that Engine remembers its answer.
static constexpr qint64 AskAgainMs = 55000;

/// A keepalive is not anybody's press: it is never late.
static constexpr qint64 NoPress = -1;

static bool isStreaming(const QString &clip) { return clip.startsWith("spotify:"); }

void OvcpFramer::reset() {
    m_want = Head;
    m_cur = OvcpMessage();
}

bool OvcpFramer::feed(const QString &line, OvcpMessage *out) {
    if (m_want == One || (m_want == List && !line.isEmpty())) {
        m_cur.body << line;
        if (m_want == List)
            return false;
    } else if (m_want == Head) {
        m_cur = OvcpMessage();
        QStringList w = line.split(' ', Qt::SkipEmptyParts);
        if (w.size() >= 3 && w[0] == "RES") {
            m_cur.req = w[1];
            w = w.mid(2);
        }
        m_cur.head = w.join(' ');
        bool isCode = false;
        const int code = w.isEmpty() || w[0].size() != 3 ? 0 : w[0].toInt(&isCode);
        if (!isCode) {
            m_cur.head = line;
            m_cur.req.clear();
            *out = m_cur;
            return true;
        }
        m_cur.code = code;
        m_cur.kind = code == 101 ? OvcpMessage::Event : OvcpMessage::Reply;
        const QString n = w.value(1);
        if (code == 101 || (n != "OK" && n != "ERROR" && n != "FAILED"))
            m_cur.name = n;
        m_want = code == 200 ? List : (code == 101 || code == 201 || code == 400) ? One : Head;
        if (m_want != Head)
            return false;
    }
    // a 200's empty end line, the one line of a 101/201/400, or a reply of one line
    m_want = Head;
    *out = m_cur;
    return true;
}

OvcpClient::OvcpClient(QObject *parent) : QObject(parent), m_name(defaultName()) {
    m_reqPrefix = QString::number(QDateTime::currentMSecsSinceEpoch(), 36) + QString::number(QRandomGenerator::global()->bounded(36 * 36), 36);
    setAddress(QString("127.0.0.1:%1").arg(DefaultPort));
    m_retry.setSingleShot(true);
    connect(&m_retry, &QTimer::timeout, this, &OvcpClient::open);
    m_ping.setInterval(5000);
    m_pairClosed.setSingleShot(true);
    m_pairClosed.setInterval(5 * 60 * 1000);
    connect(&m_pairClosed, &QTimer::timeout, this, &OvcpClient::pairClosedChanged);
    m_factsSoon.setSingleShot(true);
    m_factsSoon.setInterval(1000);
    connect(&m_factsSoon, &QTimer::timeout, this, &OvcpClient::factsChanged);
    connect(&m_ping, &QTimer::timeout, this, &OvcpClient::keepalive);
    m_clock.start();
    setLate(m_lateMs);
    connect(&m_check, &QTimer::timeout, this, &OvcpClient::checkSent);
    connect(&m_socket, &QSslSocket::connected, this, [this] {
        if (!m_secure)
            onConnected();
    });
    // no issuer stands behind a box's own certificate: onEncrypted() looks at its key, before anything is sent
    connect(&m_socket, &QSslSocket::sslErrors, this, [this] { m_socket.ignoreSslErrors(); });
    connect(&m_socket, &QSslSocket::encrypted, this, &OvcpClient::onEncrypted);
    connect(&m_socket, &QSslSocket::disconnected, this, &OvcpClient::onLost);
    connect(&m_socket, &QSslSocket::errorOccurred, this, [this] {
        if (m_socket.state() != QAbstractSocket::ConnectedState)
            onLost();
    });
    connect(&m_socket, &QSslSocket::readyRead, this, &OvcpClient::onReadyRead);
    m_agree.setSingleShot(true);
    connect(&m_agree, &QTimer::timeout, this, [this] {
        m_socket.abort();
        onLost();
    });
    m_more.setSingleShot(true);
    connect(&m_more, &QTimer::timeout, this, &OvcpClient::onReadyRead);
}

OvcpClient::~OvcpClient() {
    // the socket goes last: it must not call back into what is already gone
    m_running = false;
    m_socket.disconnect(this);
    leave();
}

void OvcpClient::leave() {
    // The last command (the music up again after Announce, SD-20) reaches the server first: closing with answers unread, or
    // abort(), resets the connection, and Windows then throws away what the server has not read yet. So a last PING's answer
    // is waited for, as the server answers in order; not for long, as it may be gone. Nobody hears of what comes meanwhile.
    if (m_socket.state() == QAbstractSocket::ConnectedState && !m_pending.isEmpty()) {
        const QSignalBlocker quiet(m_socket);
        const QByteArray last = nextReq().toUtf8();
        m_socket.write("REQ " + last + " PING\r\n");
        QByteArray got;
        const QDeadlineTimer until(500);
        while (!got.contains("RES " + last + ' ') && m_socket.waitForReadyRead(int(until.remainingTime())))
            got += m_socket.readAll();
        m_socket.disconnectFromHost();
        if (m_socket.state() != QAbstractSocket::UnconnectedState)
            m_socket.waitForDisconnected(100);
    }
    m_socket.abort();
}

QString OvcpClient::defaultName() {
    QString host = QHostInfo::localHostName().section('.', 0, 0).toLower();
    host.removeIf([](QChar c) { return !(c.isLetterOrNumber() || c == '-' || c == '_'); });
    return "desktop-" + (host.isEmpty() ? QString("local") : host);
}

void OvcpClient::setAddress(const QString &address) {
    QString host;
    quint16 port;
    if (!Util::parseAddress(address, &host, &port))
        return;
    const QString a = QString("%1:%2").arg(host).arg(port);
    if (a == m_address)
        return;
    m_address = a;
    m_host = host;
    m_port = port;
    m_second = false;
    setStranger(false);
    emit addressChanged();
    if (m_running) {
        m_socket.abort();
        onLost();
        m_retry.stop();
        open();
    }
}

void OvcpClient::setName(const QString &name) {
    if (name.isEmpty() || name == m_name)
        return;
    m_name = name;
    emit addressChanged();
}

void OvcpClient::start() {
    m_running = true;
    open();
}

void OvcpClient::stop() {
    m_running = false;
    m_retry.stop();
    leave();
    onLost();
}

void OvcpClient::tryNow() {
    if (!m_running || m_connected)
        return;
    m_socket.abort();
    m_retry.stop();
    open();
}

void OvcpClient::open() {
    if (!m_running || m_socket.state() != QAbstractSocket::UnconnectedState)
        return;
    m_framer.reset();
    bool sure = false;
    const quint16 port = securePort(&sure);
    // what this computer was let in with in plain text is an engine that is no box, or a box from before #664, which can be updated from here
    const bool plainFirst = m_plainBefore == m_address || (paired() && !known().contains("key"));
    m_secure = port && (sure || plainFirst == m_second);
    if (!m_secure) {
        m_socket.connectToHost(m_host, m_port);
        return;
    }
    m_agree.start(sure ? SureMs : AgreeMs);
    m_socket.connectToHostEncrypted(m_host, port);
}

quint16 OvcpClient::securePort(bool *sure) const {
    const QHostAddress at(m_host);
    *sure = false;
    if (!m_elsewhere && (at.isLoopback() || m_host == "localhost"))
        return 0; // on this computer nobody listens in
    const auto remembered = quint16(known().value("secure").toInt()), said = m_said.value(m_address);
    *sure = remembered || said || m_port == SecurePort;
    return remembered ? remembered : said ? said : m_port == DefaultPort || m_port == SecurePort ? SecurePort : 0;
}

QString OvcpClient::keyOf(const QByteArray &der) {
    // Certificate { tbsCertificate { [0] version, serial, signature, issuer, validity, subject, subjectPublicKeyInfo, … } … }
    qsizetype at = 0;
    /// The next part from `at`: where its content begins, and it ends; false when it is not whole.
    const auto part = [&](qsizetype *begin, qsizetype *end) {
        if (at + 2 > der.size())
            return false;
        qsizetype i = at + 1, n = quint8(der[i++]);
        if (n & 0x80) {
            int more = int(n & 0x7f);
            if (more < 1 || more > 4 || i + more > der.size())
                return false;
            for (n = 0; more--;)
                n = n << 8 | quint8(der[i++]);
        }
        *begin = i;
        *end = i + n;
        return *end <= der.size();
    };
    qsizetype begin, end;
    for (int into = 0; into < 2; ++into) {
        if (!part(&begin, &end))
            return {};
        at = begin;
    }
    if (at < der.size() && quint8(der[at]) == 0xa0) {
        if (!part(&begin, &end))
            return {};
        at = end;
    }
    for (int past = 0; past < 5; ++past) {
        if (!part(&begin, &end))
            return {};
        at = end;
    }
    if (!part(&begin, &end))
        return {};
    return QString::fromLatin1(QCryptographicHash::hash(der.sliced(at, end - at), QCryptographicHash::Sha256).toHex());
}

void OvcpClient::onEncrypted() {
    m_key = keyOf(m_socket.peerCertificate().toDer());
    const QString mine = known().value("key").toString();
    if (m_key.isEmpty() || (!mine.isEmpty() && mine != m_key)) {
        emit notice(tr("%1 has another key than the Engine this computer paired with: nothing is sent").arg(m_address));
        setStranger(true);
        m_socket.abort();
        onLost();
        return;
    }
    setStranger(false);
    onConnected();
}

void OvcpClient::setStranger(bool on) {
    if (std::exchange(m_stranger, on) != on)
        emit strangerChanged();
}

void OvcpClient::acceptStranger() {
    if (!m_stranger)
        return;
    // still never in plain text
    m_said[m_address] = quint16(known().value("secure").toInt(SecurePort));
    m_pairings.remove(m_address);
    keepPairings();
    setStranger(false);
    emit accessChanged();
    tryNow();
}

void OvcpClient::setKeepalive(int everyMs, int deadMs) {
    m_ping.setInterval(everyMs);
    m_deadMs = deadMs;
}

void OvcpClient::keepalive() {
    if (!m_connected)
        return;
    if (!m_pingReq.isEmpty()) {
        if (QDateTime::currentMSecsSinceEpoch() - m_pingSent >= m_deadMs) {
            // no reply: the server, or the way to it, is gone
            giveUp(m_deadMs);
        }
        return;
    }
    ping();
}

void OvcpClient::ping() {
    m_pingSent = QDateTime::currentMSecsSinceEpoch();
    m_pingReq = send("PING", [this](const OvcpMessage &) { m_pingReq.clear(); }, true);
}

void OvcpClient::setLate(int ms) {
    m_lateMs = ms;
    m_check.setInterval(std::max(ms / 12, 10));
}

void OvcpClient::checkSent() {
    // since when the first press on its way is
    const auto since = [this] {
        const auto at = std::ranges::find_if(m_onTheWay, [](const auto &l) { return l.second != NoPress; });
        return at == m_onTheWay.end() ? NoPress : at->second;
    };
    const auto silent = [&] { return since() == NoPress ? 0 : m_clock.elapsed() - std::max(since(), m_heard); };
    if (silent() >= m_lateMs) {
        // this program may have been busy, with the reply waiting: that is no silence
        m_socket.waitForReadyRead(0);
        if (m_connected && silent() >= m_lateMs)
            giveUp(m_lateMs);
        return;
    }
    if (since() == NoPress)
        m_check.stop();
    else if (m_pingReq.isEmpty() && m_clock.elapsed() - since() >= m_lateMs / 3)
        ping(); // some replies take their time, and a PING's does not
}

void OvcpClient::giveUp(int silentMs) {
    emit notice(tr("no reply from %1 for %2 s: connecting again").arg(m_address).arg(silentMs / 1000.0));
    // Closed as usual, the system goes on sending what was pressed, also after this program let go of it: a goal's song would
    // start when the network is back, in the middle of the game (#608). With no time to linger it is thrown away.
    linger l{};
    l.l_onoff = 1;
    setsockopt(m_socket.socketDescriptor(), SOL_SOCKET, SO_LINGER, reinterpret_cast<const char *>(&l), sizeof l);
    m_socket.abort();
    onLost();
}

void OvcpClient::onConnected() {
    m_backoff = 500;
    m_agree.stop();
    m_second = false;
    m_plainBefore = m_secure ? QString() : m_address;
    m_secureWeb = 0;
    m_connected = true;
    m_pingReq.clear();
    m_ping.start();
    emit notice(tr("connected to %1").arg(m_address));
    emit connectedChanged();
    m_begun = false;
    hello();
}

/// Says who this is, with the token this server gave; then begins, unless the PIN is asked for first.
void OvcpClient::hello() {
    const QJsonObject p = known();
    // one that was given in plain text is not for an encrypted connection, nor the other way
    const QString token = p.contains("key") == m_secure ? p.value("token").toString() : QString();
    request("HELLO " + Protocol + " " + OvcpLine::quote(token.isEmpty() ? m_name : p.value("name").toString()) + (token.isEmpty() ? QString() : " TOKEN " + token),
            [this, token](const OvcpMessage &m) {
                if (m.code == 503 && !token.isEmpty()) {
                    // the server has forgotten this computer
                    setPairing({}, {});
                    hello();
                    return;
                }
                const QJsonObject secure = m.ok() ? m.json().value("secure").toObject() : QJsonObject();
                m_secureWeb = quint16(secure.value("web").toInt());
                if (const auto port = quint16(secure.value("ovcp").toInt()); port && !m_secure) {
                    m_said[m_address] = port;
                    if (bool sure; securePort(&sure)) {
                        // a box: nothing more in plain text, least of all the PIN
                        m_socket.abort();
                        onLost();
                        tryNow();
                        return;
                    }
                }
                const QString a = m.ok() ? m.json().value("access").toString() : QString();
                const QJsonValue password = m.ok() ? m.json().value("password") : QJsonValue();
                m_lends = password.isBool();
                const bool took = std::exchange(m_takesPassword, password.toBool() || (m.ok() && m.json().value("users").toBool()));
                m_soundPort = quint16(m.ok() ? m.json().value("sound").toInt() : 0);
                setRights(a.isEmpty() ? "full" : a, m.ok() ? m.json() : QJsonObject());
                if (took != m_takesPassword)
                    emit accessChanged();
                if (m_access != "none")
                    begin();
                else if (const Asked &a = m_askedIn; !a.req.isEmpty() && !m_pending.contains(a.req)) {
                    if (mayAskAgain())
                        sendPin();
                    else
                        m_askedIn = {};
                }
            });
}

void OvcpClient::setAccess(const QString &access, const QString &error) {
    if (access == m_access && error == m_pairError)
        return;
    m_access = access;
    m_pairError = error;
    if (access == "full" || access == "readonly")
        m_before = m_address;
    if (access != "none")
        openPairing();
    emit accessChanged();
}

void OvcpClient::setRights(const QString &access, const QJsonObject &said) {
    QString role = said.value("role").toString();
    if (role.isEmpty()) // a server from before the roles: full access was for everything but the list of what was played
        role = access == "full" ? "admin" : access == "readonly" ? "viewer" : "";
    const bool admin = said.value("admin").toBool() || (said.contains("role") && role == "admin");
    const QString user = said.value("user").toString();
    const bool same = access == m_access && m_pairError.isEmpty(), other = role != m_role || admin != m_admin || user != m_user;
    m_user = user;
    m_role = role;
    m_hasRoles = said.contains("role");
    m_admin = admin;
    setAccess(access);
    if (same && other)
        emit accessChanged();
}

bool OvcpClient::may(const QString &least) const {
    static const QStringList all{"viewer", "volunteer", "dj", "admin"};
    return all.indexOf(m_role) >= all.indexOf(least);
}

void OvcpClient::setAdmin(bool on) {
    if (std::exchange(m_admin, on) != on)
        emit accessChanged();
}

void OvcpClient::setPairingFile(const QString &path) {
    m_pairFile = path;
    QFile f(path);
    if (f.open(QIODevice::ReadOnly))
        m_pairings = QJsonDocument::fromJson(f.readAll()).object();
}

void OvcpClient::setPairing(const QString &name, const QString &token) {
    QJsonObject p;
    if (!token.isEmpty())
        p = {{"name", name}, {"token", token}};
    if (m_secure && m_connected) {
        // also when the box has forgotten this computer: it is the same box
        p["key"] = m_key;
        bool sure;
        p["secure"] = securePort(&sure);
    }
    if (p.isEmpty())
        m_pairings.remove(m_address);
    else
        m_pairings[m_address] = p;
    keepPairings();
    emit accessChanged();
}

void OvcpClient::keepPairings() {
    if (!m_pairFile.isEmpty()) {
        QDir().mkpath(QFileInfo(m_pairFile).path());
        QSaveFile f(m_pairFile);
        if (!f.open(QIODevice::WriteOnly) || !f.setPermissions(QFile::ReadOwner | QFile::WriteOwner) || f.write(QJsonDocument(m_pairings).toJson()) < 0 || !f.commit())
            emit notice(tr("the pairing could not be kept: %1").arg(f.errorString()));
    }
}

void OvcpClient::pair(const QString &pin) {
    static const QRegularExpression six("^[0-9]{6}$");
    const QString p = QString(pin).remove(' ');
    const auto refused = [this](const QString &why) {
        setAccess(m_access, why);
        emit pairRefused();
    };
    if (!six.match(p).hasMatch())
        return refused(tr("The PIN has 6 digits."));
    const QString line = "PAIR " + p + " " + OvcpLine::quote(m_name);
    // the same once more, while it has no answer: with the same ID, or it would be a PIN that is spent
    if (m_askedIn.line == line && mayAskAgain()) {
        if (!m_pending.contains(m_askedIn.req) && !sendPin())
            refused(tr("Not connected."));
        return;
    }
    // long and random: whoever has it is told the token again
    QString req;
    for (int i = 0; i < 4; ++i)
        req += QString("%1").arg(QRandomGenerator::system()->generate(), 8, 16, QChar('0'));
    m_askedIn = {line, req, m_address, m_secure ? m_key : QString(), m_secure, m_clock.elapsed()};
    if (!sendPin()) {
        m_askedIn = {};
        refused(tr("Not connected."));
    }
}

/// Only of the very one that the PIN was written for: another may have come between.
bool OvcpClient::mayAskAgain() const {
    const Asked &a = m_askedIn;
    return !a.req.isEmpty() && a.address == m_address && a.secure == m_secure && a.key == (m_secure ? m_key : QString()) && m_clock.elapsed() - a.at < AskAgainMs;
}

/// The connection may end before the answer is there. Then the PIN is spent and this computer has no token, so the same is asked again on the
/// next connection: Engine knows its REQ, and gives the same answer for a minute (RP-245).
bool OvcpClient::sendPin() {
    const auto refused = [this](const QString &why) {
        setAccess(m_access, why);
        emit pairRefused();
    };
    // the token in the reply is kept in handle(), so also after a PAIR from the terminal
    return !request("REQ " + m_askedIn.req + " " + m_askedIn.line, [this, refused, req = m_askedIn.req](const OvcpMessage &m) {
        if (m_askedIn.req == req) // not another that was written meanwhile
            m_askedIn = {};
        if (m.code == 503) {
            m_pairClosed.start();
            refused(tr("Too many wrong PINs. Pairing is closed for a while, at most an hour: a device that is in shows how long."));
            emit pairClosedChanged();
        } else if (!m.ok())
            refused(tr("Wrong PIN. Look again: it changes every 5 minutes and after each pairing."));
    }).isEmpty();
}

void OvcpClient::pairByPassword(const QString &password, const QString &user) {
    const auto refused = [this](const QString &why) {
        setAccess(m_access, why);
        emit pairRefused();
    };
    // that is a port of OV DJ Desktop's own, and never in plain text
    if (!m_secure)
        return refused(tr("Not connected."));
    const QString id = request("PAIR PASSWORD " + OvcpLine::quote(password) + " " + OvcpLine::quote(paired() ? pairedName() : m_name) +
                                   (user.isEmpty() ? QString() : " USER " + OvcpLine::quote(user)),
                               [refused, user](const OvcpMessage &m) {
        if (m.code == 503)
            refused(tr("Too many wrong passwords. It is closed for a while, at most an hour. A PIN still works."));
        else if (m.refusal == "refused.last_admin") {
            const QString why = OvcpLine::refusalReason(m.head);
            refused(why.at(0).toUpper() + why.mid(1) + ".");
        } else if (!m.ok())
            refused(user.isEmpty() ? tr("Wrong password.") : tr("Wrong name or password."));
    });
    if (id.isEmpty())
        refused(tr("Not connected."));
}

/// A PIN may be tried again: with another server, or with this one when it has been away.
void OvcpClient::openPairing() {
    if (!m_pairClosed.isActive())
        return;
    m_pairClosed.stop();
    emit pairClosedChanged();
}

void OvcpClient::unpair(const Callback &refused) {
    if (!paired())
        return;
    const QString id = request("UNPAIR " + OvcpLine::quote(pairedName()), [this, refused](const OvcpMessage &m) {
        if (m.code != 403)
            return setPairing({}, {});
        // the only Admin stays one (#846): without its token it would come back as less
        if (refused)
            refused(m);
    });
    if (id.isEmpty())
        setPairing({}, {});
}

void OvcpClient::askPin(const QString &role) {
    request(m_hasRoles && !role.isEmpty() ? "PAIR ROLE " + role.toUpper() : QString("PAIR"), [this, n = ++m_pinAsked](const OvcpMessage &m) {
        if (!m.ok() || n != m_pinAsked)
            return; // or it is for another role now
        m_pin = {{"pin", m.json().value("pin").toString()}, {"minutes", (m.json().value("seconds").toInt() + 59) / 60}};
        emit pinChanged();
    });
}

void OvcpClient::hidePin() {
    ++m_pinAsked;
    m_pin.clear();
    emit pinChanged();
}

/// The state, the clips and the sessions, once the server lets this computer have them.
void OvcpClient::begin() {
    if (std::exchange(m_begun, true))
        return;
    askState();
    refreshClips();
    refreshSessions();
    m_asked.clear();
    m_tracksAsking = false;
    refreshTracks();
    // refusals with their message's ID (#259); a server without it says 400, and goes on in words
    request("MESSAGES IDS");
}

void OvcpClient::askState() {
    if (!m_begun)
        return;
    request("SUBSCRIBE", [this](const OvcpMessage &m) {
        if (m.code != 201)
            return;
        m_state = m.json();
        m_state.remove("seq");
        m_state.remove("rev");
        emit stateChanged();
        emit subscribed(m_state);
        if (m_listen)
            request("SUBSCRIBE SPECTRUM"); // its reply is the state again, which is here already
    });
}

void OvcpClient::onLost() {
    m_agree.stop();
    m_ping.stop();
    m_check.stop();
    m_onTheWay.clear();
    m_pingReq.clear();
    m_pending.clear();
    m_framer.reset();
    const bool was = m_connected;
    if (m_connected) {
        m_connected = false;
        emit notice(tr("lost the connection to %1").arg(m_address));
        m_soundPort = 0;
        setRights({}, {});
        if (!m_pin.isEmpty())
            hidePin();
        emit connectedChanged();
    }
    if (m_running && !m_retry.isActive()) {
        bool sure = false;
        if (!was && securePort(&sure) && !sure) {
            m_second = !m_second;
            if (m_second) { // the other way at once
                m_retry.start(0);
                return;
            }
        }
        m_retry.start(m_backoff);
        m_backoff = std::min(m_backoff * 2, 5000);
    }
}

void OvcpClient::listen() {
    if (!std::exchange(m_listen, true) && m_connected)
        request("SUBSCRIBE SPECTRUM");
}

QString OvcpClient::nextReq() { return QString("%1-%2").arg(m_reqPrefix).arg(++m_reqCount); }

QString OvcpClient::request(const QString &line, Callback done) { return send(line, std::move(done), false); }

QString OvcpClient::send(const QString &line, Callback done, bool keepalive) {
    const QString text = line.trimmed();
    if (text.isEmpty())
        return {};
    if (!m_connected) {
        emit notice(tr("not connected to %1: not sent").arg(m_address));
        return {};
    }
    QString req, rest = text;
    const QStringList w = text.split(' ', Qt::SkipEmptyParts);
    if (w.size() >= 3 && w[0].compare("REQ", Qt::CaseInsensitive) == 0 && OvcpLine::validReq(w[1])) {
        // the line's own tag: keep it
        req = w[1];
        rest = text.section(' ', 2, -1, QString::SectionSkipEmpty);
    } else {
        req = nextReq();
    }
    m_pending.insert(req, done ? done : Callback([](const OvcpMessage &) {}));
    m_socket.write(QString("REQ %1 %2\r\n").arg(req, rest).toUtf8());
    m_onTheWay.append({req, keepalive ? NoPress : m_clock.elapsed()});
    if (!keepalive && !m_check.isActive())
        m_check.start();
    // a venue's list is hundreds of kB: the terminal shows its beginning
    static const QString name = "(?:\"(?:[^\"\\\\]|\\\\.)*\"|[^\\s\"]+)";
    static const QRegularExpression secret("^(\\s*(?:REQ\\s+\\S+\\s+)?(?:HELLO\\s.*\\sTOKEN\\s+|PAIR\\s+PASSWORD\\s+|USER\\s+(?:ADD|PASSWORD)\\s+|PASSWORD\\s+(?!NONE\\s*$)|"
                                           "NETWORK\\s+(?:OWN|JOIN)\\s+" + name + "\\s+(?!COUNTRY\\s+\\S+\\s*$)|"
                                           // a name that cannot be read, as with its closing quote missing: all of it
                                           "NETWORK\\s+(?:OWN|JOIN)\\s+(?!" + name + "(?:\\s|$))))\\S.*$", QRegularExpression::CaseInsensitiveOption);
    if (const auto h = secret.match(rest); h.hasMatch())
        rest = h.captured(1) + "…"; // the token, and a password, are for nobody to read
    static const QRegularExpression pin("^(\\s*(?:REQ\\s+\\S+\\s+)?PAIR\\s+)(\"?)(?:[0-9]{6}|[0-9A-Z]{16})\\2(?=\\s|$)", QRegularExpression::CaseInsensitiveOption);
    rest.replace(pin, "\\1…"); // with its REQ it is as good as the token for a minute
    emit sentLine(rest.size() > 20000 ? rest.left(200) + QString(" … (%1 characters)").arg(rest.size()) : rest, req, keepalive);
    return req;
}

void OvcpClient::onReadyRead() {
    QElapsedTimer t;
    t.start();
    m_heard = m_clock.elapsed();
    while (m_socket.canReadLine()) {
        if (t.elapsed() >= 10) { // a click goes before the rest of them (#278)
            m_more.start(0);
            return;
        }
        QByteArray raw = m_socket.readLine();
        while (raw.endsWith('\n') || raw.endsWith('\r'))
            raw.chop(1);
        OvcpMessage m;
        if (m_framer.feed(QString::fromUtf8(raw), &m))
            handle(m);
    }
}

void OvcpClient::handle(OvcpMessage m) {
    if (m.code == 101 && m.name == "SPECTRUM") {
        const QJsonObject b = m.json();
        QList<int> bands;
        for (const QJsonValue &v : b.value("bands").toArray())
            bands << v.toInt();
        emit spectrum(b.value("channel").toInt(), bands);
        const auto num = [](const QJsonValue &v) { return v.isDouble() ? v.toDouble() : qQNaN(); };
        emit loudness(b.value("channel").toInt(), num(b.value("lufs")), num(b.value("peak")));
        return; // 25 a second: not for the terminal and the log
    }
    m.keepalive = !m.req.isEmpty() && m.req == m_pingReq;
    if (const auto at = std::ranges::find(m_onTheWay, m.req, &std::pair<QString, qint64>::first); !m.req.isEmpty() && at != m_onTheWay.end())
        m_onTheWay.erase(m_onTheWay.begin(), at + 1);
    if (const QString token = m.name == "PAIR" && m.kind == OvcpMessage::Reply ? m.json().value("token").toString() : QString(); !token.isEmpty()) {
        QJsonObject shown = m.json();
        setPairing(shown.value("name").toString(), token);
        shown["token"] = "…";
        m.body = {QString::fromUtf8(QJsonDocument(shown).toJson(QJsonDocument::Compact))};
        setRights(shown.value("readonly").toBool() ? "readonly" : "full", shown);
        begin();
        emit letIn();
    }
    emit received(m);
    // from here on in the language chosen (#259); the terminal has it as it came
    if (const qsizetype at = m.head.indexOf(" ERROR {"); m.kind == OvcpMessage::Reply && !m.ok() && at > 0) {
        const QJsonObject why = QJsonDocument::fromJson(m.head.mid(at + 7).toUtf8()).object();
        if (!why.isEmpty()) {
            m.refusal = why.value("id").toString();
            m.head = m.head.left(at + 7) + Language::text(why);
        }
    } else if (m.ok() && (m.name == "SUBSCRIBE" || m.name == "INFO" || m.name == "STREAMING") && m.body.value(0).contains("_id\":")) {
        m.body[0] = QString::fromUtf8(QJsonDocument(Language::told(m.json())).toJson(QJsonDocument::Compact));
    }
    if (m.kind == OvcpMessage::Event) {
        QJsonObject body = Language::told(m.json());
        body.remove("seq");
        body.remove("rev");
        applyEvent(m.name, body);
        noteClips(body);
        emit event(m.name, body);
        return;
    }
    if (m.kind == OvcpMessage::Reply && !m.req.isEmpty()) {
        if (const Callback done = m_pending.take(m.req))
            done(m);
        // whoever asked (the terminal too): a link's tracks and a clip's info have titles to complete by
        learnTracks(m);
        // a session saved or deleted changes the list
        if (m.name == "SESSION" && m.code == 202)
            refreshSessions();
    }
}

void OvcpClient::setOfLane(const QString &layer, const QString &key, const QJsonValue &v) {
    const QString ch = layer.section('-', 0, 0), l = layer.section('-', 1, 1);
    QJsonObject chans = m_state["channels"].toObject();
    QJsonObject chan = chans[ch].toObject();
    QJsonObject layers = chan["layers"].toObject();
    QJsonObject lane = layers[l].toObject();
    if (!v.isNull() && !v.isUndefined())
        lane[key] = v;
    else if (lane.contains(key))
        lane.remove(key);
    else
        return;
    layers[l] = lane;
    chan["layers"] = layers;
    chans[ch] = chan;
    m_state["channels"] = chans;
}

static QJsonObject merged(QJsonObject into, const QJsonObject &from) {
    for (auto it = from.begin(); it != from.end(); ++it)
        into[it.key()] = it.value();
    return into;
}

void OvcpClient::applyEvent(const QString &name, QJsonObject body) {
    if (name == "STATE") {
        m_state = merged(m_state, body);
    } else if (name == "LANE") {
        const QString layer = body.take("layer").toString();
        const QString ch = layer.section('-', 0, 0), l = layer.section('-', 1, 1);
        QJsonObject chans = m_state["channels"].toObject();
        QJsonObject chan = chans[ch].toObject();
        QJsonObject layers = chan["layers"].toObject();
        if (body.value("removed").toBool())
            layers.remove(l);
        else
            layers[l] = merged(layers[l].toObject(), body);
        chan["layers"] = layers;
        chans[ch] = chan;
        m_state["channels"] = chans;
    } else if (name == "DELAY") {
        // The pause before a song (#98): it can be stopped as a song can.
        setOfLane(body.value("layer").toString(), "delay", body.value("delay"));
    } else if (name == "COMING") {
        // A Spotify song that starts when it sounds (#418).
        setOfLane(body.value("layer").toString(), "coming", body.value("clip"));
    } else if (name == "SESSION") {
        m_state["session"] = body;
        refreshSessions();
    } else if (name == "ROLE" && !pairedName().isEmpty() && body.value("name") == pairedName()) {
        // On the server's own machine it is an Admin whatever is said of its name: the server knows.
        hello();
    } else if (name == "PASSWORD" || name == "USER") {
        hello(); // whether somebody can log in here with a password
    } else if (name == "ADMIN" && !pairedName().isEmpty() && body.value("name") == pairedName()) {
        // On the server's own machine it is one whatever is said of its name: the server knows.
        request("PLAYLOG", [this](const OvcpMessage &m) { setAdmin(m.ok()); });
    } else if (name == "MATCH") {
        QJsonObject match = m_state["match"].toObject();
        QJsonArray events = match["events"].toArray();
        const QString id = body.value("id").toString();
        qsizetype at = -1;
        for (qsizetype i = 0; i < events.size(); ++i)
            if (events[i].toObject().value("id").toString() == id)
                at = i;
        if (body.value("removed").toBool()) {
            if (at >= 0)
                events.removeAt(at);
        } else if (at >= 0) {
            events[at] = body;
        } else {
            events.append(body);
        }
        match["events"] = events;
        m_state["match"] = match;
    } else if (name == "AUTOMATION") {
        m_state["automation"] = body.value("instances");
    } else if (name == "ALERT") {
        // one that is new, is changed or is over (#414)
        QJsonArray now;
        for (const QJsonValue &a : m_state.value("alerts").toArray())
            if (a.toObject().value("id") != body.value("id"))
                now << a;
        if (!body.value("over").toBool())
            now << body;
        m_state["alerts"] = now;
    } else if (name == "STREAMING") {
        // A streaming service's status (#39), kept under its name as the state has it.
        QJsonObject streaming = m_state["streaming"].toObject();
        streaming[body.value("service").toString()] = body;
        m_state["streaming"] = streaming;
    } else if (name == "UPDATE") {
        m_state["update"] = body; // a kit's (#490)
    } else if (name == "NETWORK") {
        m_state["network"] = body; // a kit's (#655)
    } else if (name == "OUTPUTLEVEL") {
        m_state["outputlevel"] = body; // a kit's (#736)
    } else if (name == "MATCHINFO" || name == "OVR") {
        m_state["match"] = merged(m_state["match"].toObject(), body);
    } else if (name == "VENUE") {
        // The venues' lists, or the one planned for (#178): the songs, and which are not there, are others.
        m_state["venues"] = body.value("venues");
        refreshFacts();
        refreshTracks();
    } else if (name == "MEDIA") {
        refreshClips();
        // a streaming track among them: its cover was found later (#82)
        for (const QJsonValue &v : body.value("added").toArray())
            if (isStreaming(v.toString())) {
                refreshTracks();
                break;
            }
        return;
    } else if (name == "TEMPO") {
        m_facts[body.value("clip").toString()].tempo = body.value("tempo").toInt();
        if (!m_factsSoon.isActive())
            m_factsSoon.start();
        return;
    } else {
        return;
    }
    emit stateChanged();
}

void OvcpClient::refreshFacts() {
    request("MEDIA LIST", [this](const OvcpMessage &m) {
        if (m.code != 200)
            return; // a server from before #134
        m_facts.clear();
        m_venueClips.clear();
        for (const QString &l : m.body) {
            const QJsonObject o = QJsonDocument::fromJson(l.toUtf8()).object();
            const QString clip = o.value("clip").toString();
            m_facts.insert(clip, {o.value("title").toString(), o.value("artist").toString(), o.value("style").toString(), o.value("tempo").toInt(),
                                  o.value("added").toInteger(), o.value("away").toBool(), o.value("spotify").toString(), o.value("length").toInteger(), o.value("check").toBool()});
            if (isVenue(clip))
                m_venueClips << clip;
        }
        emit factsChanged();
    });
}

void OvcpClient::refreshClips() {
    request("CLS", [this](const OvcpMessage &m) {
        if (m.code != 200)
            return;
        QStringList clips;
        m_clipLen.clear();
        for (const QString &l : m.body)
            if (const QStringList p = OvcpLine::split(l); !p.isEmpty()) {
                clips << p.first();
                m_clipLen.insert(p.first(), p.value(1).toLongLong());
            }
        m_clips = clips;
        emit clipsChanged();
        ++m_tracksRev; // the files are known now, and with them where their covers are
        emit tracksChanged();
    });
    refreshFacts();
}

void OvcpClient::refreshSessions() {
    request("SESSION LIST", [this](const OvcpMessage &m) {
        if (m.code != 200)
            return;
        QStringList names;
        QJsonArray list;
        for (const QString &l : m.body) {
            const QJsonObject o = QJsonDocument::fromJson(l.toUtf8()).object();
            if (const QString n = o.value("name").toString(); !n.isEmpty()) {
                names << n;
                list << o;
            }
        }
        m_sessions = names;
        m_sessionList = list;
        emit sessionsChanged();
    });
}

void OvcpClient::refreshTracks() {
    if (m_tracksAsking)
        return;
    // learnTracks takes the list as the reply passes by; this only notes that it came
    m_tracksAsking = !request("STREAMING TRACKS", [this](const OvcpMessage &) { m_tracksAsking = false; }).isEmpty();
}

void OvcpClient::learnTracks(const OvcpMessage &m) {
    if (!m.ok() || (m.name != "STREAMING" && m.name != "CINF"))
        return;
    QList<QJsonObject> found;
    if (m.code == 200) {
        // STREAMING TRACKS: one track a line
        for (const QString &l : m.body)
            found << QJsonDocument::fromJson(l.toUtf8()).object();
    } else if (m.code == 201 && !m.body.isEmpty()) {
        const QJsonDocument d = QJsonDocument::fromJson(m.body.first().toUtf8());
        if (d.isArray()) // STREAMING LINK
            for (const QJsonValue &v : d.array()) {
                if (v.toObject().contains("by"))
                    return; // STREAMING FIND: only suggestions
                found << v.toObject();
            }
        else if (m.name == "CINF")
            found << d.object();
    }
    bool changed = false;
    for (const QJsonObject &o : found) {
        const Track t{o.value("clip").toString(),      o.value("title").toString(), o.value("artist").toString(),
                      o.value("length").toInteger(), o.value("art").toString(),   o.value("added").toInteger(), o.value("away").toBool()};
        if (t.clip.isEmpty() || t.title.isEmpty())
            continue;
        const auto it = m_tracks.constFind(t.clip);
        if (it == m_tracks.cend() || it->title != t.title || it->artist != t.artist || it->length != t.length || it->art != t.art || (t.added && it->added != t.added) || (m.code == 200 && it->away != t.away)) {
            m_tracks.insert(t.clip, t);
            changed = true;
        }
    }
    if (changed) {
        ++m_tracksRev;
        emit tracksChanged();
    }
}

void OvcpClient::noteClips(const QJsonObject &body) {
    QStringList clips{body.value("clip").toString()};
    for (const char *list : {"waiting", "played"})
        for (const QJsonValue &v : body.value(QLatin1String(list)).toArray())
            clips << v.toObject().value("clip").toString();
    bool ask = false;
    for (const QString &c : clips)
        if (isStreaming(c) && !m_tracks.contains(c) && !m_asked.contains(c)) {
            m_asked.insert(c);
            ask = true;
        }
    if (ask)
        refreshTracks();
}

QList<OvcpClient::Track> OvcpClient::tracks() const {
    QList<Track> out = m_tracks.values();
    std::sort(out.begin(), out.end(), [](const Track &a, const Track &b) {
        const int t = a.title.compare(b.title, Qt::CaseInsensitive);
        return t != 0 ? t < 0 : a.clip < b.clip;
    });
    return out;
}

QStringList OvcpClient::trackClips() const {
    QStringList out;
    for (const Track &t : tracks())
        out << t.clip;
    return out;
}

QList<OvcpClient::Lane> OvcpClient::lanes() const {
    QList<Lane> out;
    const QJsonObject chans = m_state["channels"].toObject();
    QStringList cs = chans.keys();
    std::sort(cs.begin(), cs.end(), [](const QString &a, const QString &b) { return a.toInt() < b.toInt(); });
    for (const QString &c : cs) {
        const QJsonObject layers = chans[c].toObject()["layers"].toObject();
        QStringList ls = layers.keys();
        std::sort(ls.begin(), ls.end(), [](const QString &a, const QString &b) { return a.toInt() < b.toInt(); });
        for (const QString &l : ls)
            out << Lane{c + "-" + l, layers[l].toObject().value("name").toString()};
    }
    return out;
}

QStringList OvcpClient::channels() const {
    QStringList cs = m_state["channels"].toObject().keys();
    std::sort(cs.begin(), cs.end(), [](const QString &a, const QString &b) { return a.toInt() < b.toInt(); });
    return cs;
}

QList<QPair<QString, QString>> OvcpClient::matchEvents() const {
    QList<QPair<QString, QString>> out;
    for (const QJsonValue &e : m_state["match"].toObject()["events"].toArray())
        out << qMakePair(e.toObject().value("id").toString(), e.toObject().value("type").toString());
    return out;
}

QString OvcpClient::trackArt(const QString &clip) const {
    return m_clipLen.contains(clip) && !isStreaming(clip) ? "clip:" + clip : m_tracks.value(clip).art;
}
