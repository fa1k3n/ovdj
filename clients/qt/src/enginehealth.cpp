#include "enginehealth.h"

#include "ovcpclient.h"
#include "ovcprules.h"

#include <QTimeZone>

#include <algorithm>
#include <cmath>

/// Points in the hour, and in a minute of it.
static constexpr int Hour = 360, Minute = 6;
/// A device's delay is drawn as at least so many.
static constexpr int Few = 30;
/// Weaker than this, dBm, and it may drop out.
static constexpr double Weak = -70;
/// A game that has just begun is drawn as at least so long.
static constexpr double Least = 10 * 60000.0;

EngineHealth::EngineHealth(OvcpClient *client, std::function<QDateTime()> now, QObject *parent)
    : QObject(parent), m_client(client), m_clock(now ? now : [] { return QDateTime::currentDateTime(); }) {
    connect(client, &OvcpClient::connectedChanged, this, [this] {
        forget();
        ask();
    });
    connect(client, &OvcpClient::accessChanged, this, [this] {
        m_asked = false;
        ask();
    });
    connect(client, &OvcpClient::event, this, [this](const QString &name, const QJsonObject &body) { if (name == "HEALTH") heard(body); });
}

void EngineHealth::setOpen(bool open) {
    if (std::exchange(m_open, open) == open)
        return;
    ask();
    emit changed();
}

void EngineHealth::setGame(bool game) {
    if (std::exchange(m_game, game) == game)
        return;
    // when the game began is only in all of it
    m_asked = false;
    ask();
    emit changed();
}

void EngineHealth::ask() {
    if (!m_open || m_asked || !m_client->connected() || m_client->access().isEmpty() || m_client->access() == "none")
        return;
    m_asked = true;
    m_client->request("SUBSCRIBE HEALTH", [this](const OvcpMessage &m) {
        m_why = m.ok() ? QString() : QString::number(m.code);
        emit changed();
    });
}

void EngineHealth::forget() {
    m_asked = false;
    m_why.clear();
    m_now = m_limits = m_hour = m_long = {};
    m_marks = {};
    m_delays.clear();
    emit changed();
}

void EngineHealth::heard(const QJsonObject &body) {
    m_at = body.value("at").toDouble();
    m_ours = m_clock().toMSecsSinceEpoch();
    m_now = body.value("now").toObject();
    m_limits = body.value("limits").toObject();
    if (body.contains("hour")) {
        m_hour = body.value("hour").toObject();
        m_long = body.value("game").toObject();
        m_marks = body.value("marks").toArray();
        m_since = 0;
    } else {
        const QJsonObject point = body.value("point").toObject();
        qsizetype had = 0;
        for (const QJsonValue &v : std::as_const(m_hour))
            had = std::max(had, v.toArray().size());
        QStringList keys = m_hour.keys();
        for (const QString &k : point.keys())
            if (!keys.contains(k))
                keys << k;
        for (const QString &k : std::as_const(keys)) {
            if (k == "every")
                continue;
            QJsonArray a = m_hour.value(k).toArray();
            while (a.size() < had) // known for the first time
                a.prepend(QJsonValue::Null);
            a.append(point.contains(k) ? point.value(k) : QJsonValue(QJsonValue::Null));
            while (a.size() > Hour)
                a.removeFirst();
            m_hour[k] = a;
        }
        for (const QJsonValue &v : body.value("marks").toArray()) {
            const QJsonObject m = v.toObject();
            const auto same = [&m](const QJsonValue &x) { return x["at"] == m["at"] && x["what"] == m["what"] && x["name"] == m["name"]; };
            if (const auto old = std::find_if(m_marks.begin(), m_marks.end(), same); old != m_marks.end())
                *old = m;
            else
                m_marks.append(m);
        }
        // the game by the minute, and whether it is still the same one, is Engine's to say
        if (++m_since >= Minute && m_game && m_open) {
            m_since = 0;
            m_asked = false;
            ask();
        }
    }
    QHash<QString, QVariantList> delays;
    for (const QJsonValue &v : m_now.value("devices").toArray()) {
        const QString name = v["name"].toString();
        if (delays.contains(name))
            continue;
        QVariantList l = m_delays.value(name);
        if (!body.contains("hour") || l.isEmpty())
            l << v["delay"].toVariant();
        delays[name] = l.mid(std::max<qsizetype>(0, l.size() - Hour));
    }
    m_delays = delays;
    emit changed();
}

QString EngineHealth::why() const {
    if (!m_client->connected())
        return tr("Not connected to Engine.");
    if (m_client->access() == "none")
        return tr("This computer must be paired first.");
    if (m_why == "503" || m_why == "403")
        return tr("Only a DJ or an Admin can see how Engine is.");
    if (!m_why.isEmpty())
        return tr("This Engine is too old to say how it is. Update it.");
    return there() ? QString() : tr("Asking Engine …");
}

