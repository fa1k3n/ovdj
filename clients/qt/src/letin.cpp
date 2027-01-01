#include "letin.h"

#include "ovcpclient.h"
#include "ovcpline.h"

#include <QJsonArray>
#include <QJsonObject>

#include <algorithm>

LetIn::LetIn(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {
    m_again.setSingleShot(true);
    connect(&m_again, &QTimer::timeout, this, [this] {
        m_client->askPin(); // it has run out as well
        askLink();
    });
    connect(client, &OvcpClient::accessChanged, this, [this] {
        if (m_client->access() != "full")
            hide();
    });
    connect(client, &OvcpClient::event, this, [this](const QString &name, const QJsonObject &body) {
        if (!m_open)
            return;
        if (name == "NETWORK") { // the code's address is another
            askWifi();
            askLink();
        } else if (name == "PAIRED" && !m_link.isEmpty() && m_came.isEmpty() && body.value("by").toString() == m_link.value("by").toString()) {
            m_came = body.value("name").toString();
            m_again.stop();
            m_link.clear();
            m_client->hidePin(); // it may have been the PIN
            emit changed();
        }
    });
}

static QStringList rows(const QJsonValue &qr) {
    QStringList l;
    for (const QJsonValue &row : qr.toArray())
        l << row.toString();
    return l;
}

void LetIn::show() {
    m_open = true;
    m_came.clear();
    m_client->askPin();
    askWifi();
    askLink();
    emit changed();
}

void LetIn::hide() {
    ++m_asked;
    m_again.stop();
    m_open = m_readonly = false;
    m_wifi.clear();
    m_link.clear();
    m_came.clear();
    m_client->hidePin();
    emit changed();
}

void LetIn::setReadonly(bool on) {
    if (m_readonly == on)
        return;
    m_readonly = on;
    m_link.clear();
    emit changed();
    if (m_open && m_came.isEmpty())
        askLink();
}

void LetIn::askWifi() {
    m_client->request("NETWORK", [this](const OvcpMessage &m) {
        if (!m_open)
            return;
        const QJsonObject n = m.ok() ? m.json() : QJsonObject();
        m_wifi = n.isEmpty() ? QVariantMap() : QVariantMap{{"qr", rows(n.value("qr"))}, {"name", n.value("own").toString()}, {"venue", n.value("wifi") == "venue" ? n.value("venue").toString() : QString()}};
        emit changed();
    });
}

void LetIn::askLink() {
    m_client->request(m_readonly ? "PAIR LINK READONLY" : "PAIR LINK", [this, asked = ++m_asked](const OvcpMessage &m) {
        if (!m_open || asked != m_asked || !m_came.isEmpty())
            return;
        const QJsonObject l = m.ok() ? m.json() : QJsonObject();
        m_link.clear();
        if (const int seconds = l.value("seconds").toInt()) {
            m_link = {{"qr", rows(l.value("qr"))}, {"minutes", (seconds + 59) / 60}, {"by", m_client->pairedName()},
                      {"warns", l.value("url").toString().startsWith("https:", Qt::CaseInsensitive)}};
            m_again.start(std::max(1, seconds - 5) * 1000);
        }
        emit changed();
    });
}
