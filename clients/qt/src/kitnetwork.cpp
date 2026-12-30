#include "kitnetwork.h"

#include "names.h"
#include "ovcpclient.h"
#include "ovcpline.h"
#include "ovcprules.h"
#include "settings.h"

#include <QHostAddress>
#include <QJsonArray>
#include <QJsonDocument>
#include <QRegularExpression>

#include <algorithm>

static const std::pair<const char *, const char *> Countries[] = {
    {"AT", QT_TRANSLATE_NOOP("KitNetwork", "Austria")}, {"AU", QT_TRANSLATE_NOOP("KitNetwork", "Australia")}, {"BE", QT_TRANSLATE_NOOP("KitNetwork", "Belgium")},
    {"BG", QT_TRANSLATE_NOOP("KitNetwork", "Bulgaria")}, {"CA", QT_TRANSLATE_NOOP("KitNetwork", "Canada")}, {"CH", QT_TRANSLATE_NOOP("KitNetwork", "Switzerland")},
    {"CY", QT_TRANSLATE_NOOP("KitNetwork", "Cyprus")}, {"CZ", QT_TRANSLATE_NOOP("KitNetwork", "Czechia")}, {"DE", QT_TRANSLATE_NOOP("KitNetwork", "Germany")},
    {"DK", QT_TRANSLATE_NOOP("KitNetwork", "Denmark")}, {"EE", QT_TRANSLATE_NOOP("KitNetwork", "Estonia")}, {"ES", QT_TRANSLATE_NOOP("KitNetwork", "Spain")},
    {"FI", QT_TRANSLATE_NOOP("KitNetwork", "Finland")}, {"FR", QT_TRANSLATE_NOOP("KitNetwork", "France")}, {"GB", QT_TRANSLATE_NOOP("KitNetwork", "United Kingdom")},
    {"GR", QT_TRANSLATE_NOOP("KitNetwork", "Greece")}, {"HR", QT_TRANSLATE_NOOP("KitNetwork", "Croatia")}, {"HU", QT_TRANSLATE_NOOP("KitNetwork", "Hungary")},
    {"IE", QT_TRANSLATE_NOOP("KitNetwork", "Ireland")}, {"IS", QT_TRANSLATE_NOOP("KitNetwork", "Iceland")}, {"IT", QT_TRANSLATE_NOOP("KitNetwork", "Italy")},
    {"LI", QT_TRANSLATE_NOOP("KitNetwork", "Liechtenstein")}, {"LT", QT_TRANSLATE_NOOP("KitNetwork", "Lithuania")}, {"LU", QT_TRANSLATE_NOOP("KitNetwork", "Luxembourg")},
    {"LV", QT_TRANSLATE_NOOP("KitNetwork", "Latvia")}, {"MT", QT_TRANSLATE_NOOP("KitNetwork", "Malta")}, {"NL", QT_TRANSLATE_NOOP("KitNetwork", "Netherlands")},
    {"NO", QT_TRANSLATE_NOOP("KitNetwork", "Norway")}, {"NZ", QT_TRANSLATE_NOOP("KitNetwork", "New Zealand")}, {"PL", QT_TRANSLATE_NOOP("KitNetwork", "Poland")},
    {"PT", QT_TRANSLATE_NOOP("KitNetwork", "Portugal")}, {"RO", QT_TRANSLATE_NOOP("KitNetwork", "Romania")}, {"SE", QT_TRANSLATE_NOOP("KitNetwork", "Sweden")},
    {"SI", QT_TRANSLATE_NOOP("KitNetwork", "Slovenia")}, {"SK", QT_TRANSLATE_NOOP("KitNetwork", "Slovakia")}, {"UA", QT_TRANSLATE_NOOP("KitNetwork", "Ukraine")},
    {"US", QT_TRANSLATE_NOOP("KitNetwork", "United States")}};

using OvcpLine::quote;

static bool plain(const QString &password) {
    static const QRegularExpression ok("\\A[ -~]{8,63}\\z");
    return ok.match(password).hasMatch();
}

