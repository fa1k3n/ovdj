#include "enginefinder.h"

#include "ovcpclient.h"

#include <QHostAddress>
#include <QSslCertificate>
#include <QSslSocket>

namespace {

/// The address with its port, as OvcpClient has it; empty when it is none.
QString whole(const QString &address) {
    QString host;
    quint16 port = 0;
    return Util::parseAddress(address.trimmed(), &host, &port) ? QString("%1:%2").arg(host).arg(port) : QString();
}

/// As a person writes it: the usual port is not said.
QString shortly(const QString &address) {
    const QString usual = QString(":%1").arg(OvcpClient::DefaultPort);
    return address.endsWith(usual) ? address.chopped(usual.size()) : address;
}

bool onThisComputer(const QString &address) {
    const QString host = address.section(':', 0, -2);
    return host == "localhost" || QHostAddress(host).isLoopback();
}

/// Whether an Engine answers at one address. Nothing of this computer is said there: it gets a PING, on an encrypted port after its key was
/// looked at. That a connection is taken says nothing: what hangs takes it too.
class Asker : public QObject {
public:
    std::function<void(const QString &key)> yes;
    std::function<void()> no;

    Asker(const QString &address, const QJsonObject &pairing, QObject *parent) : QObject(parent), m_host(address.section(':', 0, -2)), m_port(address.section(':', -1).toUShort()) {
        m_key = pairing.value("key").toString();
        if (!m_key.isEmpty())
            m_secure = quint16(pairing.value("secure").toInt(OvcpClient::SecurePort));
        else if (!onThisComputer(address) && (m_port == OvcpClient::DefaultPort || m_port == OvcpClient::SecurePort))
            m_secure = OvcpClient::SecurePort;
        m_socket.setReadBufferSize(4096); // one that never ends its line fills no more
        connect(&m_socket, &QSslSocket::sslErrors, this, [this] { m_socket.ignoreSslErrors(); }); // as in OvcpClient: its key says whose it is
        connect(&m_socket, &QSslSocket::encrypted, this, [this] {
            m_its = OvcpClient::keyOf(m_socket.peerCertificate().toDer());
            if (m_its.isEmpty() || (!m_key.isEmpty() && m_its != m_key))
                return end(false, {});
            m_socket.write("REQ look PING\r\n");
        });
        connect(&m_socket, &QSslSocket::connected, this, [this] {
            if (!m_secure)
                m_socket.write("REQ look PING\r\n");
        });
        connect(&m_socket, &QSslSocket::readyRead, this, [this] {
            if ((!m_secure || !m_its.isEmpty()) && m_socket.canReadLine())
                end(m_socket.readLine().startsWith("RES look "), m_its);
        });
        // not from within the socket's own signal
        connect(&m_socket, &QSslSocket::errorOccurred, this, &Asker::next, Qt::QueuedConnection);
        connect(&m_late, &QTimer::timeout, this, &Asker::next);
        m_late.setSingleShot(true);
        open();
    }

    ~Asker() override { m_socket.disconnect(this); } // it goes last, and must not call back into what is gone

private:
    void open() {
        m_late.start(EngineFinder::AnswerMs);
        if (m_secure)
            m_socket.connectToHostEncrypted(m_host, m_secure);
        else
            m_socket.connectToHost(m_host, m_port);
    }
    /// A box that this computer knows is never asked in plain text, and the encrypted port has nothing to say in it.
    void next() {
        if (m_over)
            return;
        if (!m_secure || !m_its.isEmpty() || !m_key.isEmpty() || m_port == OvcpClient::SecurePort)
            return end(false, {});
        m_secure = 0;
        m_socket.abort();
        open();
    }
    void end(bool there, const QString &key) {
        if (std::exchange(m_over, true))
            return;
        m_late.stop();
        there ? yes(key) : no();
        deleteLater();
    }

    QSslSocket m_socket;
    QTimer m_late;
    QString m_host, m_key, m_its; // the key that is remembered, and the one it has
    quint16 m_port, m_secure = 0;
    bool m_over = false;
};

} // namespace

EngineFinder::EngineFinder(OvcpClient *client, const QStringList &places, QObject *parent, int patience, int every) : QObject(parent), m_client(client) {
    for (const QString &p : places)
        if (const QString a = whole(p); !a.isEmpty())
            m_places << a;
    m_patience.setSingleShot(true);
    m_patience.setInterval(patience);
    m_look.setInterval(every);
    connect(&m_patience, &QTimer::timeout, this, [this] {
        m_unreached = true;
        m_look.start();
        look();
        emit changed();
    });
    connect(&m_look, &QTimer::timeout, this, &EngineFinder::look);
    connect(client, &OvcpClient::accessChanged, this, &EngineFinder::judge);
    connect(client, &OvcpClient::strangerChanged, this, &EngineFinder::judge);
    connect(client, &OvcpClient::addressChanged, this, [this] {
        m_patience.stop();
        m_unreached = false;
        m_seen.clear();
        judge();
        emit changed();
    });
    // the state that came with the connection, and each thing that happens after it
    connect(client, &OvcpClient::subscribed, this, [this] { m_told = true, listen(); });
    connect(client, &OvcpClient::event, this, &EngineFinder::listen);
    judge();
}

