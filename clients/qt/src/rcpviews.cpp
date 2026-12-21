#include "rcpviews.h"
#include "rcpclient.h"
#include "rcpgame.h"
#include "rcpline.h"
#include "rcprules.h"

#include <QJsonArray>
#include <QJsonDocument>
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
    // a file may have changed, and another server has its own
    auto forget = [this] {
        m_waves.clear();
        emit waveformsChanged();
    };
    connect(client, &RcpClient::subscribed, this, forget);
    connect(client, &RcpClient::event, this, [forget](const QString &name) {
        if (name == "MEDIA")
            forget();
    });
    connect(client, &RcpClient::sessionsChanged, this, &RcpViews::sessionsChanged);
    // the game chosen is marked in the list
    connect(game, &RcpGame::changed, this, &RcpViews::buildGames);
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
    QVariantList out;
    for (const RcpGame::LaneAt &r : m_game->orderedLanes()) {
        const QJsonObject starts = r.lane.value("starts").toObject();
        const QJsonObject ends = r.lane.value("ends").toObject();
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
                                 {"end", ends.value(s.clip).toDouble() / 1000.0},
                                 {"length", m_client->clipLength(s.clip) / 1000.0},
                                 {"art", m_client->trackArt(s.clip)},
                                 {"missing", s.missing}};
            if (s.st == "x")
                ++played;
        }
        const QList<LaneSong> all = laneSongs(r.lane);
        QVariantList mixes;
        for (const LaneMix &m : laneMixes(all)) {
            QVariantList parts;
            QStringList names;
            bool missing = false;
            for (int i = m.first; i < m.first + m.size; ++i) {
                parts << QVariantMap{{"clip", all[i].clip}, {"st", all[i].st}};
                names << songTitle(all[i].clip).section(QStringLiteral(" – "), -1); // the song without the artist: short
                missing |= all[i].missing;
            }
            mixes << QVariantMap{{"st", m.st}, {"name", names.join(QStringLiteral(" → "))}, {"missing", missing}, {"songs", parts}};
        }
        const auto [icon, color] = lookOf(r.lane);
        out << QVariantMap{{"addr", r.addr},
                           {"name", r.lane.value("name").toString()},
                           {"icon", icon},
                           {"color", color},
                           {"pad", isPreset(r.lane)},
                           {"auto", r.lane.value("auto").toBool()},
                           {"loop", r.lane.value("loop").toBool()},
                           {"shuffle", r.lane.value("shuffle").toBool()},
                           {"resume", r.lane.value("resume").toBool()},
                           {"mix", r.lane.value("mix").toInt()},
                           {"show", !m_game->hiddenPads().contains(r.addr)},
                           {"preview", previewClip(r.lane)},
                           {"played", played},
                           {"total", songs.size()},
                           {"mixes", mixes},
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
                           {"away", sc.value("away").toInt()},
                           {"homeTeam", o.value("home").toObject().value("name").toString()},
                           {"awayTeam", o.value("away").toObject().value("name").toString()},
                           {"songs", o.value("songs").toInt(-1)}};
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

QVariantMap RcpViews::ovr() const {
    const QJsonObject o = m_game->ovr();
    const QString game = o.value("game").toString();
    QString text = QStringLiteral("No game chosen");
    for (const QJsonValue &v : m_gameRows)
        if (v.toObject().value("id").toString() == game && !game.isEmpty()) {
            const QJsonObject g = v.toObject();
            text = QString("%1 – %2 · %3 · %4").arg(g.value("home").toString(), g.value("away").toString(), g.value("time").toString(),
                                                     g.value("arena").toString());
        }
    const QVariantMap t = teams();
    if (text.startsWith("No game") && !game.isEmpty())
        text = o.value("connected").toBool() && !t.value("home").toString().isEmpty() ? QString("%1 – %2").arg(t.value("home").toString(), t.value("away").toString())
                                                                                     : QString("Game %1").arg(game);
    return {{"on", o.value("on").toBool()},
            {"game", game},
            {"connected", o.value("connected").toBool()},
            {"polling", o.value("polling").toBool()},
            {"text", text}};
}