KitNetwork::KitNetwork(OvcpClient *client, Settings *settings, QObject *parent) : QObject(parent), m_client(client), m_settings(settings) {
    connect(client, &OvcpClient::stateChanged, this, [this] {
        m_read = m_client->connected();
        onState();
    });
    connect(client, &OvcpClient::connectedChanged, this, &KitNetwork::onState);
    connect(client, &OvcpClient::accessChanged, this, &KitNetwork::onState);
}

static QJsonObject network(const OvcpClient *c) { return c->state().value("network").toObject(); }

bool KitNetwork::on() const { return !network(m_client).isEmpty() && (m_client->access() == "full" || !m_client->connected()); }
bool KitNetwork::up() const { return m_client->connected() && m_client->access() == "full"; }

QVariantMap KitNetwork::now() const {
    const QJsonObject n = network(m_client);
    return {{"own", n.value("own").toString()}, {"password", m_password}, {"venue", n.value("venue").toString()}, {"onVenue", n.value("wifi").toString() == "venue"},
            {"country", n.value("country").toString()}, {"knowsCountry", n.contains("country")}};
}

QVariantList KitNetwork::countries() const {
    const QString has = network(m_client).value("country").toString();
    QList<QStringList> all;
    bool known = has.isEmpty();
    for (const auto &[code, name] : Countries) {
        all << QStringList{code, tr(name)};
        known |= has == QLatin1String(code);
    }
    if (!known)
        all << QStringList{has, has};
    std::sort(all.begin(), all.end(), [](const QStringList &a, const QStringList &b) { return a[1].localeAwareCompare(b[1]) < 0; });
    QVariantList l;
    for (const QStringList &c : all)
        l << QVariant(c);
    return l;
}

QVariantList KitNetwork::list() const {
    const QJsonObject n = network(m_client);
    const QString on = n.value("wifi").toString() == "venue" && !n.value("address").toString().isEmpty() ? n.value("venue").toString() : QString();
    QVariantList l;
    for (const QVariant &v : m_list) {
        QVariantMap w = v.toMap();
        const QString needs = w.value("needs").toString();
        const int signal = w.value("signal").toInt();
        const bool joined = !on.isEmpty() && w.value("name").toString() == on;
        w["joined"] = joined;
        w["says"] = joined ? tr("✓ Engine is on it") : needs == "login" ? tr("Needs a user name: not possible") : needs == "password" ? tr("Password needed") : tr("Open");
        w["strength"] = signal >= 60 ? tr("Strong") : signal >= 35 ? tr("Fair") : tr("Weak");
        joined ? l.prepend(w) : l.append(w);
    }
    return l;
}

bool KitNetwork::byNumber() const {
    const QHostAddress a(m_client->host());
    return !a.isNull() && !a.isLoopback();
}

void KitNetwork::setMay(bool may) {
    if (m_may == may)
        return;
    m_may = may;
    emit mayChanged();
    onState();
}

void KitNetwork::onState() {
    const QJsonObject n = network(m_client);
    const bool there = up() && m_read && !n.isEmpty(); // the state from before is no answer
    if (!m_client->connected()) { // no reply comes any more
        m_busy = m_read = false;
        if (m_looks == "looking")
            m_looks = "failed";
    }
    // found again on the network that was chosen, or it could not change
    if (!m_to.isEmpty()) {
        const bool venue = m_to.value("venue").toBool();
        if (!there || n.value("address").toString().isEmpty()) {
            m_left = true;
        } else if (m_left) {
            const QString error = n.value("error").toString();
            const bool done = error.isEmpty() && (n.value("wifi").toString() == "venue") == venue && n.value(venue ? "venue" : "own") == m_to.value("name").toString();
            if (!error.isEmpty())
                m_wrong = error.at(0).toUpper() + error.mid(1) + ".";
            if (done && !venue)
                m_password = m_to.value("password").toString();
            if (done || !error.isEmpty()) {
                if (m_guide == "join") {
                    m_guide = done ? "" : "ask";
                    if (done)
                        emit toast(tr("%1 is set up").arg(Names::engine()));
                }
                m_to.clear();
            }
        }
    }
    if (there && n.contains("new")) {
        if (!n.value("new").toBool())
            m_settings->setKitGuideSkipped(false); // the next kit that is new asks again
        else if (m_guide.isEmpty() && m_to.isEmpty() && m_may && !m_settings->kitGuideSkipped())
            return openGuide();
    }
    emit changed();
}