/// Before it has told what plays, what is known is still of the one that went away.
void EngineFinder::listen() { m_used = m_used || (!m_home.isEmpty() && m_told && m_sounds && m_sounds()); }

/// Its HELLO was answered, or it is another one: then somebody is there. A connection alone says nothing of that.
void EngineFinder::judge() {
    if (m_client->access().isEmpty() && !m_client->stranger()) {
        if (!m_unreached && !m_patience.isActive())
            m_patience.start();
        return;
    }
    m_patience.stop();
    if (m_home.isEmpty())
        m_look.stop();
    m_seen.clear();
    if (std::exchange(m_unreached, false))
        emit changed();
}

QString EngineFinder::at() const { return shortly(m_client->address()); }
bool EngineFinder::here() const { return onThisComputer(m_client->address()); }
QString EngineFinder::home() const { return shortly(m_home); }

QStringList EngineFinder::candidates() const {
    QStringList all = m_places;
    all << m_client->pairedAddresses();
    if (!m_home.isEmpty())
        all.prepend(m_home);
    all.removeDuplicates();
    all.removeAll(m_client->address());
    return all;
}

QVariantList EngineFinder::seen() const {
    QVariantList out;
    QStringList keys; // a box that answers by its name and by its address is one
    for (const QString &a : candidates()) {
        if (!m_seen.contains(a) || out.size() == Most)
            continue;
        const QString key = m_seen.value(a);
        if (!key.isEmpty() && keys.contains(key))
            continue;
        keys << key;
        out << QVariantMap{{"address", a}, {"name", shortly(a)}, {"here", onThisComputer(a)}};
    }
    return out;
}

void EngineFinder::look() {
    if (m_unreached)
        for (const QString &a : candidates())
            ask(a);
    else if (!m_home.isEmpty())
        ask(m_home);
    else
        m_look.stop();
}

void EngineFinder::ask(const QString &address) {
    if (m_asking.contains(address))
        return;
    m_asking << address;
    auto *one = new Asker(address, m_client->pairingOf(address), this);
    one->yes = [this, address](const QString &key) { m_asking.removeAll(address), answered(address, key); };
    one->no = [this, address] { m_asking.removeAll(address), silent(address); };
}

void EngineFinder::answered(const QString &address, const QString &key) {
    if (address == m_home) {
        listen();
        if (!m_used) {
            emit toast(tr("Back with OV DJ Engine at %1").arg(home()));
            goHome();
            return;
        }
        m_homeAnswers = true;
    }
    if (m_unreached)
        m_seen.insert(address, key);
    emit changed();
}

void EngineFinder::silent(const QString &address) {
    const bool was = m_seen.remove(address) || (address == m_home && m_homeAnswers);
    if (address == m_home)
        m_homeAnswers = false;
    if (was)
        emit changed();
}

void EngineFinder::use(const QString &address) {
    if (address == m_home)
        return goHome();
    if (m_home.isEmpty())
        m_home = m_client->address();
    m_used = m_homeAnswers = m_told = false;
    m_lent = address;
    m_kept = m_home;
    m_look.start();
    m_client->setAddress(address);
    emit changed();
}

void EngineFinder::goHome() {
    if (m_home.isEmpty())
        return;
    const QString a = m_home;
    forget();
    m_client->setAddress(a);
}

bool EngineFinder::cancel(const QString &before) {
    if (!m_home.isEmpty()) { // the one for now does not know this computer: to the one that is kept, whatever there was before it (#1072)
        goHome();
        return true;
    }
    if (before.isEmpty() || before != m_lent)
        return false;
    if (const QString is = m_kept; is != m_client->address()) // another was typed meanwhile: the one that was kept is kept again
        emit kept(is);
    use(before);
    m_used = true; // it answers, and was left: no more by itself
    return true;
}

void EngineFinder::chosen(const QString &address) {
    forget();
    if (whole(address) == m_lent)
        m_lent.clear();
}

void EngineFinder::stay() {
    forget();
    emit kept(m_client->address());
}

void EngineFinder::forget() {
    m_home.clear();
    m_used = m_homeAnswers = false;
    emit changed();
}
