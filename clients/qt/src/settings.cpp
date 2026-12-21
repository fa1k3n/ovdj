#include "settings.h"

#include "rcpclient.h"

Settings::Settings(QObject *parent)
    : QObject(parent), m_store(QSettings::IniFormat, QSettings::UserScope, "rinkdj", "desktop") {
    m_skin = m_store.value("skin", "lcars").toString();
    if (!skins().contains(m_skin))
        m_skin = "lcars";
    m_covers = m_store.value("covers", true).toBool();
    m_deck = m_store.value("deck", false).toBool();
    // an old desktop.ini may say `rcp=off` (the old engine's mode, gone with the engine, #23): the default then
    m_rcp = m_store.value("rcp", DefaultRcp).toString().trimmed();
    if (!rcpValid(m_rcp))
        m_rcp = DefaultRcp;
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

void Settings::setRcpAddress(const QString &address) {
    QString host;
    quint16 port = 0;
    if (!rcpValid(address) || !RcpClient::parseAddress(address.trimmed(), &host, &port))
        return;
    // the same address again connects again
    const QString a = QString("%1:%2").arg(host).arg(port);
    m_rcp = a;
    m_store.setValue("rcp", a);
    emit rcpAddressChanged();
}

// `off` was the old engine's mode (#23), never a server's name
bool Settings::rcpValid(const QString &address) { return address.trimmed() != "off" && RcpClient::parseAddress(address.trimmed()); }