double EngineHealth::every() const { return (m_game ? m_long : m_hour).value("every").toDouble(m_game ? 60000 : 10000); }

double EngineHealth::width() const {
    if (!m_game)
        return 3600000;
    qsizetype n = 0;
    for (const QJsonValue &v : m_long)
        n = std::max(n, v.toArray().size());
    return std::max(Least, n * every());
}

QString EngineHealth::clock(double ms) const { return QDateTime::fromMSecsSinceEpoch(qint64(ms), m_clock().timeZone()).toString("HH:mm"); }
QString EngineHealth::at(double engineMs) const { return clock(m_ours - m_at + engineMs); }

QVariantMap EngineHealth::span() const { return {{"from", m_ours - width()}, {"to", m_ours}}; }

QStringList EngineHealth::times() const {
    QStringList all;
    for (int i = 0; i < 5; ++i)
        all << clock(m_ours - width() * (4 - i) / 4);
    return all;
}

QVariantList EngineHealth::points(const QString &key) const { return (m_game ? m_long : m_hour).value(key).toArray().toVariantList(); }

QJsonValue EngineHealth::last(const QString &key) const {
    const QJsonArray a = m_hour.value(key).toArray();
    return a.isEmpty() ? QJsonValue(QJsonValue::Null) : a.last();
}

static QString whole(double x) { return QString::number(qRound(x)); }

static double highest(const QVariantList &points) {
    double most = 0;
    for (const QVariant &p : points)
        most = std::max(most, p.toDouble());
    return most;
}

static double inLastMinute(const QJsonArray &a) {
    double n = 0;
    for (qsizetype i = std::max<qsizetype>(0, a.size() - Minute); i < a.size(); ++i)
        n += a.at(i).toDouble();
    return n;
}

QVariantMap EngineHealth::top() const {
    if (!there())
        return {};
    const QJsonArray says = m_now.value("says").toArray();
    const QString is = m_now.value("is").toString();
    QStringList title, text;
    for (const QJsonValue &s : says)
        title << s["text"].toString();
    if (is == "ok") {
        if (const QJsonValue t = last("temp"); t.isDouble())
            text << tr("%1 °C").arg(whole(t.toDouble()));
        double gaps = 0;
        for (const QJsonValue &v : m_hour.value("dropouts").toArray())
            gaps += v.toDouble();
        text << (gaps == 0 ? tr("no dropouts in the last hour") : gaps == 1 ? tr("1 dropout in the last hour") : tr("%1 dropouts in the last hour").arg(whole(gaps)));
        const qsizetype n = m_now.value("devices").toArray().size();
        text << (n == 1 ? tr("1 device") : tr("%1 devices").arg(n));
        if (const QJsonValue s = last("site"); s.isDouble())
            text << tr("the live data is %1 s old").arg(whole(s.toDouble()));
        QString all = text.join(", ");
        return {{"is", is}, {"title", title.join(" · ")}, {"text", all.left(1).toUpper() + all.mid(1)}};
    }
    return {{"is", is}, {"title", title.join(" · ")}, {"text", says.at(0)["do"].toString()}};
}

/// Up to the next of a scale's round numbers.
static double upTo(double x, double by) { return std::ceil(x / by) * by; }

