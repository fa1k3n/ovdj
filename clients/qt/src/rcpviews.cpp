#include "rcpviews.h"
#include "rcpclient.h"
#include "rcpgame.h"
#include "rcpline.h"
#include "rcprules.h"

#include <QJsonDocument>
#include <QRandomGenerator>
#include <QRegularExpression>
#include <algorithm>

using namespace RcpRules;

RcpViews::RcpViews(RcpClient *client, RcpGame *game, QObject *parent) : QObject(parent), m_client(client), m_game(game) {
    connect(game, &RcpGame::changed, this, [this] {
        build();
        emit changed();
    });
    connect(client, &RcpClient::stateChanged, this, &RcpViews::changed);
    // the score bar moves by the second (penalties, a clock), as In-game's
    connect(game, &RcpGame::ticked, this, &RcpViews::scoreChanged);
    connect(client, &RcpClient::clipsChanged, this, &RcpViews::build);
    connect(client, &RcpClient::tracksChanged, this, &RcpViews::build);
    connect(client, &RcpClient::sessionsChanged, this, &RcpViews::sessionsChanged);
    build();
}

void RcpViews::send(const QString &cmd, const QString &what, Then then) {
    sent << cmd;
    const QString id = m_client->request(cmd, [this, what, then](const RcpMessage &m) {
        if (then)
            then(m);
        else if (m.code == 503)
            emit toast("This screen may not do that (pair it with the server)");
        else if (!m.ok())
            emit toast(QString("%1: %2").arg(what, reason(m)));
    });
    if (id.isEmpty())
        emit toast(what + ": not connected to the server");
}

QJsonObject RcpViews::lane(const QString &addr) const {
    return m_game->channels().value(addr.section('-', 0, 0)).toObject().value("layers").toObject().value(addr.section('-', 1, 1)).toObject();
}

QString RcpViews::reason(const RcpMessage &m) {
    const QString r = refusalReason(m.head);
    return r.isEmpty() ? m.head : r;
}

// ---------- what the views show ----------

void RcpViews::build() {
    struct Ref {
        QString addr;
        int ch, layer;
        QJsonObject lane;
    };
    QList<Ref> all;
    const QJsonObject chans = m_game->channels();
    for (auto c = chans.begin(); c != chans.end(); ++c) {
        const QJsonObject layers = c->toObject().value("layers").toObject();
        for (auto l = layers.begin(); l != layers.end(); ++l)
            all << Ref{c.key() + "-" + l.key(), c.key().toInt(), l.key().toInt(), l->toObject()};
    }
    // as In-game shows them: the slot pads channel by channel, the highest layer first; the sound effects last
    std::sort(all.begin(), all.end(), [](const Ref &a, const Ref &b) {
        const bool pa = isPreset(a.lane), pb = isPreset(b.lane);
        if (pa != pb)
            return pb;
        if (pa)
            return a.ch != b.ch ? a.ch < b.ch : a.layer < b.layer;
        return a.ch != b.ch ? a.ch < b.ch : a.layer > b.layer;
    });
    QVariantList out;
    for (const Ref &r : all) {
        const QJsonObject starts = r.lane.value("starts").toObject();
        QVariantList songs;
        int played = 0, n = 0;
        for (const LaneSong &s : laneSongs(r.lane)) {
            const bool streaming = s.clip.startsWith("spotify:");
            const QString t = m_client->trackTitle(s.clip);
            songs << QVariantMap{{"key", QString("%1:%2").arg(n++).arg(s.clip)},
                                 {"clip", s.clip},
                                 {"title", t.isEmpty() ? title(s.clip) : t},
                                 {"artist", streaming ? m_client->trackArtist(s.clip) : s.clip.section('/', 0, -2)},
                                 {"src", streaming ? "spotify" : "file"},
                                 {"st", s.st},
                                 {"entry", s.entry},
                                 {"start", starts.value(s.clip).toDouble() / 1000.0},
                                 {"length", m_client->clipLength(s.clip) / 1000.0},
                                 {"missing", s.missing}};
            if (s.st == "x")
                ++played;
        }
        const auto [icon, color] = lookOf(r.lane);
        out << QVariantMap{{"addr", r.addr},
                           {"name", r.lane.value("name").toString()},
                           {"icon", icon},
                           {"color", color},
                           {"pad", isPreset(r.lane)},
                           {"auto", r.lane.value("auto").toBool()},
                           {"played", played},
                           {"total", songs.size()},
                           {"songs", songs}};
    }
    if (out != m_lanes) {
        m_lanes = out;
        emit lanesChanged();
    }
}

