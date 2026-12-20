#include "engineclient.h"

#include <QJsonArray>
#include <QJsonDocument>

EngineClient::EngineClient(QObject *parent) : QObject(parent) {
    m_retry.setSingleShot(true);
    connect(&m_retry, &QTimer::timeout, this, &EngineClient::open);
    connect(&m_ws, &QWebSocket::connected, this, [this] {
        m_retry.stop();
        m_backoff = 500;
        m_connected = true;
        emit connectedChanged();
    });
    connect(&m_ws, &QWebSocket::disconnected, this, [this] {
        if (m_connected) {
            m_connected = false;
            emit connectedChanged();
            emit audioChanged();
        }
        retryLater();
    });
    connect(&m_ws, &QWebSocket::textMessageReceived, this, &EngineClient::handleMessage);
}

void EngineClient::setUrl(const QUrl &url) {
    if (url == m_url)
        return;
    m_url = url;
    emit urlChanged();
    if (m_running) {
        m_backoff = 500;
        m_ws.abort();
        open();
    }
}

void EngineClient::start() {
    m_running = true;
    open();
}

void EngineClient::stop() {
    m_running = false;
    m_retry.stop();
    m_ws.close();
}

void EngineClient::open() {
    if (!m_running || !m_url.isValid())
        return;
    m_ws.abort();
    m_ws.open(m_url);
    // A refused connection may not emit disconnected; try again anyway.
    m_retry.start(qMax(m_backoff, 2000));
}

void EngineClient::retryLater() {
    if (!m_running)
        return;
    m_retry.start(m_backoff);
    m_backoff = qMin(m_backoff * 2, 5000);
}

bool EngineClient::send(const QVariantMap &cmd) {
    if (!m_connected) {
        emit toast(tr("Not connected to the engine"));
        return false;
    }
    m_ws.sendTextMessage(QString::fromUtf8(QJsonDocument(QJsonObject::fromVariantMap(cmd)).toJson(QJsonDocument::Compact)));
    return true;
}

bool EngineClient::setTeams(const QString &homeName, const QString &homeShort, const QString &awayName, const QString &awayShort) {
    return send({{"cmd", "teams"},
                 {"home", QVariantMap{{"name", homeName}, {"short", homeShort}}},
                 {"away", QVariantMap{{"name", awayName}, {"short", awayShort}}}});
}

bool EngineClient::sessionSave(const QString &name, bool overwrite) {
    QVariantMap cmd{{"cmd", "session_save"}, {"overwrite", overwrite}};
    if (!name.trimmed().isEmpty())
        cmd["name"] = name.trimmed();
    return send(cmd);
}

bool EngineClient::addLink(const QString &slot, const QString &link) {
    QVariantMap cmd{{"cmd", "add_link"}, {"link", link.trimmed()}};
    if (!slot.isEmpty())
        cmd["slot"] = slot;
    return send(cmd);
}

void EngineClient::handleMessage(const QString &text) {
    const QJsonObject m = QJsonDocument::fromJson(text.toUtf8()).object();
    const QString type = m.value("type").toString();
    if (type == "hello") {
        m_engineVersion = m.value("engine").toString();
        emit connectedChanged();
        const int protocol = m.value("protocol").toInt();
        if (protocol != Protocol)
            emit engineError(tr("The engine speaks protocol %1; this client speaks %2. Update the one that is older.").arg(protocol).arg(Protocol), "protocol", QString());
    } else if (type == "state") {
        m_state = m;
        m_state.remove("type");
        const QJsonValue now = m_state.value("now");
        m_pos = now.isObject() ? now.toObject().value("pos").toDouble() : 0;
        m_fade = now.isObject() ? now.toObject().value("fade").toDouble() : 0;
        m_clock = m_state.value("clock").toDouble();
        emit stateChanged();
        emit ticked();
    } else if (type == "tick") {
        m_pos = m.value("pos").toDouble();
        m_fade = m.value("fade").toDouble();
        m_clock = m.value("clock").toDouble();
        emit ticked();
    } else if (type == "sessions") {
        m_sessions = m.value("list").toArray().toVariantList();
        emit sessionsChanged();
    } else if (type == "spotify") {
        QJsonObject s = m;
        s.remove("type");
        m_spotify = s.toVariantMap();
        emit spotifyChanged();
    } else if (type == "audio") {
        QJsonObject a = m;
        a.remove("type");
        m_audio = a.toVariantMap();
        emit audioChanged();
    } else if (type == "deck") {
        m_deck = m;
        emit deckChanged();
    } else if (type == "toast") {
        emit toast(m.value("text").toString());
    } else if (type == "error") {
        emit engineError(m.value("text").toString(), m.value("code").toString(), m.value("name").toString());
    }
}

QVariantList EngineClient::slotList() const { return m_state.value("slots").toArray().toVariantList(); }
QVariantList EngineClient::queue() const { return m_state.value("queue").toArray().toVariantList(); }
QVariant EngineClient::now() const {
    const QJsonValue v = m_state.value("now");
    return v.isObject() ? QVariant(v.toObject().toVariantMap()) : QVariant();
}
int EngineClient::homeScore() const { return m_state.value("score").toObject().value("home").toInt(); }
int EngineClient::awayScore() const { return m_state.value("score").toObject().value("away").toInt(); }
int EngineClient::period() const { return m_state.value("period").toInt(1); }
bool EngineClient::clockRunning() const { return m_state.value("clockRun").toBool(); }
bool EngineClient::autoAdvance() const { return m_state.value("auto").toBool(true); }
QVariantMap EngineClient::teams() const {
    QVariantMap t = m_state.value("teams").toObject().toVariantMap();
    if (t.isEmpty())
        t = {{"home", QVariantMap{{"name", "Home"}, {"short", "HOM"}}}, {"away", QVariantMap{{"name", "Away"}, {"short", "AWY"}}}};
    return t;
}
QString EngineClient::session() const { return m_state.value("session").toString(); }
bool EngineClient::dirty() const { return m_state.value("dirty").toBool(); }

QVariantMap EngineClient::slotById(const QString &id) const {
    for (const QJsonValue &s : m_state.value("slots").toArray())
        if (s.toObject().value("id").toString() == id)
            return s.toObject().toVariantMap();
    return {};
}

QVariantMap EngineClient::trackAt(const QJsonObject &n) const {
    const int i = n.value("i").toInt();
    if (n.value("kind").toString() == "queue")
        return m_state.value("queue").toArray().at(i).toObject().toVariantMap();
    for (const QJsonValue &s : m_state.value("slots").toArray())
        if (s.toObject().value("id").toString() == n.value("id").toString())
            return s.toObject().value("tracks").toArray().at(i).toObject().toVariantMap();
    return {};
}

QVariant EngineClient::nowTrack() const {
    const QJsonValue n = m_state.value("now");
    if (!n.isObject())
        return {};
    const QVariantMap t = trackAt(n.toObject());
    return t.isEmpty() ? QVariant() : QVariant(t);
}

QVariant EngineClient::resumeTrack() const {
    const QJsonValue r = m_state.value("resume");
    if (!r.isObject())
        return {};
    const QVariantMap t = trackAt(r.toObject());
    return t.isEmpty() ? QVariant() : QVariant(t);
}