QVariantMap EngineHealth::graphs() const {
    QVariantMap all;
    if (!there())
        return all;
    const auto graph = [&](const QString &key, const QString &unit, double low, double high, const QVariantList &ticks, const QVariantList &limits = {}) {
        const QJsonValue v = last(key);
        all[key] = QVariantMap{{"points", points(key)}, {"every", every()}, {"value", v.isDouble() ? whole(v.toDouble()) : "–"}, {"unit", unit}, {"low", low}, {"high", high}, {"ticks", ticks}, {"limits", limits}, {"empty", QString()}};
    };
    if (const QVariantList t = points("temp"); !t.isEmpty()) {
        const QJsonArray l = m_limits.value("temp").toArray();
        double low = 40;
        for (const QVariant &p : t)
            if (!p.isNull())
                low = std::min(low, std::floor(p.toDouble() / 10) * 10);
        const double high = std::max(upTo(highest(t), 10), l.isEmpty() ? 90 : l.last().toDouble() + 10);
        QVariantList limits;
        if (l.size() == 2)
            limits = {QVariantMap{{"at", l[0].toDouble()}, {"text", tr("Hot, %1 °C").arg(whole(l[0].toDouble()))}}, QVariantMap{{"at", l[1].toDouble()}, {"text", tr("Slows down, %1 °C").arg(whole(l[1].toDouble()))}}};
        graph("temp", tr("°C"), low, high, {low, low + 20, high}, limits);
    }
    if (!points("cpu").isEmpty())
        graph("cpu", "%", 0, 100, {0, 50, 100});
    {
        const QVariantList p = points("press");
        const double high = std::max(200.0, upTo(highest(p), 200));
        graph("press", tr("ms"), 0, high, {0, high / 2, high});
        // the last one there was, however long ago
        QVariantMap g = all["press"].toMap();
        const QJsonArray a = m_hour.value("press").toArray();
        for (qsizetype i = a.size(); i-- > 0 && g["value"] == "–";)
            if (a[i].isDouble())
                g["value"] = whole(a[i].toDouble());
        if (highest(p) <= 0)
            g["empty"] = m_game ? tr("No song started by a press in this game") : tr("No song started by a press in the last hour");
        if (g["value"] == "–")
            g["value"] = g["unit"] = QString();
        all["press"] = g;
    }
    if (m_now.contains("site") && !points("site").isEmpty()) {
        const double high = std::max(90.0, upTo(highest(points("site")), 90));
        const double late = m_limits.value("site").toArray().at(0).toDouble(60);
        graph("site", tr("s · %1").arg(OvcpRules::siteName(m_now.value("site").toString())), 0, high, {0, high / 3, high}, {QVariantMap{{"at", late}, {"text", tr("Late, %1 s").arg(whole(late))}}});
    }
    {
        // by the minute in both
        QVariantList a = points("dropouts"), by;
        if (m_game) {
            by = a;
        } else {
            for (qsizetype end = a.size(); end > 0; end -= Minute) {
                double n = 0;
                for (qsizetype i = std::max<qsizetype>(0, end - Minute); i < end; ++i)
                    n += a[i].toDouble();
                by.prepend(n);
            }
        }
        const double most = highest(by), high = std::max(4.0, upTo(most, 2));
        all["dropouts"] = QVariantMap{{"points", by}, {"every", 60000}, {"value", whole(inLastMinute(m_hour.value("dropouts").toArray()))}, {"unit", tr("in the last minute")}, {"low", 0}, {"high", high},
                                      {"ticks", most > 0 ? QVariantList{0, high / 2, high} : QVariantList{0}}, {"limits", QVariantList()},
                                      {"empty", most > 0 ? QString() : m_game ? tr("No dropouts in this game") : tr("No dropouts in the last hour")}};
    }
    return all;
}

QVariantList EngineHealth::gaps(const QString &what, const QString &name) const {
    QVariantList all;
    const double w = width(), from = m_at - w;
    for (const QJsonValue &m : m_marks) {
        if (m["what"].toString() != what || (!name.isEmpty() && m["name"].toString() != name))
            continue;
        const double a = m["at"].toDouble(), b = m["for"].isDouble() ? a + m["for"].toDouble() : m_at;
        if (b > from)
            all << QVariant(QVariantList{std::max(0.0, (a - from) / w), std::clamp((b - from) / w, 0.0, 1.0)});
    }
    return all;
}

QJsonObject EngineHealth::lastMark(const QString &what) const {
    for (qsizetype i = m_marks.size(); i-- > 0;)
        if (m_marks[i]["what"].toString() == what && (!m_marks[i]["for"].isDouble() || m_marks[i]["at"].toDouble() + m_marks[i]["for"].toDouble() > m_at - width()))
            return m_marks[i].toObject();
    return {};
}

QVariantList EngineHealth::uses() const {
    QVariantList all;
    if (!there())
        return all;
    const auto row = [&](const QString &key, const QString &name, double high, const QString &unit) {
        if (const QVariantList p = points(key); !p.isEmpty())
            all << QVariantMap{{"is", key}, {"name", name}, {"points", p}, {"high", std::max(high, highest(p))}, {"value", last(key).isDouble() ? whole(last(key).toDouble()) : "–"}, {"unit", unit}};
    };
    row("cpu_engine", tr("OV DJ Engine"), 40, "%");
    row("cpu_spotify", tr("Spotify"), 40, "%");
    row("cpu_sound", tr("System sound"), 40, "%");
    const double gb = m_now.value("memory_mb").toDouble() / 1024;
    row("memory", tr("Memory"), 100, tr("% of %1 GB").arg(whole(std::ceil(gb))));
    const bool pi = m_now.contains("power");
    if (const QJsonArray d = m_now.value("disk_mb").toArray(); d.size() == 2)
        all << QVariantMap{{"is", "disk"}, {"name", pi ? tr("Card") : tr("Disk")}, {"text", tr("free")}, {"value", whole(std::floor(d[0].toDouble() / 1000))}, {"unit", tr("of %1 GB").arg(whole(d[1].toDouble() / 1000))}};
    if (pi)
        all << QVariantMap{{"is", "power"}, {"name", tr("Power")}, {"gaps", gaps("power")}, {"value", m_now.value("power").toString() == "weak" ? tr("Too weak") : tr("Good")}};
    row("fan", tr("Fan"), 5000, tr("rpm"));
    return all;
}

