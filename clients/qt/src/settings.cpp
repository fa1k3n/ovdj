#include "settings.h"

#include "rcpclient.h"

#include <QUrl>

Settings::Settings(QObject *parent)
    : QObject(parent), m_store(QSettings::IniFormat, QSettings::UserScope, "rinkdj", "desktop") {
    m_skin = m_store.value("skin", "lcars").toString();
    if (!skins().contains(m_skin))
        m_skin = "lcars";
    m_covers = m_store.value("covers", true).toBool();
    m_deck = m_store.value("deck", false).toBool();
    m_url = normalizeUrl(m_store.value("engine", DefaultUrl).toString());
    if (m_url.isEmpty())
        m_url = DefaultUrl;
    m_rcp = m_store.value("rcp", DefaultRcp).toString().trimmed();
    m_rcpSet = m_store.contains("rcp") && m_rcp != "off";
    m_rcpName = m_store.value("rcp-name").toString().trimmed();
}

void Settings::setSkin(const QString &skin) {
    if (skin == m_skin || !skins().contains(skin))
        return;
    m_skin = skin;
    m_store.setValue("skin", skin);
    emit skinChanged();
}

void Settings::setCovers(bool on) {
    if (on == m_covers)
        return;
    m_covers = on;
    m_store.setValue("covers", on);
    emit coversChanged();
}

void Settings::setDeck(bool on) {
    if (on == m_deck)
        return;
    m_deck = on;
    m_store.setValue("deck", on);
    emit deckChanged();
}

void Settings::setEngineUrl(const QString &text) {
    const QString url = normalizeUrl(text);
    if (url.isEmpty() || url == m_url)
        return;
    m_url = url;
    m_store.setValue("engine", url);
    emit engineUrlChanged();
}

QString Settings::normalizeUrl(const QString &text) {
    QString t = text.trimmed();
    if (t.isEmpty())
        return {};
    if (!t.contains("://"))
        t = "ws://" + t;
    QUrl u(t, QUrl::StrictMode);
    if (!u.isValid() || u.host().isEmpty() || (u.scheme() != "ws" && u.scheme() != "wss"))
        return {};
    if (u.port() == -1)
        u.setPort(7878);
    if (u.path().isEmpty() || u.path() == "/")
        u.setPath("/ws");
    return u.toString();
}

void Settings::setRcpAddress(const QString &address) {
    QString host;
    quint16 port = 0;
    if (address.trimmed() == "off" || !RcpClient::parseAddress(address.trimmed(), &host, &port))
        return;
    // the same address again connects again
    const QString a = QString("%1:%2").arg(host).arg(port);
    m_rcp = a;
    m_store.setValue("rcp", a);
    emit rcpAddressChanged();
}

bool Settings::rcpValid(const QString &address) { return address.trimmed() != "off" && RcpClient::parseAddress(address.trimmed()); }
