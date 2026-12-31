#include "kitlevel.h"

#include "ovcpclient.h"

KitLevel::KitLevel(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {
    connect(client, &OvcpClient::stateChanged, this, &KitLevel::changed);
    connect(client, &OvcpClient::connectedChanged, this, [this] {
        m_busy = false;
        emit changed();
    });
    connect(client, &OvcpClient::accessChanged, this, &KitLevel::changed);
}

bool KitLevel::on() const { return !level().isEmpty() && m_client->connected() && m_client->access() == "full"; }
QString KitLevel::level() const { return m_client->state().value("outputlevel").toObject().value("level").toString(); }

void KitLevel::set(const QString &level) {
    if (m_busy || level == this->level())
        return;
    const auto no = [this] {
        m_busy = false;
        emit changed();
        emit failed();
        emit toast(tr("The output level was not changed. Try again in a moment."));
    };
    m_busy = true;
    emit changed();
    // what it is now comes as an event, to every device
    const bool sent = !m_client->request("OUTPUTLEVEL " + level.toUpper(), [this, no](const OvcpMessage &m) {
                                   if (!m.ok())
                                       return no();
                                   m_busy = false;
                                   emit changed();
                               }).isEmpty();
    if (!sent)
        no();
}
