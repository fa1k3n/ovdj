#include "gamecheck.h"

#include "names.h"
#include "ovcpclient.h"
#include "words.h"

#include <QJsonDocument>
#include <QTime>

GameCheck::GameCheck(OvcpClient *client, QObject *parent) : QObject(parent), m_client(client) {
    m_soon.setSingleShot(true);
    m_soon.setInterval(SoonMs);
    connect(&m_soon, &QTimer::timeout, this, &GameCheck::again);
    m_tone.setSingleShot(true);
    m_tone.setInterval(ToneMs);
    connect(&m_tone, &QTimer::timeout, this, [this] {
        m_testing.clear();
        emit testingChanged();
    });
    connect(client, &OvcpClient::subscribed, this, [this] {
        follow(true);
        again();
    });
    connect(client, &OvcpClient::accessChanged, this, &GameCheck::retell);
    connect(client, &OvcpClient::connectedChanged, this, [this] {
        if (!m_client->connected())
            m_checks = {}; // what only the engine knows is not guessed
        retell();
    });
    connect(client, &OvcpClient::event, this, [this](const QString &name) {
        // a session or a game type came: that is always looked at; the rest while somebody sees it
        if (m_watched || name == "SESSION")
            soon();
        // a new game, a session or a game type loaded, or another game followed
        if (name == "STATE" || name == "MATCHGAME")
            reopen();
        if (name == "MATCHINFO")
            follow(false);
    });
}

void GameCheck::setDesk(std::function<Desk()> desk) {
    m_desk = std::move(desk);
    retell();
}

void GameCheck::setGame(bool on) {
    if (on == m_game)
        return;
    m_game = on;
    emit changed();
}

void GameCheck::setWatched(bool on) {
    if (on == m_watched)
        return;
    m_watched = on;
    emit watchedChanged();
    if (on)
        soon();
}

/// Not put off by more news: asked once for all that comes in the meantime.
void GameCheck::soon() {
    if (!m_soon.isActive())
        m_soon.start();
}

void GameCheck::again() {
    m_soon.stop();
    if (!m_client->connected() || m_client->access() == "none")
        return retell();
    m_client->request("CHECK", [this](const OvcpMessage &m) { answered(m); });
}

void GameCheck::answered(const OvcpMessage &m) {
    if (!m.ok()) { // an engine from before it: nothing is shown
        m_checks = {};
        return retell();
    }
    m_checks = m.json().value("checks").toArray();
    m_at = QTime::currentTime().toString("HH:mm");
    retell();
}

QJsonObject GameCheck::line(const QString &check) const {
    for (const QJsonValue &c : m_checks)
        if (c.toObject().value("check").toString() == check)
            return c.toObject();
    return {};
}

static QVariantMap row(const QString &id, const QString &name, const QString &is, const QString &says, const QString &brief) {
    return {{"id", id}, {"name", name}, {"is", is}, {"says", says}, {"brief", brief}};
}

/// Its name, and what is wrong with it in a few words.
static std::pair<QString, QString> named(const QString &check, const QJsonObject &line, const QString &site) {
    if (check == "sound")
        return {GameCheck::tr("Sound"), line.value("is") == "bad" ? GameCheck::tr("Something is silent") : GameCheck::tr("An output does not answer")};
    if (check == "songs") {
        const qsizetype n = line.value("missing").toArray().size(), empty = line.value("empty").toArray().size();
        if (n == 0 && empty > 0 && line.value("songs").toInt() > 0)
            return {GameCheck::tr("Songs"), empty == 1 ? GameCheck::tr("1 shortcut has no song") : GameCheck::tr("%1 shortcuts have no song").arg(empty)};
        return {GameCheck::tr("Songs"), n == 0 ? GameCheck::tr("No songs yet") : n == 1 ? GameCheck::tr("1 song is not found") : GameCheck::tr("%1 songs are not found").arg(n)};
    }
    if (check == "spotify")
        return {GameCheck::tr("Spotify"), GameCheck::tr("Spotify is not ready")};
    if (check == "ovr")
        return {site, GameCheck::tr("No game in %1").arg(site)};
    if (check == "scoreboard")
        return {GameCheck::tr("Scoreboard"), GameCheck::tr("No signal from the scoreboard")};
    if (check == "automations")
        return {GameCheck::tr("Automations"), GameCheck::tr("An automation has stopped")};
    if (check == "engine")
        return {Names::engine(), {}};
    return {check, {}}; // a newer engine's
}

