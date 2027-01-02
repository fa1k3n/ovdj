#include "ovcpautomation.h"

#include "ovcpclient.h"
#include "ovcprules.h"
#include "ovcpline.h"
#include "language.h"

#include <QDateTime>
#include <QJsonArray>
#include <QJsonDocument>
#include <QLocale>
#include <QRegularExpression>

#include <algorithm>
#include <functional>

static constexpr int LogLines = 300;

static QString compact(const QJsonObject &o) { return QString::fromUtf8(QJsonDocument(o).toJson(QJsonDocument::Compact)); }

/// A script's words: one text, or one for each language with English always there.
static QString words(const QJsonValue &v) {
    if (!v.isObject())
        return v.toString();
    const QJsonObject o = v.toObject();
    const QString own = o.value(QLocale().name().left(2)).toString();
    return own.isEmpty() ? o.value("en").toString() : own;
}

OvcpAutomation::OvcpAutomation(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {
    const auto fresh = [this] {
        clear();
        if (m_client->connected() && m_client->access() != "none") {
            readScripts();
            readLog();
        }
        emit changed();
    };
    m_count.setInterval(200);
    connect(&m_count, &QTimer::timeout, this, &OvcpAutomation::counted);
    connect(client, &OvcpClient::connectedChanged, this, fresh);
    connect(client, &OvcpClient::accessChanged, this, fresh);
    connect(client, &OvcpClient::stateChanged, this, [this] {
        if (m_id && instance(m_id).isEmpty())
            m_id = 0; // removed, here or by another screen
        readAlerts();
        emit changed();
    });
    connect(client, &OvcpClient::event, this, [this](const QString &name, const QJsonObject &body) {
        if (name == "AUTOMATIONSCRIPTS") {
            readScripts();
            if (!m_reading.isEmpty())
                read(m_reading.value("id").toString()); // it may be the one that was changed
        } else if (name == "AUTOMATIONLOG") {
            m_log << body;
            if (m_log.size() > LogLines)
                m_log.removeFirst();
            emit changed();
        }
    });
}

/// The alerts as the state has them. The server says one when it is new or changed, with what is left at that moment.
void OvcpAutomation::readAlerts() {
    QList<Alert> now;
    QSet<QString> closed;
    bool same = true;
    for (const QJsonValue &v : m_client->state().value("alerts").toArray()) {
        const QJsonObject a = v.toObject();
        const auto was = std::find_if(m_alerts.cbegin(), m_alerts.cend(), [&](const Alert &o) { return o.is == a; });
        if (was != m_alerts.cend()) {
            now << *was;
        } else {
            same = false;
            now << Alert{a, {}};
            now.last().since.start();
        }
        if (m_closed.contains(a.value("id").toString()))
            closed << a.value("id").toString();
    }
    same &= now.size() == m_alerts.size();
    m_alerts = now;
    m_closed = closed;
    if (same)
        return;
    if (now.isEmpty())
        m_count.stop();
    else
        m_count.start();
    emit counted();
}

QVariantList OvcpAutomation::alerts() const {
    QList<QPair<qint64, QVariantMap>> all;
    for (const Alert &a : m_alerts) {
        const QString id = a.is.value("id").toString();
        const bool counts = a.is.contains("left");
        const qint64 ms = counts ? qint64(a.is.value("left").toDouble()) - a.since.elapsed() : 0;
        // over, also when the server cannot say so any more
        if (m_closed.contains(id) || (counts && ms <= 0))
            continue;
        // the last second is 0:01, and 0:00 is the moment itself
        const qint64 left = (ms + 999) / 1000;
        all << qMakePair(ms, QVariantMap{{"id", id},
                                         {"text", words(a.is.value("text"))},
                                         {"time", counts ? QString("%1:%2").arg(left / 60).arg(left % 60, 2, 10, QChar('0')) : QString()},
                                         {"soon", counts && left < 10},
                                         {"deck", a.is.value("deck").toBool()}});
    }
    std::stable_sort(all.begin(), all.end(), [](const auto &a, const auto &b) { return a.first < b.first; });
    QVariantList out;
    for (const auto &a : all)
        out << a.second;
    return out;
}

QVariantMap OvcpAutomation::deckAlert() const {
    for (const QVariant &a : alerts())
        if (a.toMap().value("deck").toBool())
            return a.toMap();
    return {};
}

void OvcpAutomation::closeAlert(const QString &id) {
    m_closed << id;
    emit counted();
}

void OvcpAutomation::clear() {
    m_scripts = {};
    m_log.clear();
    m_folder.clear();
    m_new.clear();
    m_draft = {};
    m_reading.clear();
    m_id = 0;
    m_known = false;
}

void OvcpAutomation::ask(const QString &line, std::function<void(const OvcpMessage &)> done) {
    if (!m_client->connected()) {
        emit refused(tr("Not connected to Engine"));
        return;
    }
    m_client->request(line, [this, done](const OvcpMessage &m) {
        if (!m.ok()) {
            const QString why = m.head.section(" ERROR ", 1).section(" FAILED ", -1);
            const QString no = OvcpRules::mayNot(m);
            emit refused(!no.isEmpty() ? no : why.isEmpty() || why == m.head ? tr("Engine did not do it") : why);
            emit changed(); // what was set is as it was
        } else if (done) {
            done(m);
        }
    });
}

void OvcpAutomation::readScripts() {
    m_client->request("AUTOMATION", [this](const OvcpMessage &m) {
        m_known = m.ok();
        m_folder = m.ok() ? m.json().value("folder").toString() : QString();
        emit changed();
    });
    m_client->request("AUTOMATION SCRIPTS", [this](const OvcpMessage &m) {
        if (!m.ok())
            return;
        m_scripts = {};
        for (const QString &l : m.body)
            if (const QJsonObject s = QJsonDocument::fromJson(l.toUtf8()).object(); !s.isEmpty())
                m_scripts[s.value("id").toString()] = s;
        emit changed();
    });
}

void OvcpAutomation::readLog() {
    m_client->request(QString("AUTOMATION LOG %1").arg(LogLines), [this](const OvcpMessage &m) {
        if (!m.ok())
            return;
        m_log.clear();
        for (const QString &l : m.body)
            if (const QJsonObject e = QJsonDocument::fromJson(l.toUtf8()).object(); !e.isEmpty())
                m_log << e;
        emit changed();
    });
}

// ---------- as it is shown ----------

QJsonObject OvcpAutomation::instance(int id) const {
    for (const QJsonValue &v : m_client->state().value("automation").toArray())
        if (v.toObject().value("id").toInt() == id)
            return v.toObject();
    return {};
}

QJsonObject OvcpAutomation::script(const QString &id) const { return m_scripts.value(id).toObject(); }

QString OvcpAutomation::title(const QJsonObject &i) const {
    const QString own = i.value("name").toString(), id = i.value("script").toString();
    if (!own.isEmpty())
        return own;
    const QString name = words(script(id).value("name"));
    return name.isEmpty() ? id : name;
}

QString OvcpAutomation::laneName(const QString &addr) const {
    const QJsonObject bus = m_client->state().value("channels").toObject().value(addr.section('-', 0, 0)).toObject();
    const QString name = bus.value("layers").toObject().value(addr.section('-', 1, 1)).toObject().value("name").toString();
    return name.isEmpty() ? addr : name;
}

QString OvcpAutomation::shown(const QJsonObject &p, const QJsonValue &v) const {
    const QString type = p.value("type").toString();
    if (v.isNull() || v.isUndefined())
        return "–";
    if (type == "lane")
        return laneName(v.toString());
    if (type == "players")
        return QString::number(v.toArray().size());
    if (type == "toggle")
        return v.toBool() ? tr("On") : tr("Off");
    if (type == "choice") {
        for (const QJsonValue &o : p.value("of").toArray())
            if (o.toObject().value("value") == v)
                return words(o.toObject().value("label"));
        return v.toString();
    }
    if (type == "seconds")
        return tr("%1 s").arg(QLocale().toString(v.toDouble(), 'g', 6));
    return v.isDouble() ? QLocale().toString(v.toDouble(), 'g', 8) : v.toString();
}

QVariantList OvcpAutomation::instances() const {
    QVariantList out;
    for (const QJsonValue &v : m_client->state().value("automation").toArray()) {
        const QJsonObject i = v.toObject(), s = script(i.value("script").toString()), given = i.value("params").toObject();
        QString says = words(s.value("line"));
        for (const QJsonValue &x : s.value("params").toArray()) {
            const QJsonObject p = x.toObject();
            const QString key = p.value("key").toString();
            says.replace('{' + key + '}', shown(p, given.contains(key) ? given.value(key) : p.value("default")));
        }
        const QString fired = i.value("fired").toString();
        out << QVariantMap{{"id", i.value("id").toInt()},
                           {"title", title(i)},
                           {"on", i.value("on").toBool()},
                           {"runs", i.value("runs").toBool()},
                           {"says", says},
                           {"error", i.value("error").toString()},
                           {"fired", fired.mid(11, 5)}};
    }
    return out;
}

QVariantList OvcpAutomation::scripts() const {
    QVariantList shipped, own;
    for (const QJsonValue &v : m_scripts) {
        const QJsonObject s = v.toObject();
        const bool is = s.value("shipped").toBool();
        (is ? shipped : own) << QVariantMap{{"id", s.value("id").toString()},
                                            {"title", words(s.value("name"))},
                                            {"about", words(s.value("about"))},
                                            {"shipped", is},
                                            {"error", s.value("error").toString()}};
    }
    return own + shipped;
}

QVariantList OvcpAutomation::log() const { return lines(false); }

QVariantList OvcpAutomation::alerted() const { return lines(true); }

QVariantList OvcpAutomation::lines(bool alerts) const {
    static const QRegularExpression addr("\\b\\d+-\\d+\\b");
    QVariantList out;
    for (qsizetype i = m_log.size() - 1; i >= 0; --i) {
        const QJsonObject e = Language::told(m_log[i]);
        const QString kind = e.value("kind").toString();
        if ((kind == "alert") != alerts)
            continue;
        QString line = e.value("line").toString(), text = e.contains("words") ? words(e.value("words")) : e.value("text").toString();
        // the lanes by their names; not within a song's
        if (!line.contains('"')) {
            QString named;
            qsizetype from = 0;
            for (auto it = addr.globalMatch(line); it.hasNext();) {
                const QRegularExpressionMatch m = it.next();
                named += line.mid(from, m.capturedStart() - from) + laneName(m.captured());
                from = m.capturedEnd();
            }
            line = named + line.mid(from);
        }
        if (kind == "refused")
            text = tr("%1: refused (%2)").arg(line, text);
        out << QVariantMap{{"time", e.value("at").toString().mid(11, 8)},
                           {"title", title(e)},
                           {"text", text.isEmpty() ? line : text},
                           {"bad", kind == "refused" || kind == "error"}};
    }
    return out;
}

QString OvcpAutomation::chosenScript() const { return m_new.isEmpty() ? instance(m_id).value("script").toString() : m_new; }

QJsonObject OvcpAutomation::given() const { return m_new.isEmpty() ? instance(m_id).value("params").toObject() : m_draft; }

OvcpAutomation::One OvcpAutomation::one(const QString &whose) const {
    if (whose.isEmpty())
        return {m_new.isEmpty() ? m_id : 0, chosenScript()};
    if (whose.startsWith('#')) {
        const int id = whose.mid(1).toInt();
        return {id, instance(id).value("script").toString()};
    }
    return {0, whose == "+" + m_new ? m_new : QString()};
}

QJsonObject OvcpAutomation::param(const QString &key, const QString &of) const {
    for (const QJsonValue &v : script(of).value("params").toArray())
        if (v.toObject().value("key").toString() == key)
            return v.toObject();
    return {};
}

QJsonValue OvcpAutomation::value(const QJsonObject &p) const {
    const QString key = p.value("key").toString();
    const QJsonObject g = given();
    return g.contains(key) ? g.value(key) : p.value("default");
}

QVariantMap OvcpAutomation::chosen() const {
    const QJsonObject i = m_new.isEmpty() ? instance(m_id) : QJsonObject{{"script", m_new}, {"on", true}};
    if (i.isEmpty())
        return {};
    const QJsonObject s = script(i.value("script").toString()), hands = s.value("handover").toObject(), g = given();
    QVariantList fields;
    bool ready = !s.isEmpty() && !s.contains("error");
    for (const QJsonValue &v : s.value("params").toArray()) {
        const QJsonObject p = v.toObject(), when = p.value("when").toObject();
        const QString key = p.value("key").toString();
        const QJsonValue is = value(p);
        const bool none = is.isNull() || is.isUndefined(), optional = p.value("optional").toBool();
        ready = ready && (!none || optional);
        // what depends on another setting, which has another value now
        if (!when.isEmpty() && value(param(when.begin().key())) != when.begin().value())
            continue;
        QVariantList of;
        for (const QJsonValue &o : p.value("of").toArray())
            of << QVariantMap{{"value", o.toObject().value("value").toString()}, {"label", words(o.toObject().value("label"))}};
        // a lane does not go over to itself
        const QString other = key == hands.value("from").toString() ? hands.value("to").toString() : key == hands.value("to").toString() ? hands.value("from").toString() : QString();
        fields << QVariantMap{{"key", key},
                              {"type", p.value("type").toString()},
                              {"label", words(p.value("label"))},
                              {"value", none ? QVariant() : is.toVariant()},
                              {"text", none ? QString() : shown(p, is)},
                              {"given", g.contains(key)},
                              {"optional", optional},
                              {"side", p.value("side").toString()},
                              {"of", of},
                              {"but", other.isEmpty() ? QString() : value(param(other)).toString()}};
    }
    return {{"id", i.value("id").toInt()},
            {"whose", m_new.isEmpty() ? QString("#%1").arg(m_id) : "+" + m_new},
            {"script", i.value("script").toString()},
            {"title", title(i)},
            {"plain", words(s.value("name"))},
            {"about", words(s.value("about"))},
            {"own", i.value("name").toString()},
            {"on", i.value("on").toBool()},
            {"error", i.value("error").toString()},
            {"ready", ready},
            {"fields", fields}};
}

// ---------- what is done ----------

void OvcpAutomation::choose(int id) {
    drop();
    m_id = id;
    emit changed();
}

void OvcpAutomation::openLane(const QString &lane) {
    for (const QJsonValue &v : m_client->state().value("automation").toArray())
        if (v.toObject().value("handover").toString() == lane)
            choose(v.toObject().value("id").toInt());
    emit asked();
}

void OvcpAutomation::drop() {
    m_id = 0;
    m_new.clear();
    m_draft = {};
    m_reading.clear();
    emit changed();
}

void OvcpAutomation::begin(const QString &id) {
    drop();
    m_new = id;
    emit changed();
}

void OvcpAutomation::add() {
    if (m_new.isEmpty())
        return;
    ask("AUTOMATION ADD " + OvcpLine::quote(m_new) + " PARAMS " + compact(m_draft), [this](const OvcpMessage &m) { choose(m.json().value("id").toInt()); });
}

// a field hands over what was typed also when another is chosen, in the middle of that change (#974)
void OvcpAutomation::later() { QMetaObject::invokeMethod(this, &OvcpAutomation::changed, Qt::QueuedConnection); }

void OvcpAutomation::set(const QString &key, const QVariant &to, const QString &whose) {
    const One it = one(whose);
    if (it.script.isEmpty())
        return;
    const QJsonValue v = QJsonValue::fromVariant(to);
    if (!it.id) {
        if (v.isNull())
            m_draft.remove(key);
        else
            m_draft[key] = v;
        later();
    } else {
        ask(QString("AUTOMATION SET %1 PARAMS ").arg(it.id) + compact({{key, v}}));
    }
}

void OvcpAutomation::type(const QString &key, const QString &text, const QString &whose) {
    const QJsonObject p = param(key, one(whose).script);
    static const QRegularExpression number("-?\\d+(?:[.,]\\d+)?");
    const QRegularExpressionMatch m = number.match(text);
    if (p.isEmpty() || !m.hasMatch()) {
        later();
        return;
    }
    const double n = m.captured().replace(',', '.').toDouble();
    set(key, qBound(p.value("min").toDouble(), n, p.value("max").toDouble()), whose);
}

void OvcpAutomation::setPlayer(const QString &key, int number, const QString &clip) {
    QJsonArray all;
    for (const QJsonValue &v : value(param(key)).toArray())
        if (v.toObject().value("number").toInt() != number)
            all << v;
    if (!clip.isEmpty())
        all << QJsonObject{{"number", number}, {"clip", clip}};
    QList<QJsonValue> sorted(all.begin(), all.end());
    std::sort(sorted.begin(), sorted.end(), [](const QJsonValue &a, const QJsonValue &b) { return a["number"].toInt() < b["number"].toInt(); });
    QVariantList out;
    for (const QJsonValue &v : std::as_const(sorted))
        out << v.toVariant();
    set(key, out.isEmpty() ? QVariant() : QVariant(out));
}

void OvcpAutomation::removePlayer(const QString &key, int number) { setPlayer(key, number, {}); }

void OvcpAutomation::step(const QString &key, int by) {
    const QJsonObject p = param(key);
    const double now = value(p).toDouble(p.value("min").toDouble());
    // from a minute up in tens
    const double one = p.value("type").toString() == "seconds" && (now > 60 || (now == 60 && by > 0)) ? 10 : 1;
    set(key, qBound(p.value("min").toDouble(), now + by * one, p.value("max").toDouble()));
}

void OvcpAutomation::rename(const QString &name, const QString &whose) {
    const One it = one(whose);
    if (it.id && !it.script.isEmpty() && name.trimmed() != instance(it.id).value("name").toString())
        ask(QString("AUTOMATION SET %1 NAME ").arg(it.id) + OvcpLine::quote(name.trimmed()));
}

void OvcpAutomation::setOn(int id, bool on) { ask(QString("AUTOMATION SET %1 %2").arg(id).arg(on ? "ON" : "OFF")); }

void OvcpAutomation::remove(int id) { ask(QString("AUTOMATION REMOVE %1").arg(id)); }

void OvcpAutomation::read(const QString &id) {
    ask("AUTOMATION SCRIPT " + OvcpLine::quote(id), [this](const OvcpMessage &m) {
        const QJsonObject s = m.json();
        m_reading = {{"id", s.value("id").toString()}, {"file", s.value("id").toString() + ".lua"}, {"shipped", s.value("shipped").toBool()}, {"text", s.value("text").toString()}};
        emit changed();
    });
}

void OvcpAutomation::closeReading() {
    m_reading.clear();
    emit changed();
}