QVariantMap RcpViews::session() const {
    const QJsonObject s = m_game->session();
    return {{"name", s.value("name").toString()}, {"modified", s.value("modified").toBool()}};
}

QVariantList RcpViews::sessions() const {
    QVariantList out;
    for (const QJsonValue &v : m_client->sessionList()) {
        const QJsonObject o = v.toObject();
        const QJsonObject sc = o.value("score").toObject();
        out << QVariantMap{{"name", o.value("name").toString()},
                           {"saved", o.value("saved").toInteger()},
                           {"game", o.value("game").isString() ? o.value("game").toString() : QString()},
                           {"home", sc.value("home").toInt()},
                           {"away", sc.value("away").toInt()}};
    }
    return out;
}

static QString teamField(const QJsonValue &t, const char *key) { return t.isObject() ? t.toObject().value(key).toString() : QString(); }

QVariantMap RcpViews::teams() const {
    const QJsonObject m = m_game->match();
    return {{"home", teamField(m.value("home"), "name")},
            {"homeCode", teamField(m.value("home"), "code")},
            {"away", teamField(m.value("away"), "name")},
            {"awayCode", teamField(m.value("away"), "code")},
            {"game", m.value("game").toString()},
            {"ovr", m.value("ovr").toBool()}};
}

QVariantMap RcpViews::spotify() const {
    return m_client->state().value("streaming").toObject().value("spotify").toObject().toVariantMap();
}

bool RcpViews::playing() const { return !stoppableLanes(m_game->channels()).isEmpty(); }

QVariantMap RcpViews::score() const {
    const QVariantMap s = m_game->score();
    return {{"home", s.value("home")},
            {"away", s.value("away")},
            {"homeCode", s.value("homeCode")},
            {"awayCode", s.value("awayCode")},
            {"top", s.value("top")},
            {"clock", s.value("clock")}};
}

// ---------- Planning ----------

void RcpViews::makeNext(const QString &addr, const QString &st, int entry, const QString &clip) {
    if (st == "w" && entry > 1)
        send(QString("MOVE %1 %2 1").arg(addr).arg(entry), "Next");
    else if (st == "x" && !clip.isEmpty())
        send(QString("LOADBG %1 %2 AT 1").arg(addr, RcpLine::quote(clip)), "Next");
}

void RcpViews::moveSong(const QString &addr, int from, int to) {
    if (from >= 1 && to >= 1 && from != to)
        send(QString("MOVE %1 %2 %3").arg(addr).arg(from).arg(to), "Move");
}

void RcpViews::removeSong(const QString &addr, int entry) {
    if (entry >= 1)
        send(QString("CLEAR %1 %2").arg(addr).arg(entry), "Remove");
}

void RcpViews::setAuto(const QString &addr, bool on) { send(QString("LANE SET %1 AUTO %2").arg(addr, on ? "ON" : "OFF"), "Auto-advance"); }

