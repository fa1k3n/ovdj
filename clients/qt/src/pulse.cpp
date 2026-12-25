#include "pulse.h"

#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcpline.h"
#include "settings.h"
#include "util.h"

#include <QJsonArray>
#include <QJsonObject>
#include <algorithm>

Pulse::Pulse(OvcpClient *client, OvcpGame *game, Settings *settings, Util *util, QObject *parent)
    : QObject(parent), m_client(client), m_game(game), m_settings(settings), m_util(util) {
    m_timer.setInterval(Every);
    connect(&m_timer, &QTimer::timeout, this, &Pulse::step);
    connect(game, &OvcpGame::changed, this, &Pulse::look);
    connect(settings, &Settings::beatChanged, this, &Pulse::look);
    connect(util, &Util::animateChanged, this, &Pulse::look);
    connect(client, &OvcpClient::connectedChanged, this, [this] {
        m_known = false;
        m_beats.clear();
        look();
    });
    // measured now, or another file with that name
    connect(client, &OvcpClient::event, this, [this](const QString &name, const QJsonObject &body) {
        if (name == "TEMPO")
            m_beats.remove(body.value("clip").toString());
        else if (name == "MEDIA")
            m_beats.clear();
        else
            return;
        look();
    });
}

bool Pulse::isGoal(const QString &addr) const {
    for (const QJsonValue &v : m_client->state().value("automation").toArray()) {
        const QJsonObject i = v.toObject(), p = i.value("params").toObject();
        if (i.value("script") == "goal-song" && (p.value("home") == addr || p.value("away") == addr))
            return true;
    }
    const QJsonObject lane = m_game->channels().value(addr.section('-', 0, 0)).toObject().value("layers").toObject().value(addr.section('-', 1)).toObject();
    const QString name = lane.value("name").toString().toLower();
    return (name.contains("goal") || name.contains(QString::fromUtf8("mål"))) && !name.contains("horn");
}

void Pulse::look() {
    QHash<QString, QString> playing;
    QSet<QString> held;
    const QJsonObject channels = m_game->channels();
    for (auto c = channels.begin(); c != channels.end(); ++c) {
        const QJsonObject layers = c->toObject().value("layers").toObject();
        for (auto l = layers.begin(); l != layers.end(); ++l) {
            const QString addr = c.key() + "-" + l.key();
            const QJsonObject lane = l->toObject(), song = lane.value("foreground").toObject();
            if (!song.isEmpty() || lane.value("suspended").isObject())
                held << addr;
            if (!song.isEmpty() && !song.value("paused").toBool())
                playing.insert(addr, song.value("clip").toString());
        }
    }
    const bool may = m_util->animate() && m_client->connected();
    // a goal's song starts: not one that was there when this screen came, and not one that goes on
    if (may && m_known)
        for (auto p = playing.begin(); p != playing.end(); ++p)
            if (!m_held.contains(p.key()) && isGoal(p.key()))
                m_bursts[p.key()].start();
    m_known = m_game->up();
    m_held = held;
    const QStringList before = m_playing.values();
    m_playing = playing;
    if (may && m_settings->beat())
        for (const QString &clip : std::as_const(playing)) {
            // it had none when it played before: it may have been measured since
            if (!before.contains(clip) && m_beats.value(clip).isEmpty())
                m_beats.remove(clip);
            ask(clip);
        }
    step();
}

void Pulse::ask(const QString &clip) {
    // Spotify's songs are never measured
    if (clip.isEmpty() || clip.startsWith("spotify:") || clip.startsWith("venue:") || m_beats.contains(clip))
        return;
    m_beats.insert(clip, {});
    m_client->request("MEDIA BEATS " + OvcpLine::quote(clip), [this, clip](const OvcpMessage &m) {
        if (!m.ok())
            return; // a server from before #406
        QList<int> beats;
        for (const QJsonValue &v : m.json().value("beats").toArray())
            beats << v.toInt();
        m_beats.insert(clip, shown(beats));
        step();
    });
}

/// The next picture, or none: nothing is worked out while nothing moves.
void Pulse::step() {
    m_bursts.removeIf([](const auto &b) { return b.value().elapsed() >= BurstMs; });
    const bool beats = m_util->animate() && m_settings->beat() && m_client->connected()
                       && std::any_of(m_playing.cbegin(), m_playing.cend(), [this](const QString &clip) { return !m_beats.value(clip).isEmpty(); });
    const bool was = moving(), now = beats || !m_bursts.isEmpty();
    if (now != was) {
        now ? m_timer.start() : m_timer.stop();
        emit movingChanged();
    }
    if (now || was) {
        ++m_frame;
        emit moved();
    }
}

double Pulse::at(const QString &addr) const {
    if (!moving() || !m_util->animate() || !m_settings->beat())
        return 0;
    const auto clip = m_playing.constFind(addr);
    return clip == m_playing.cend() ? 0 : strength(m_beats.value(*clip), m_game->position(addr));
}

double Pulse::burst(const QString &addr) const {
    const auto b = m_bursts.constFind(addr);
    return b == m_bursts.cend() || b->elapsed() >= BurstMs ? -1 : b->elapsed() / double(BurstMs);
}

QList<int> Pulse::shown(const QList<int> &beats) {
    if (beats.size() < 3)
        return beats;
    QList<int> steps;
    for (int i = 1; i < beats.size(); ++i)
        steps << beats[i] - beats[i - 1];
    std::nth_element(steps.begin(), steps.begin() + steps.size() / 2, steps.end());
    const int each = steps[steps.size() / 2] < Closest ? 2 : 1;
    QList<int> out;
    for (int i = 0; i < beats.size(); i += each)
        if (out.isEmpty() || beats[i] - out.last() >= Closest * 3 / 4) // never two in a hurry
            out << beats[i];
    return out;
}

double Pulse::strength(const QList<int> &beats, qint64 ms) {
    const auto next = std::upper_bound(beats.cbegin(), beats.cend(), ms);
    double most = 0;
    if (next != beats.cend() && *next - ms < Rise)
        most = 1 - (*next - ms) / double(Rise);
    if (next != beats.cbegin())
        if (const qint64 age = ms - *(next - 1); age < Fall)
            most = std::max(most, (1 - age / double(Fall)) * (1 - age / double(Fall)));
    return most;
}