QVariantList GameCheck::deskRows() const {
    const Desk desk = m_desk ? m_desk() : Desk{};
    QVariantList rows;
    const auto kind = [&](const QString &id, const QString &name, const QString &brief) {
        int on = 0;
        QString wrong;
        for (const QVariant &v : desk.controls) {
            const QVariantMap c = v.toMap();
            if (c.value("kind") != id || !c.value("on").toBool())
                continue;
            ++on;
            if (!c.value("there").toBool() && wrong.isEmpty())
                wrong = c.value("error").toString().isEmpty() ? tr("Not connected. Plug in its USB cable; the screen works without it.") : c.value("error").toString();
        }
        rows << (!on ? row(id, name, "off", tr("Not set up here"), {}) : wrong.isEmpty() ? row(id, name, "ok", tr("Connected"), {}) : row(id, name, "warn", wrong, brief));
    };
    kind("deck", tr("Stream Deck"), tr("No Stream Deck"));
    kind("midi", tr("DJ controller"), tr("No DJ controller"));
    kind("shuttle", tr("ShuttlePRO"), tr("No ShuttlePRO"));
    const QString mic = tr("Microphone");
    if (desk.mic.isEmpty() || desk.mic == "off")
        rows << row("mic", mic, "off", tr("Not used: Announce lowers the music"), {});
    else if (desk.mic == "ready" || desk.mic == "talking")
        rows << row("mic", mic, "ok", tr("Say something: it moves"), {});
    else if (desk.mic == "connecting" && desk.micError.isEmpty())
        rows << row("mic", mic, "wait", tr("Not known yet"), {});
    else
        rows << row("mic", mic, "warn", (desk.micError.isEmpty() ? tr("It does not answer.") : desk.micError) + " " + tr("Announce lowers the music without it."), tr("No microphone"));
    if (desk.sleeps)
        rows << row("awake", tr("This computer"), "warn", tr("It may go dark or to sleep while you play: the system does not let %1 keep it awake. Turn off the screen lock and sleep in the system's settings.").arg(Names::desktop()), tr("The computer may go to sleep"));
    return rows;
}

void GameCheck::retell() {
    QVariantList rows;
    const QString chosen = m_desk ? m_desk().site : QString(), site = chosen.isEmpty() ? QStringLiteral("OVR") : chosen;
    const bool stranger = m_client->access() == "none";
    if (!m_client->connected() || stranger) {
        rows << row("engine", Names::engine(), "bad",
                    stranger ? tr("It does not know this computer yet: pair it in Setup.") : tr("No answer from %1. Is it on, and is this computer on the same network?").arg(m_client->address()), {});
        for (const char *c : {"sound", "songs", "spotify", "ovr", "automations"})
            rows << row(c, named(c, {}, site).first, "unknown", "–", {});
    } else {
        for (const QJsonValue &v : std::as_const(m_checks)) {
            const QJsonObject c = v.toObject();
            const QString id = c.value("check").toString(), is = c.value("is").toString();
            QStringList says;
            for (const QJsonValue &s : c.value("says").toArray())
                says << s.toObject().value("text").toString();
            if (id == "sound" && is == "ok")
                says[0] = says.value(0) + ". " + tr("Listen once: press Test sound.");
            const auto [name, brief] = named(id, c, site);
            rows << row(id, name, is, says.join(' '), brief);
        }
    }
    const bool known = !rows.isEmpty();
    rows += deskRows();
    QVariantList bad, warn, ok, rest;
    bool wait = false;
    for (const QVariant &r : std::as_const(rows)) {
        const QString is = r.toMap().value("is").toString();
        (is == "bad" ? bad : is == "warn" ? warn : is == "ok" ? ok : rest) << r;
        wait |= is == "wait";
    }
    m_known = known;
    m_is = !bad.isEmpty() ? "bad" : !warn.isEmpty() ? "warn" : wait || !known ? "wait" : "ok";
    m_trouble = bad + warn;
    m_fine = ok + rest;
    // what is not known yet, or not without the engine, is nothing new
    if (m_closed && m_known && m_client->connected() && !stranger && m_is != "wait") {
        const QSet<QString> now = troubles();
        m_closed = m_seen.contains(now);
        m_seen = now;
    }
    emit changed();
}

/// What there is to look at, one key for each: the line, that it is bad, each song that is not found, each shortcut without a song and
/// each output that does not answer. OV DJ Web has the same (troubleKeys in clients/ovcp-web/app.js).
QSet<QString> GameCheck::troubles() const {
    QSet<QString> keys;
    for (const QVariant &r : m_trouble) {
        const QString id = r.toMap().value("id").toString();
        keys << id;
        if (r.toMap().value("is") == "bad")
            keys << id + "!";
        const QJsonObject c = line(id);
        for (const QJsonValue &m : c.value("missing").toArray())
            keys << id + " " + m.toObject().value("clip").toString();
        for (const QJsonValue &e : c.value("empty").toArray())
            keys << id + " empty " + e.toObject().value("lane").toString();
        for (const QJsonValue &o : c.value("outputs").toArray())
            if (o.toObject().value("state") != "ok")
                keys << id + " " + o.toObject().value("channel").toVariant().toString() + "-" + QString::number(o.toObject().value("output").toInt());
    }
    return keys;
}

void GameCheck::close() {
    m_closed = true;
    m_seen = troubles();
    emit changed();
}

void GameCheck::reopen() {
    if (!m_closed)
        return;
    m_closed = false;
    emit changed();
}

QString GameCheck::title() const {
    if (!m_client->connected())
        return tr("%1 does not answer").arg(Names::engine());
    const qsizetype n = m_trouble.size();
    return n == 1 ? tr("1 thing to look at") : n ? tr("%1 things to look at").arg(n) : m_is == "wait" ? tr("Checking …") : m_game ? tr("Ready for the game") : tr("Ready");
}