QVariantMap EngineHealth::outputs() const {
    if (!there())
        return {};
    QVariantList rows;
    for (const QJsonValue &o : m_now.value("outputs").toArray()) {
        const QString name = o["name"].toString(), state = o["state"].toString(), called = o["channel"].isString() ? tr("Headphones") : name;
        // Music and Effects on the same sound card are one row (#744), as wrong as the worse of them
        const auto same = std::find_if(rows.begin(), rows.end(), [&](const QVariant &r) { return r.toMap()["name"] == called; });
        const bool wrong = state == "lost" || state == "missing";
        if (same != rows.end()) {
            if (!wrong || same->toMap()["wrong"].toBool())
                continue;
            rows.erase(same);
        }
        rows << QVariantMap{{"name", called}, {"gaps", gaps("output", name)},
                            {"value", state == "ok" ? tr("Ready") : state == "lost" ? tr("Lost") : state == "missing" ? tr("Not found") : tr("No sound")}, {"wrong", wrong}};
    }
    QString note;
    if (const QJsonObject m = lastMark("output"); !m.isEmpty())
        note = m["for"].isDouble() ? tr("%1 was lost %2, back after %3 s").arg(m["name"].toString(), at(m["at"].toDouble()), whole(m["for"].toDouble() / 1000)) : tr("%1 has been lost since %2").arg(m["name"].toString(), at(m["at"].toDouble()));
    return {{"rows", rows}, {"note", note}};
}

QVariantList EngineHealth::devices() const {
    QVariantList all;
    if (!there())
        return all;
    for (const QJsonValue &d : m_now.value("devices").toArray()) {
        const QString by = d["by"].toString();
        QString how = by == "wifi" ? tr("Wi-Fi") : by == "cable" ? tr("Cable") : QString();
        if (d["signal"].isDouble())
            how += " · " + (d["signal"].toDouble() < Weak ? tr("weak") : tr("good"));
        // since it was first heard of here; the last of them is now
        QVariantList p = m_delays.value(d["name"].toString());
        while (p.size() < Few)
            p.prepend(QVariant());
        all << QVariantMap{{"name", d["name"].toString()}, {"text", how}, {"points", d["delay"].isDouble() ? p : QVariantList()}, {"high", std::max(60.0, highest(p))},
                           {"value", d["delay"].isDouble() ? whole(std::ceil(d["delay"].toDouble())) : "–"}, {"unit", d["delay"].isDouble() ? tr("ms") : QString()}};
    }
    return all;
}

QVariantMap EngineHealth::wifi() const {
    const QJsonObject w = m_now.value("wifi").toObject();
    if (!there() || w.isEmpty())
        return {};
    if (w.value("is").toString() == "own") {
        int on = 0;
        for (const QJsonValue &d : m_now.value("devices").toArray())
            on += d["by"].toString() == "wifi";
        return {{"title", tr("Wi-Fi")}, {"value", tr("Its own")}, {"note", QString()},
                {"rows", QVariantList{QVariantMap{{"name", w.value("name").toString()}, {"gaps", QVariantList()}, {"value", tr("On")}}, QVariantMap{{"name", tr("Devices on it")}, {"value", QString::number(on)}}}}};
    }
    const QVariantList off = gaps("network");
    QVariantList rows{QVariantMap{{"name", w.value("name").toString()}, {"gaps", off}, {"value", QString::number(off.size())}, {"unit", off.size() == 1 ? tr("drop") : tr("drops")}}};
    if (QVariantList p = points("signal"); !p.isEmpty()) {
        for (QVariant &x : p) // -100 dBm is nothing, -30 beside it
            if (!x.isNull())
                x = std::clamp(x.toDouble() + 100, 0.0, 70.0);
        rows << QVariantMap{{"name", tr("Signal")}, {"points", p}, {"high", 70}, {"value", !last("signal").isDouble() ? "–" : last("signal").toDouble() < Weak ? tr("Weak") : tr("Good")}};
    }
    QString note;
    if (const QJsonObject m = lastMark("network"); m["for"].isDouble())
        note = tr("Last dropped %1, back after %2 s").arg(at(m["at"].toDouble()), whole(m["for"].toDouble() / 1000));
    return {{"title", tr("The venue's Wi-Fi")}, {"value", tr("Joined")}, {"rows", rows}, {"note", note}};
}