void RcpViews::buildGames() {
    const QString game = m_game->ovr().value("game").toString();
    QVariantList out;
    for (const QJsonValue &v : std::as_const(m_gameRows)) {
        QVariantMap g = v.toObject().toVariantMap();
        g["current"] = !game.isEmpty() && g.value("id").toString() == game;
        out << g;
    }
    if (out != m_games) {
        m_games = out;
        emit gamesChanged();
    }
}

void RcpViews::loadGames() {
    m_gamesNote = "Reading today's games …";
    emit gamesChanged();
    send("MATCH GAMES", "Games", [this](const RcpMessage &m) {
        if (!m.ok()) {
            m_gamesNote = m.code == 501 ? QString("This server reads no game list (it is built without OVR).")
                        : m.code == 503 ? QString("This screen may not do that (pair it with the server)")
                                        : QString("No game list: %1").arg(reason(m));
            m_gameRows = {};
        } else {
            m_gameRows = QJsonDocument::fromJson(m.body.value(0).toUtf8()).array();
            m_gamesNote = m_gameRows.isEmpty() ? QString("No games today.") : QString();
        }
        m_games.clear();
        buildGames();
        emit gamesChanged();
        emit changed();
    });
}

void RcpViews::chooseGame(const QString &id) {
    if (!id.isEmpty())
        send("MATCH GAME " + RcpLine::quote(id), "Choose game");
}