void KitNetwork::read() {
    m_wrong.clear();
    if (!on())
        return;
    m_client->request("NETWORK", [this](const OvcpMessage &m) {
        if (m.ok())
            m_password = m.json().value("password").toString();
        emit changed();
    });
    if (now().value("onVenue").toBool())
        look();
    emit changed();
}

void KitNetwork::look() {
    m_list.clear();
    m_looks = "looking";
    if (m_client->request("NETWORK SCAN", [this](const OvcpMessage &m) {
            m_looks = m.ok() ? "" : "failed";
            m_list = QJsonDocument::fromJson(m.body.value(0).toUtf8()).array().toVariantList();
            emit changed();
        }).isEmpty())
        m_looks = "failed";
    emit changed();
}

static QString withCountry(const QJsonObject &network, const QString &country) { return country.isEmpty() || !network.contains("country") ? QString() : " COUNTRY " + country; }

void KitNetwork::own(const QString &name, const QString &password, const QString &country) {
    static const QRegularExpression no("[;\\x{00}-\\x{1f}]");
    const QString n = name.trimmed();
    m_wrong = n.isEmpty() || n.toUtf8().size() > 32 || n.contains(no) ? tr("A name has 1 to 32 characters, and no ;") : plain(password) ? "" : tr("A password has 8 to 63 plain letters, digits and signs");
    if (!m_wrong.isEmpty())
        return emit changed();
    move("NETWORK OWN " + quote(n) + " " + quote(password) + withCountry(network(m_client), country), n, password, false);
}

void KitNetwork::join(const QString &name, const QString &password, const QString &needs, const QString &country) {
    const QString n = name.trimmed(), p = needs == "nothing" ? QString() : password;
    m_wrong = n.isEmpty() ? tr("Write the name of the network") : (p.isEmpty() ? needs == "password" : !plain(p)) ? tr("A Wi-Fi password has at least 8 characters") : "";
    if (!m_wrong.isEmpty() || byNumber())
        return emit changed();
    move("NETWORK JOIN " + quote(n) + (p.isEmpty() ? "" : " " + quote(p)) + withCountry(network(m_client), country), n, p, true);
}

void KitNetwork::move(const QString &line, const QString &name, const QString &password, bool venue) {
    if (m_busy)
        return;
    m_busy = true;
    const bool sent = !m_client->request(line, [this, name, password, venue](const OvcpMessage &m) {
                                   m_busy = false;
                                   if (m.ok()) {
                                       m_to = {{"name", name}, {"password", password}, {"venue", venue}};
                                       m_left = false;
                                       if (m_guide == "ask")
                                           m_guide = "join";
                                   } else {
                                       const QString why = m.code == 403 ? OvcpRules::refusalReason(m.head) : QString();
                                       m_wrong = why.isEmpty() ? tr("The network was not changed. Try again in a moment.") : why.at(0).toUpper() + why.mid(1) + ".";
                                   }
                                   emit changed();
                               }).isEmpty();
    if (!sent) {
        m_busy = false;
        m_wrong = tr("%1 does not answer").arg(Names::engine());
    }
    emit changed();
}

void KitNetwork::openGuide() {
    m_guide = "ask";
    m_to.clear();
    m_wrong.clear();
    m_list.clear();
    m_looks.clear();
    emit changed();
}

void KitNetwork::skip() {
    if (m_guide == "ask" && network(m_client).value("new").toBool())
        m_settings->setKitGuideSkipped(true);
    m_guide.clear();
    m_wrong.clear();
    emit changed();
}

void KitNetwork::again() { m_client->tryNow(); }
