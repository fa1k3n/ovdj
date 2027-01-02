#include "ovcplink.h"
#include "ovcpclient.h"
#include "ovcprules.h"

OvcpLink::OvcpLink(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {
    connect(client, &OvcpClient::addressChanged, this, &OvcpLink::addressChanged);
    connect(client, &OvcpClient::connectedChanged, this, &OvcpLink::connectedChanged);
    const auto see = [this] {
        if (!role().isEmpty() || access() == "none") // while it is away all stays as it was
            m_limited = !role().isEmpty() && !dj();
    };
    see();
    connect(client, &OvcpClient::accessChanged, this, [this, see] {
        see();
        emit accessChanged();
    });
    connect(client, &OvcpClient::pairRefused, this, &OvcpLink::pairRefused);
    connect(client, &OvcpClient::letIn, this, &OvcpLink::letIn);
    connect(client, &OvcpClient::pairClosedChanged, this, &OvcpLink::pairClosedChanged);
    connect(client, &OvcpClient::pinChanged, this, &OvcpLink::pinChanged);
    connect(client, &OvcpClient::strangerChanged, this, &OvcpLink::strangerChanged);
    connect(client, &OvcpClient::tracksChanged, this, &OvcpLink::tracksChanged);
    connect(client, &OvcpClient::spectrum, this, &OvcpLink::spectrum);
    connect(client, &OvcpClient::loudness, this, &OvcpLink::loudness);
}

QString OvcpLink::address() const { return m_client->address(); }
QString OvcpLink::name() const { return m_client->name(); }
bool OvcpLink::connected() const { return m_client->connected(); }
QString OvcpLink::access() const { return m_client->access(); }
QString OvcpLink::role() const { return m_client->role(); }
QString OvcpLink::roleName() const { return OvcpRules::roleName(role()); }
bool OvcpLink::dj() const { return may("dj"); }
bool OvcpLink::admin() const { return may("admin"); }
bool OvcpLink::may(const QString &least) const { return m_client->may(least); }
bool OvcpLink::paired() const { return m_client->paired(); }
QString OvcpLink::pairedName() const { return m_client->pairedName(); }
QString OvcpLink::pairError() const { return m_client->pairError(); }
bool OvcpLink::pairClosed() const { return m_client->pairClosed(); }
bool OvcpLink::lends() const { return m_client->lends(); }
bool OvcpLink::takesPassword() const { return m_client->takesPassword(); }
QString OvcpLink::user() const { return m_client->user(); }
QString OvcpLink::before() const { return m_client->before(); }
QVariantMap OvcpLink::pin() const { return m_client->pin(); }
int OvcpLink::tracksRev() const { return m_client->tracksRev(); }
QString OvcpLink::host() const { return m_client->host(); }
quint16 OvcpLink::soundPort() const { return m_client->soundPort(); }
QString OvcpLink::token() const { return m_client->token(); }
QString OvcpLink::key() const { return m_client->key(); }
bool OvcpLink::stranger() const { return m_client->stranger(); }
void OvcpLink::acceptStranger() { m_client->acceptStranger(); }
QString OvcpLink::trackArt(const QString &clip) const { return m_client->trackArt(clip); }
void OvcpLink::pair(const QString &pin) { m_client->pair(pin); }
void OvcpLink::pairByPassword(const QString &password, const QString &user) { m_client->pairByPassword(password, user); }
void OvcpLink::unpair() { m_client->unpair(); }
void OvcpLink::askPin() { m_client->askPin(); }
void OvcpLink::hidePin() { m_client->hidePin(); }
void OvcpLink::listen() { m_client->listen(); }
void OvcpLink::press(const QString &line, Callback done) { m_client->request(line, std::move(done)); }
void OvcpLink::flush() { m_client->flush(); }

QList<std::pair<QString, QString>> OvcpLink::titles() const {
    QList<std::pair<QString, QString>> all;
    for (const OvcpClient::Track &t : m_client->tracks())
        all << std::pair{t.clip, t.title};
    return all;
}