void RcpViews::reshuffle() {
    int n = 0;
    for (const QVariant &v : std::as_const(m_lanes)) {
        const QVariantMap l = v.toMap();
        if (l.value("pad").toBool())
            continue;
        const QString addr = l.value("addr").toString();
        const int waiting = int(lane(addr).value("waiting").toArray().size());
        if (waiting < 2)
            continue;
        QList<int> order;
        for (int i = 0; i < waiting; ++i)
            order << i;
        std::shuffle(order.begin(), order.end(), *QRandomGenerator::global());
        for (const QString &c : reorderCommands(addr, order))
            send(c, "Reshuffle");
        ++n;
    }
    emit toast(n ? QString("Reshuffled what waits") : QString("Nothing waits to reshuffle"));
}

void RcpViews::newGame() {
    send(newGameCommand(m_game->session()), "New game", [this](const RcpMessage &m) {
        if (m.code == 403)
            emit toast("Stop the music first: a new game starts only while nothing plays");
        else if (!m.ok())
            emit toast("New game: " + reason(m));
        else
            emit toast("New game: played marks cleared, 0–0");
    });
}

// ---------- Tracks ----------

bool RcpViews::add(const QString &addr, const QString &text) {
    const QString t = text.trimmed();
    if (t.isEmpty() || addr.isEmpty())
        return false;
    const QString name = lane(addr).value("name").toString();
    if (t.startsWith("http", Qt::CaseInsensitive) || t.startsWith("spotify:", Qt::CaseInsensitive)) {
        // a track, an album or a playlist: its tracks, each added to the lane in order
        send("STREAMING LINK " + RcpLine::quote(t), "Add", [this, addr, name](const RcpMessage &m) {
            if (!m.ok()) {
                emit toast(m.code == 503 ? QString("Spotify is off or not logged in on the server (Settings › Spotify)")
                                         : m.code == 404 ? QString("Nothing found at that link")
                                         : m.code == 403 ? QString("Not a link of a service the server knows")
                                                         : QString("Add: ") + reason(m));
                return;
            }
            const QJsonArray tracks = QJsonDocument::fromJson(m.body.value(0).toUtf8()).array();
            for (const QJsonValue &v : tracks)
                send(QString("LOADBG %1 %2").arg(addr, RcpLine::quote(v.toObject().value("clip").toString())), "Add");
            emit toast(QString("Added %1 to %2").arg(tracks.size() == 1 ? tracks[0].toObject().value("title").toString() : QString("%1 songs").arg(tracks.size()), name));
        });
        return true;
    }
    if (!m_client->clips().contains(t)) {
        emit toast("Not a Spotify link or a song in the music folder");
        return false;
    }
    send(QString("LOADBG %1 %2").arg(addr, RcpLine::quote(t)), "Add", [this, t, name](const RcpMessage &m) {
        emit toast(m.ok() ? QString("Added %1 to %2").arg(title(t), name) : "Add: " + reason(m));
    });
    return true;
}

void RcpViews::nudgeStart(const QString &addr, const QString &clip, double deltaSec) {
    const qint64 now = qint64(lane(addr).value("starts").toObject().value(clip).toDouble());
    const qint64 to = nudged(now, qint64(deltaSec * 1000), m_client->clipLength(clip));
    if (to != now)
        send(QString("START %1 %2 %3").arg(addr, RcpLine::quote(clip)).arg(to), "Start point");
}

double RcpViews::playhead(const QString &addr, const QString &clip) const {
    const QJsonObject fg = lane(addr).value("foreground").toObject();
    if (fg.value("clip").toString() != clip || clip.isEmpty())
        return -1;
    return m_game->position(addr) / 1000.0;
}

void RcpViews::startAtPlayhead(const QString &addr, const QString &clip) {
    const double at = playhead(addr, clip);
    if (at >= 0)
        send(QString("START %1 %2 %3").arg(addr, RcpLine::quote(clip)).arg(qint64(at * 1000)), "Start point");
}

// ---------- Sessions ----------

static QString sessionKey(const QString &name) { return name.toLower().remove(QRegularExpression("[^\\p{L}\\p{N}]")); }