void RcpViews::setOvr(bool on) {
    send(QString("MATCH OVR %1").arg(on ? "ON" : "OFF"), "OVR", [this, on](const RcpMessage &m) {
        if (m.code == 501)
            emit toast("This server is built without OVR");
        else if (!m.ok())
            emit toast("OVR: " + reason(m));
        else if (on && m_game->ovr().value("game").toString().isEmpty())
            loadGames(); // on with no game chosen: the day's games, to pick one
    });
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

/// As people type it: small letters, no accents, and no apostrophes or dashes ("own/Lioness – Lejoninnorna").
static QString plain(const QString &s) {
    static const QRegularExpression none("[\\p{M}'’`]"), space("[^\\p{L}\\p{N}]+");
    return s.normalized(QString::NormalizationForm_KD).toLower().remove(none).replace(space, " ");
}

QString RcpViews::songTitle(const QString &clip) const {
    const QString t = m_client->trackTitle(clip);
    return t.isEmpty() ? title(clip) : t;
}

QList<LaneMix> RcpViews::mixesOf(const QString &addr) const { return laneMixes(laneSongs(lane(addr))); }

// What has played is in the plan as what waits is, but the commands take only what waits. So the pad goes back to the
// first one an edit is about, and on again to where it was: `CUE` keeps the order.
int RcpViews::goBack(const QString &addr, int place) {
    const int back = std::max(0, 1 - place);
    if (back)
        send(QString("CUE %1 PLAYED %2").arg(addr).arg(back), "Plan");
    return back;
}

void RcpViews::goOn(const QString &addr, int past) {
    if (past > 0)
        send(QString("CUE %1 %2").arg(addr).arg(past + 1), "Plan");
}

void RcpViews::makeMixNext(const QString &addr, int mix) {
    const QList<LaneMix> all = mixesOf(addr);
    if (mix < 0 || mix >= all.size() || all[mix].st == "p" || all[mix].st == "n")
        return;
    // while a mix plays: right after it
    for (const LaneMix &m : all)
        if (m.st == "p")
            return shift(addr, all[mix], addr, m.count ? m.entry + m.count : 1, true);
    const LaneMix &m = all[mix];
    send(m.st == "x" ? QString("CUE %1 PLAYED %2").arg(addr).arg(1 - m.place) : QString("CUE %1 %2").arg(addr).arg(m.entry), "Next");
}

void RcpViews::moveMix(const QString &addr, int mix, const QString &to, int before) {
    const QList<LaneMix> all = mixesOf(addr);
    if (mix < 0 || mix >= all.size() || all[mix].st == "p" || lane(to).isEmpty())
        return;
    shift(addr, all[mix], to, placeBefore(addr == to ? all : mixesOf(to), before), false);
}

void RcpViews::shift(const QString &addr, const LaneMix &m, const QString &to, int at, bool next) {
    const bool same = addr == to;
    if (same && at > m.place)
        at -= m.size; // the places are counted without what is moved
    if (same && at == m.place && !next)
        return;
    const int back = goBack(addr, same ? std::min(m.place, at) : m.place), there = same ? back : goBack(to, at);
    if (!same || at != m.place) {
        QString c = QString("MOVE %1 %2 %3").arg(addr).arg(m.place + back).arg(at + there);
        if (m.size > 1)
            c += QString(" COUNT %1").arg(m.size);
        if (!same)
            c += " TO " + to;
        send(c, "Move");
    }
    // how many are before the next one now
    const int left = back - (m.place < 1 ? m.size : 0);
    if (same) {
        goOn(addr, left + (at + back <= left ? m.size : 0));
    } else {
        goOn(addr, left);
        goOn(to, there + (at < 1 ? m.size : 0));
    }
}

void RcpViews::removeMix(const QString &addr, int mix) {
    const QList<LaneMix> all = mixesOf(addr);
    if (mix < 0 || mix >= all.size() || all[mix].st == "p")
        return;
    const LaneMix &m = all[mix];
    const int back = goBack(addr, m.place);
    for (int i = m.size; i > 0; --i) // the last first, so that the places before it stay
        send(QString("CLEAR %1 %2").arg(addr).arg(m.place + back + i - 1), "Remove");
    goOn(addr, back - (m.place < 1 ? m.size : 0));
}

void RcpViews::dropSong(const QString &clip, const QString &to, int before) {
    if (clip.isEmpty() || lane(to).isEmpty())
        return;
    const int at = placeBefore(mixesOf(to), before), back = goBack(to, at);
    send(QString("LOADBG %1 %2 AT %3").arg(to, RcpLine::quote(clip)).arg(at + back), "Add");
    goOn(to, back ? back + 1 : 0);
}

void RcpViews::lookUp(const QString &link) {
    const QString l = link.trimmed();
    if (l == m_link)
        return;
    m_link = l;
    m_linked.clear();
    emit linkedChanged();
    send("STREAMING LINK " + RcpLine::quote(l), "Link", [this, l](const RcpMessage &m) {
        if (l != m_link)
            return; // another one was written since
        if (!m.ok()) {
            m_link.clear();
            emit toast(m.code == 503 ? QString("Spotify is off or not logged in on the server (Setup › Spotify)")
                                     : m.code == 404 ? QString("Nothing found at that link") : QString("Link: ") + reason(m));
            return;
        }
        for (const QJsonValue &v : QJsonDocument::fromJson(m.body.value(0).toUtf8()).array())
            m_linked << v.toObject().value("clip").toString();
        emit linkedChanged();
    });
}

QVariantList RcpViews::library(const QString &text) const {
    const QString t = text.trimmed();
    const bool link = t.startsWith("http", Qt::CaseInsensitive) || t.startsWith("spotify:", Qt::CaseInsensitive);
    const QStringList words = link ? QStringList() : plain(t).split(' ', Qt::SkipEmptyParts);
    QVariantList out;
    for (const QString &c : link ? m_linked : m_client->clips() + m_client->trackClips()) {
        const QString name = songTitle(c), hay = plain(c + " " + name + " " + m_client->trackArtist(c));
        if (std::all_of(words.begin(), words.end(), [&](const QString &w) { return hay.contains(w); }))
            out << QVariantMap{{"clip", c}, {"title", name}, {"length", m_client->clipLength(c) / 1000.0}};
    }
    return out;
}

void RcpViews::moveSong(const QString &addr, int from, int to) {
    if (from >= 1 && to >= 1 && from != to)
        send(QString("MOVE %1 %2 %3").arg(addr).arg(from).arg(to), "Move");
}

void RcpViews::removeSong(const QString &addr, int entry) {
    if (entry >= 1)
        send(QString("CLEAR %1 %2").arg(addr).arg(entry), "Remove");
}

void RcpViews::reshuffle() {
    int n = 0;
    for (const QVariant &v : std::as_const(m_lanes)) {
        const QVariantMap l = v.toMap();
        if (l.value("pad").toBool())
            continue;
        const QString addr = l.value("addr").toString();
        // the server shuffles in one step, so it cannot race with another screen or a song ending (#77)
        if (lane(addr).value("waiting").toArray().size() < 2)
            continue;
        send("SHUFFLE " + addr, "Reshuffle");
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
                emit toast(m.code == 503 ? QString("Spotify is off or not logged in on the server (Setup › Spotify)")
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


QVariantList RcpViews::findSongs(const QString &text, int most) const {
    const QStringList words = plain(text).split(' ', Qt::SkipEmptyParts);
    QVariantList out;
    if (words.isEmpty())
        return out;
    for (const QString &c : m_client->clips()) {
        const QString hay = plain(c + " " + title(c));
        if (!std::all_of(words.begin(), words.end(), [&](const QString &w) { return hay.contains(w); }))
            continue;
        out << QVariantMap{{"clip", c}, {"title", title(c)}, {"folder", c.section('/', 0, -2)}, {"length", m_client->clipLength(c) / 1000.0}};
        if (out.size() >= most)
            break;
    }
    return out;
}

void RcpViews::nudgeStart(const QString &addr, const QString &clip, double deltaSec) {
    const QJsonObject l = lane(addr);
    const qint64 now = qint64(l.value("starts").toObject().value(clip).toDouble());
    // the start stays before the song's end point on the lane, as the server wants it
    const qint64 length = m_client->clipLength(clip);
    const qint64 end = qint64(l.value("ends").toObject().value(clip).toDouble(double(length)));
    const qint64 to = nudged(now, qint64(deltaSec * 1000), length > 0 ? std::min(length, end) : end);
    if (to != now)
        send(QString("START %1 %2 %3").arg(addr, RcpLine::quote(clip)).arg(to), "Start point");
}

double RcpViews::playhead(const QString &addr, const QString &clip) const {
    const QJsonObject fg = lane(addr).value("foreground").toObject();
    if (fg.value("clip").toString() != clip || clip.isEmpty())
        return -1;
    return m_game->position(addr) / 1000.0;
}

void RcpViews::preview(const QString &addr, const QString &clip) {
    if (!addr.isEmpty() && !clip.isEmpty())
        send(QString("PLAY %1 %2 PREVIEW").arg(addr, RcpLine::quote(clip)), "Preview", [this](const RcpMessage &m) {
            if (m.code == 404)
                emit toast("Preview: that song is not in the music folder");
            else if (!m.ok())
                emit toast("Preview: " + reason(m));
        });
}

void RcpViews::stopPreview(const QString &addr) {
    // a preview's end leaves the lane as it was: nothing goes to Played (RP-83)
    if (!addr.isEmpty() && !previewClip(lane(addr)).isEmpty())
        send(QString("STOP %1").arg(addr), "Stop preview");
}

void RcpViews::nudgeEnd(const QString &addr, const QString &clip, double deltaSec) {
    const QJsonObject l = lane(addr);
    const qint64 length = m_client->clipLength(clip);
    const qint64 start = qint64(l.value("starts").toObject().value(clip).toDouble());
    const qint64 now = qint64(l.value("ends").toObject().value(clip).toDouble(double(length)));
    const qint64 to = endNudged(now, qint64(deltaSec * 1000), start, length);
    if (to == now)
        return;
    send(QString("ENDPOINT %1 %2 %3").arg(addr, RcpLine::quote(clip), to >= length ? QString("NONE") : QString::number(to)), "End point");
}

void RcpViews::endAtPlayhead(const QString &addr, const QString &clip) {
    const double at = playhead(addr, clip);
    if (at < 0)
        return;
    send(QString("ENDPOINT %1 %2 %3").arg(addr, RcpLine::quote(clip)).arg(qint64(at * 1000)), "End point", [this](const RcpMessage &m) {
        if (m.code == 403)
            emit toast("The end comes after the start");
        else if (!m.ok())
            emit toast("End point: " + reason(m));
    });
}

void RcpViews::clearEnd(const QString &addr, const QString &clip) { send(QString("ENDPOINT %1 %2 NONE").arg(addr, RcpLine::quote(clip)), "End point"); }

void RcpViews::startAtPlayhead(const QString &addr, const QString &clip) {
    const double at = playhead(addr, clip);
    if (at < 0)
        return;
    // heard past the end point: that one goes, or the server refuses a start after it
    const QJsonValue end = lane(addr).value("ends").toObject().value(clip);
    if (end.isDouble() && at * 1000 >= end.toDouble())
        clearEnd(addr, clip);
    setStart(addr, clip, at);
}

void RcpViews::setStart(const QString &addr, const QString &clip, double sec) {
    if (!addr.isEmpty() && !clip.isEmpty())
        send(QString("START %1 %2 %3").arg(addr, RcpLine::quote(clip)).arg(qint64(std::max(0.0, sec) * 1000)), "Start point");
}

void RcpViews::setEnd(const QString &addr, const QString &clip, double sec) {
    if (addr.isEmpty() || clip.isEmpty())
        return;
    if (sec * 1000 >= m_client->clipLength(clip) - 50)
        clearEnd(addr, clip);
    else
        send(QString("ENDPOINT %1 %2 %3").arg(addr, RcpLine::quote(clip)).arg(qint64(sec * 1000)), "End point");
}

void RcpViews::playFrom(const QString &addr, const QString &clip, double sec) {
    if (addr.isEmpty() || clip.isEmpty())
        return;
    const qint64 ms = qint64(std::max(0.0, sec) * 1000);
    if (playhead(addr, clip) >= 0)
        send(QString("CALL %1 SEEK %2").arg(addr).arg(ms), "Play from here");
    else
        send(QString("PLAY %1 %2 SEEK %3 PREVIEW").arg(addr, RcpLine::quote(clip)).arg(ms), "Preview");
}

QVariantList RcpViews::waveform(const QString &clip) {
    if (clip.isEmpty() || clip.startsWith("spotify:") || !m_client->connected())
        return {};
    if (const auto it = m_waves.constFind(clip); it != m_waves.constEnd())
        return *it;
    m_waves.insert(clip, {}); // asked once
    m_client->request("WAVEFORM " + RcpLine::quote(clip), [this, clip](const RcpMessage &m) {
        if (!m.ok())
            return; // a line without one
        m_waves[clip] = m.json().value("peaks").toArray().toVariantList();
        emit waveformsChanged();
    });
    return {};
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

void RcpViews::setTeams(const QString &homeName, const QString &homeCode, const QString &awayName, const QString &awayCode) {
    send(teamsCommand(homeName, homeCode, awayName, awayCode), "Teams", [this](const RcpMessage &m) {
        if (m.code == 403)
            emit toast("OVR is connected: the teams come from OVR");
        else if (!m.ok())
            emit toast("Teams: " + reason(m));
        else
            emit toast("Teams set");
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