QString GameCheck::note() const {
    if (!m_client->connected())
        return tr("Nothing can play until it does. This page looks again by itself.");
    qsizetype bad = 0;
    for (const QVariant &r : m_trouble)
        bad += r.toMap().value("is") == "bad";
    const qsizetype n = m_trouble.size(), rest = n - bad;
    if (!m_game) {
        const QString means = n == 0      ? (m_is == "wait" ? QString() : tr("Everything that is set up here answers."))
                              : bad == 0  ? (n == 1 ? tr("You can do without it.") : tr("You can do without them."))
                              : rest == 0 ? (n == 1 ? tr("Something will be silent until it is mended.") : tr("Something will be silent until they are mended."))
                              : bad == 1  ? tr("The first one leaves something silent; you can do without the rest.")
                                          : tr("The first %1 leave something silent; you can do without the rest.").arg(bad);
        return (m_at.isEmpty() ? means : tr("Checked at %1.").arg(m_at) + " " + means).trimmed();
    }
    const QString means = n == 0    ? (m_is == "wait" ? QString() : tr("Everything that is set up here answers."))
                          : bad == 0 ? (n == 1 ? tr("The game works without it.") : tr("The game works without them."))
                          : rest == 0 ? (n == 1 ? tr("It matters for the game.") : tr("They matter for the game."))
                          : bad == 1  ? tr("The first one matters for the game; you can do without the rest.")
                                      : tr("The first %1 matter for the game; you can do without the rest.").arg(bad);
    return (m_at.isEmpty() ? means : tr("Checked at %1.").arg(m_at) + " " + means).trimmed();
}

QString GameCheck::brief() const {
    QStringList all;
    for (const QVariant &r : m_trouble)
        if (const QString b = r.toMap().value("brief").toString(); !b.isEmpty())
            all << b;
    return all.join(" · ");
}

QVariantList GameCheck::missing() const {
    QVariantList all;
    for (const QJsonValue &v : line("songs").value("missing").toArray()) {
        const QJsonObject m = v.toObject();
        const QString clip = m.value("clip").toString(), known = m_client->trackTitle(clip);
        const auto facts = m_client->facts(clip);
        const QString title = !known.isEmpty() ? known : !facts.title.isEmpty() ? facts.title : clip.section('/', -1);
        const int of = m.value("of").toInt();
        all << QVariantMap{{"lane", m.value("lane").toString()},
                           {"title", title},
                           {"artist", facts.artist},
                           {"where", m.value("name").toString() + " · " + (of == 1 ? tr("its only song") : tr("1 of %1 songs").arg(of))},
                           {"why", m.value("why") == "unmatched" ? tr("It is planned from another venue's list, and there is no song here to play for it.") : tr("The file is not in the music folder: %1").arg(clip)},
                           {"silent", m.value("silent").toBool()}};
    }
    return all;
}

QVariantList GameCheck::outputs(bool headphones) const {
    QVariantList all;
    for (const QJsonValue &v : line("sound").value("outputs").toArray()) {
        const QJsonObject o = v.toObject();
        const QString ch = o.value("channel").toVariant().toString(), bus = o.value("bus").toString(), state = o.value("state").toString();
        if ((ch == "PFL") != headphones)
            continue;
        const bool ok = state == "ok", muted = o.value("muted").toBool();
        all << QVariantMap{{"key", ch + " OUTPUT " + QString::number(o.value("output").toInt())},
                           {"name", o.value("network").toBool() ? tr("The desks' headphones") : o.value("name").toString()},
                           {"bus", headphones ? QString() : bus.isEmpty() ? tr("Bus %1").arg(ch) : Words::bus(bus)},
                           {"is", !ok ? (muted ? "warn" : "bad") : muted ? "warn" : "ok"},
                           {"says", !ok ? tr("It does not answer") : muted ? tr("Muted here: the test is heard anyway") : tr("It answers")},
                           {"can", ok}};
    }
    return all;
}

void GameCheck::follow(bool first) {
    const QJsonObject match = m_client->state().value("match").toObject();
    const QString clock = match.value("clock").toString();
    const bool zero = clock.isEmpty() || clock == "00:00", runs = match.value("running").toBool();
    const bool playing = runs || (!zero && (m_playing || (!first && clock != m_clock)));
    m_clock = clock;
    if (playing == m_playing)
        return;
    m_playing = playing;
    emit changed();
}

void GameCheck::test(const QString &key) {
    const bool sent = !m_client->request("MIXER " + key + " TEST", [this, key](const OvcpMessage &m) {
                                   if (!m.ok()) {
                                       emit toast(m.code == 403 ? tr("Not while music plays: stop it first.") : tr("The test sound was not played."));
                                       return;
                                   }
                                   m_testing = key;
                                   m_tone.start();
                                   emit testingChanged();
                               }).isEmpty();
    if (!sent)
        emit toast(tr("Not connected to Engine"));
}