void RcpViews::sessionSave(const QString &name, bool overwrite) {
    const QString n = name.trimmed();
    const QString cmd = n.isEmpty() ? QString("SESSION SAVE") : "SESSION SAVE " + RcpLine::quote(n) + (overwrite ? " OVERWRITE" : "");
    send(cmd, "Save", [this, n](const RcpMessage &m) {
        if (m.ok()) {
            const QString shown = n.isEmpty() ? m_game->session().value("name").toString() : n;
            emit toast("Saved " + shown);
            emit saved(shown);
            return;
        }
        const bool taken = std::any_of(m_client->sessions().begin(), m_client->sessions().end(),
                                       [&](const QString &s) { return sessionKey(s) == sessionKey(n); });
        if (m.code == 403 && taken) {
            emit toast(QString("%1 exists: click again to replace it").arg(n));
            emit nameTaken(n);
        } else if (m.code == 403) {
            emit toast("A name has 1 to 60 characters, with a letter or a digit");
        } else {
            emit toast("Save: " + reason(m));
        }
    });
}

void RcpViews::sessionLoad(const QString &name, bool fresh) {
    // with music playing the server refuses: the operator clicked twice, so it stops at once first (in order)
    for (const QString &c : stopNowCommands(m_game->channels()))
        send(c, "Stop");
    send("SESSION LOAD " + RcpLine::quote(name) + (fresh ? " FRESH" : ""), "Load", [this, name, fresh](const RcpMessage &m) {
        if (m.ok())
            emit toast(QString(fresh ? "New game from %1" : "Loaded %1").arg(name));
        else if (m.code == 403)
            emit toast("Stop the music first: a session loads only while nothing plays");
        else
            emit toast("Load: " + reason(m));
    });
}

void RcpViews::sessionDelete(const QString &name) {
    send("SESSION DELETE " + RcpLine::quote(name), "Delete", [this, name](const RcpMessage &m) {
        emit toast(m.ok() ? "Deleted " + name : "Delete: " + reason(m));
    });
}

// ---------- Spotify ----------

void RcpViews::spotifyLogin() {
    send("STREAMING SPOTIFY LOGIN", "Spotify", [this](const RcpMessage &m) {
        if (!m.ok()) {
            emit toast(m.code == 503 ? QString("The server has no Spotify app set up") : "Spotify: " + reason(m));
            return;
        }
        const QJsonObject o = m.json();
        const QString url = o.value("url").toString(m.body.value(0).trimmed().remove('"'));
        if (!url.isEmpty())
            emit openLogin(url);
    });
}

void RcpViews::spotifyCode(const QString &url) {
    send("STREAMING SPOTIFY CODE " + RcpLine::quote(url.trimmed()), "Spotify", [this](const RcpMessage &m) {
        if (m.code == 403)
            emit toast("That is not the address of this login: log in again");
        else if (!m.ok())
            emit toast("Spotify: " + reason(m));
    });
}

void RcpViews::spotifyLogout() { send("STREAMING SPOTIFY LOGOUT", "Spotify"); }

// ---------- the score bar ----------

void RcpViews::changeScore(const QString &side, int delta) {
    if (side != "home" && side != "away")
        return;
    const int n = std::max(0, m_game->score().value(side).toInt() + delta);
    send(QString("MATCH SET %1 %2").arg(side.toUpper()).arg(n), "Score", [this](const RcpMessage &m) {
        if (m.code == 403)
            emit toast("OVR is connected: the score comes from OVR");
    });
}

void RcpViews::periodNext() {
    const QJsonValue p = m_game->match().value("period");
    if (p.isString())
        return; // overtime: no further
    const int next = p.toInt() + 1;
    send(QString("MATCH SET PERIOD %1").arg(std::min(next, 4)), "Period", [this](const RcpMessage &m) {
        if (m.code == 403)
            emit toast("OVR is connected: the period comes from OVR");
        else if (!m.ok())
            emit toast("Period: " + reason(m));
    });
}
