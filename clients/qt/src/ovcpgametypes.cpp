#include "ovcpgametypes.h"
#include "deckkeys.h"
#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcpline.h"
#include "ovcprules.h"
#include "settings.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QSaveFile>
#include <QStandardPaths>
#include <QUrl>

using namespace OvcpRules;

static QString localPath(const QString &pathOrUrl) {
    const QUrl u(pathOrUrl);
    return u.isLocalFile() ? u.toLocalFile() : pathOrUrl;
}

static QString readText(const QString &path) {
    QFile f(path);
    return f.open(QIODevice::ReadOnly) ? QString::fromUtf8(f.readAll()) : QString();
}

static QString compact(const QJsonObject &o) { return QString::fromUtf8(QJsonDocument(o).toJson(QJsonDocument::Compact)); }

OvcpGameTypes::OvcpGameTypes(OvcpClient *client, OvcpGame *game, const QString &dir, QObject *parent)
    : QObject(parent), m_client(client), m_game(game), m_dir(dir), m_store(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop") {
    m_folder = qEnvironmentVariable("OVDJ_PRESETS");
    if (m_folder.isEmpty())
        m_folder = QStandardPaths::writableLocation(QStandardPaths::DocumentsLocation) + "/OV DJ";
    m_path = m_store.value("preset/path").toString();
    m_name = m_store.value("preset/name").toString();
    m_description = m_store.value("preset/description").toString();
    m_saved = m_store.value("preset/saved").toString();
    applyClient(QJsonDocument::fromJson(m_store.value("preset/client").toString().toUtf8()).object());
    m_settle.setSingleShot(true);
    m_settle.setInterval(400);
    connect(&m_settle, &QTimer::timeout, this, [this] {
        m_saved = mark();
        keep();
        check();
    });
    connect(game, &OvcpGame::changed, this, [this] {
        if (m_settle.isActive())
            m_settle.start();
        placeAgain();
        check();
    });
    // the order of the songs is not in mark() (they move as they play): a move is a change
    connect(client, &OvcpClient::sentLine, this, [this](const QString &line) {
        if (line.startsWith("MOVE ") && !m_saved.isEmpty()) {
            m_saved = "moved";
            keep();
            check();
        }
    });
}

QString OvcpGameTypes::file() const { return QFileInfo(m_path).fileName(); }

QString OvcpGameTypes::nowText() const {
    const qsizetype pads = m_game->orderedLanes().size();
    if (!pads)
        return tr("No shortcuts yet: load a game type.");
    return (m_path.isEmpty() ? QString() : file() + " · ") + (pads == 1 ? tr("1 shortcut") : tr("%1 shortcuts").arg(pads));
}

// ---------- what is this app's alone ----------

void OvcpGameTypes::applyClient(const QJsonObject &client) {
    m_own = client;
    QStringList order, hidden;
    for (const QJsonValue &v : client.value("pads").toArray()) {
        const QString addr = v.toObject().value("lane").toString();
        if (addr.isEmpty() || order.contains(addr))
            continue;
        order << addr;
        if (!v.toObject().value("show").toBool(true))
            hidden << addr;
    }
    QStringList use;
    for (const QJsonValue &v : client.value("order").toArray())
        if (const QString addr = v.toString(); !addr.isEmpty() && !use.contains(addr))
            use << addr;
    m_game->setPadView(order, hidden, use);
    QList<int> buses;
    for (const QJsonValue &v : client.value("buses").toArray())
        buses << v.toInt();
    m_game->setBuses(buses);
    m_draft.clear();
    placeAgain();
}

QJsonObject OvcpGameTypes::laidOut(const QJsonObject &gt, QJsonObject own) const {
    if (own.contains("order") || own.contains("pads"))
        return own;
    const QJsonArray lanes = gt.value("lanes").toArray();
    // The engine reads the shipped files too and knows no order, so that is in the list of them. A copy in the operator's
    // folder is known by its lanes.
    for (const QJsonValue &v : QJsonDocument::fromJson(readText(m_dir + "/index.json").toUtf8()).array())
        if (QJsonDocument::fromJson(readText(m_dir + "/" + v.toObject().value("file").toString()).toUtf8()).object().value("lanes").toArray() == lanes) {
            own["order"] = v.toObject().value("order");
            return own;
        }
    QJsonArray order;
    for (const QJsonValue &l : lanes)
        order << l.toObject().value("lane");
    own["order"] = order;
    return own;
}

void OvcpGameTypes::setDeck(Settings *settings) {
    m_deck = settings;
    connect(settings, &Settings::deckLayoutChanged, this, &OvcpGameTypes::check);
}

void OvcpGameTypes::applyDeck(const QJsonObject &deck) {
    if (!m_deck || !deck.contains("keys"))
        return;
    const QStringList size = deck.value("size").toString().split('x');
    if (size.size() == 2)
        m_deck->setDeckSize({size[0].toInt(), size[1].toInt()});
    const QJsonObject keys = deck.value("keys").toObject();
    keys.isEmpty() ? m_deck->clearDeckKeys() : m_deck->setDeckKeys(keys);
}

QJsonObject OvcpGameTypes::deckPart() const {
    if (!m_deck)
        return {};
    // a layout from before there was one grid is not known here: it is taken over when it is edited
    for (const Deck::Model &m : Deck::models())
        if (m_deck->deckKeys().isEmpty() && !m_deck->deckLayoutBefore(m.id).isEmpty())
            return {};
    QJsonObject d{{"keys", m_deck->deckKeys()}};
    if (const QSize s = m_deck->deckSize(); !s.isEmpty())
        d["size"] = QString("%1x%2").arg(s.width()).arg(s.height());
    return d;
}

// ---------- In-game's blocks ----------

QStringList OvcpGameTypes::shownPads() const {
    QStringList pads;
    for (const OvcpGame::LaneAt &l : m_game->shortcuts())
        if (!m_game->hiddenPads().contains(l.addr))
            pads << l.addr;
    return pads;
}

void OvcpGameTypes::placeAgain() {
    const QStringList pads = shownPads(), ids = Arrange::ids(pads);
    const Arrange::Blocks was = arranging() ? m_draft : m_placed;
    if (arranging()) {
        m_draft = Arrange::fit(m_draft, ids);
        if (m_draft.isEmpty())
            m_draft = Arrange::standard(pads);
    }
    m_placed = Arrange::fit(Arrange::read(m_own.value("ingame").toObject()), ids);
    if (was != (arranging() ? m_draft : m_placed))
        emit arrangedChanged();
}

QVariantMap OvcpGameTypes::arranged() const {
    QVariantMap out;
    const Arrange::Blocks &b = arranging() ? m_draft : m_placed;
    for (auto it = b.begin(); it != b.end(); ++it)
        out[it.key()] = QVariantMap{{"x", it->x()}, {"y", it->y()}, {"w", it->width()}, {"h", it->height()}};
    return out;
}

void OvcpGameTypes::arrange() {
    if (arranging() || !m_game->up())
        return;
    placeAgain();
    const QStringList pads = shownPads();
    m_draft = m_placed.isEmpty() ? Arrange::standard(pads) : m_placed;
    emit arrangedChanged();
}

void OvcpGameTypes::moveBlock(const QString &id, int x, int y) {
    if (!arranging())
        return;
    m_draft = Arrange::moved(m_draft, id, {x, y});
    emit arrangedChanged();
}

void OvcpGameTypes::resizeBlock(const QString &id, int w, int h) {
    if (!arranging())
        return;
    m_draft = Arrange::resized(m_draft, id, {w, h});
    emit arrangedChanged();
}

void OvcpGameTypes::arrangeStandard() {
    if (!arranging())
        return;
    const QStringList pads = shownPads();
    m_draft = Arrange::standard(pads);
    emit arrangedChanged();
}

void OvcpGameTypes::arrangeDone(bool keepIt) {
    if (!arranging())
        return;
    if (keepIt) {
        const QStringList pads = shownPads();
        if (m_draft == Arrange::standard(pads))
            m_own.remove("ingame"); // by itself, which fits the window better than the grid
        else
            m_own["ingame"] = Arrange::write(m_draft);
        keep();
    }
    m_draft.clear();
    placeAgain();
    emit arrangedChanged();
    check();
}

QJsonObject OvcpGameTypes::clientPart() const {
    QJsonArray pads;
    for (const OvcpGame::LaneAt &l : m_game->orderedLanes()) {
        QJsonObject p{{"lane", l.addr}};
        if (m_game->hiddenPads().contains(l.addr))
            p["show"] = false;
        pads << p;
    }
    QJsonObject own = m_own;
    own["pads"] = pads;
    if (const QStringList use = m_game->useOrder(); !use.isEmpty())
        own["order"] = QJsonArray::fromStringList(use);
    if (const QJsonObject d = deckPart(); !d.isEmpty()) {
        QJsonObject deck = own.value("deck").toObject();
        deck.remove("size");
        for (auto it = d.begin(); it != d.end(); ++it)
            deck[it.key()] = it.value();
        own["deck"] = deck;
    }
    return own;
}

QString OvcpGameTypes::mark() const {
    QJsonArray all;
    for (const OvcpGame::LaneAt &l : m_game->orderedLanes()) {
        QStringList clips;
        for (const LaneSong &s : laneSongs(l.lane))
            clips << s.clip;
        clips.sort();
        QJsonObject o{{"lane", l.addr}, {"clips", QJsonArray::fromStringList(clips)}, {"show", !m_game->hiddenPads().contains(l.addr)}};
        for (const char *k : {"name", "color", "icon", "resume", "auto", "mix", "loop", "shuffle", "hold", "shape", "starts", "ends", "then", "with"})
            if (const QJsonValue v = l.lane.value(k); !v.isNull() && !v.isUndefined() && v != QJsonValue(false) && v != QJsonValue(QJsonObject()))
                o[k] = v;
        all << o;
    }
    // this app's own, only when there is any: a preset from before is not changed by that
    if (const QJsonObject placed = m_own.value("ingame").toObject(); !placed.isEmpty())
        all << QJsonObject{{"ingame", placed}};
    if (const QStringList use = m_game->useOrder(); !use.isEmpty())
        all << QJsonObject{{"order", QJsonArray::fromStringList(use)}};
    if (const QJsonArray buses = m_own.value("buses").toArray(); !buses.isEmpty())
        all << QJsonObject{{"buses", buses}};
    if (const QJsonObject deck = deckPart(); !deck.value("keys").toObject().isEmpty())
        all << QJsonObject{{"deck", deck}};
    return QString::fromLatin1(QCryptographicHash::hash(QJsonDocument(all).toJson(QJsonDocument::Compact), QCryptographicHash::Sha1).toHex());
}

void OvcpGameTypes::check() {
    // away from the server nothing is known of the pads; while what was loaded or saved settles, nothing is changed
    if (m_game->up())
        m_dirty = !m_settle.isActive() && !m_saved.isEmpty() && m_saved != mark();
    emit changed();
}

void OvcpGameTypes::settle() {
    m_settle.start();
    keep();
    check();
}

void OvcpGameTypes::keep() {
    m_store.setValue("preset/path", m_path);
    m_store.setValue("preset/name", m_name);
    m_store.setValue("preset/description", m_description);
    m_store.setValue("preset/saved", m_saved);
    m_store.setValue("preset/client", compact(m_own));
}

// ---------- the files ----------

void OvcpGameTypes::readPresets() {
    if (!QDir(m_folder).exists() && QDir().mkpath(m_folder)) {
        for (const QJsonValue &v : QJsonDocument::fromJson(readText(m_dir + "/index.json").toUtf8()).array()) {
            QFile f(m_folder + "/" + gameTypeFile(v.toObject().value("name").toString()));
            if (f.open(QIODevice::WriteOnly | QIODevice::NewOnly))
                f.write(readText(m_dir + "/" + v.toObject().value("file").toString()).toUtf8());
        }
    }
    m_presets.clear();
    const QDir dir(m_folder);
    for (const QString &name : dir.entryList({"*.json"}, QDir::Files, QDir::Name | QDir::IgnoreCase | QDir::LocaleAware)) {
        const QString path = dir.filePath(name);
        const QJsonObject o = QJsonDocument::fromJson(readText(path).toUtf8()).object();
        if (o.value("format").toString() != "rinkdj-game-type")
            continue;
        int pads = 0;
        qsizetype songs = 0;
        for (const QJsonValue &l : o.value("lanes").toArray()) {
            ++pads;
            songs += l.toObject().value("clips").toArray().size();
        }
        m_presets << QVariantMap{{"file", path}, {"name", o.value("name").toString()}, {"description", o.value("description").toString()},
                                 {"pads", pads}, {"songs", int(songs)}, {"current", path == m_path}};
    }
    emit presetsChanged();
}

void OvcpGameTypes::fail(const QString &why) {
    m_preview = {{"kind", "error"}, {"title", "NOT LOADED"}, {"error", why}};
    m_json.clear();
    emit previewChanged();
}

void OvcpGameTypes::loadFile(const QString &pathOrUrl) {
    const QString path = localPath(pathOrUrl);
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly)) {
        fail(tr("%1 could not be read").arg(QFileInfo(path).fileName()));
        return;
    }
    previewText(QString::fromUtf8(f.readAll()), path);
}

void OvcpGameTypes::loadCopy(const QString &path) {
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly))
        fail(tr("%1 could not be read").arg(QFileInfo(path).fileName()));
    else
        previewText(QString::fromUtf8(f.readAll()), {});
}

/// Of a plan made at home (#179): the venue it is for, and the songs to be checked and those no file here covers, by title.
QVariantMap OvcpGameTypes::planFound(const QJsonObject &said) const {
    const auto titles = [&](const char *k) {
        QStringList out;
        for (const QJsonValue &v : said.value(k).toArray()) {
            const QString t = m_client->trackTitle(v.toString()); // a file goes by its name, as everywhere
            out << (t.isEmpty() ? title(v.toString()) : t);
        }
        return out;
    };
    return {{"venue", said.value("venue").toString()}, {"check", titles("check")}, {"uncovered", titles("uncovered")}};
}

void OvcpGameTypes::previewText(const QString &text, const QString &path) {
    QJsonParseError err;
    const QJsonDocument doc = QJsonDocument::fromJson(text.toUtf8(), &err);
    if (!doc.isObject()) {
        fail(tr("Not a game type file: %1").arg(err.error ? err.errorString() : tr("not a JSON object")));
        return;
    }
    QJsonObject gt = doc.object();
    const QJsonObject own = laidOut(gt, gt.value("client").toObject());
    gt.remove("client");
    const QString json = compact(gt);
    const QString id = m_client->request("GAMETYPE CHECK " + json, [this, gt, json, own, path](const OvcpMessage &m) {
        if (!m.ok()) {
            fail(refusalReason(m.head));
            return;
        }
        const GameTypePreview p = gameTypePreview(gt, m.json());
        // the pads gone, as they look now
        QVariantList gone, after;
        for (const OvcpGame::LaneAt &l : m_game->orderedLanes())
            if (p.gone.contains(l.addr)) {
                const auto [icon, color] = lookOf(l.lane);
                gone << QVariantMap{{"name", l.lane.value("name").toString()}, {"icon", icon}, {"color", color}};
            }
        for (const QJsonObject &l : p.after) {
            const auto [icon, color] = lookOf(l);
            after << QVariantMap{{"name", l.value("name").toString()}, {"icon", icon}, {"color", color}};
        }
        m_preview = {{"kind", "preview"}, {"name", p.name}, {"description", p.description}, {"after", after}, {"gone", gone},
                     {"missing", p.missing}, {"mustStop", p.mustStop}, {"unsaved", m_dirty ? m_name : QString()},
                     {"deck", m_deck && own.value("deck").toObject().contains("keys") && own.value("deck").toObject().value("keys") != QJsonValue(m_deck->deckKeys())}};
        m_preview.insert(planFound(m.json()));
        m_json = json;
        m_newOwn = own;
        m_newPath = path;
        m_newDescription = gt.value("description").toString();
        emit previewChanged();
    });
    if (id.isEmpty())
        emit toast(tr("Game type: not connected to the server"));
}

void OvcpGameTypes::confirm() {
    if (!m_json.isEmpty() && m_preview.value("kind") == "preview")
        load(m_json, m_preview.value("name").toString());
}

void OvcpGameTypes::cancel() {
    m_preview.clear();
    m_json.clear();
    emit previewChanged();
}

void OvcpGameTypes::load(const QString &json, const QString &name) {
    if (m_busy)
        return;
    m_busy = true;
    emit previewChanged();
    const QString id = m_client->request("GAMETYPE LOAD " + json, [this, name](const OvcpMessage &m) {
        m_busy = false;
        if (!m.ok()) {
            const bool stop = m.code == 403 && (m.refusal == "gametype.stop_music" || m.head.contains("stop the music"));
            m_preview = {{"kind", "error"},
                         {"title", QString("%1 WAS NOT LOADED").arg(name.isEmpty() ? QString("THE GAME TYPE") : name.toUpper())},
                         {"error", stop ? tr("Stop the music first: a game type loads only while nothing plays.") : refusalReason(m.head)}};
        } else {
            const QJsonObject done = m.json();
            QStringList missing;
            for (const QJsonValue &v : done.value("missing").toArray())
                missing << v.toObject().value("title").toString(v.toObject().value("clip").toString());
            m_name = done.value("name").toString(name);
            m_path = m_newPath;
            m_description = m_newDescription;
            m_preview = {{"kind", "done"}, {"name", m_name}, {"missing", missing}};
            m_preview.insert(planFound(done));
            applyClient(m_newOwn);
            applyDeck(m_newOwn.value("deck").toObject());
            settle();
            emit toast(tr("%1 loaded").arg(m_name));
        }
        m_json.clear();
        emit previewChanged();
    });
    if (id.isEmpty()) {
        m_busy = false;
        emit previewChanged();
        emit toast(tr("Game type: not connected to the server"));
    }
}

void OvcpGameTypes::loadStandard() {
    const QJsonArray shipped = QJsonDocument::fromJson(readText(m_dir + "/index.json").toUtf8()).array();
    QJsonObject standard = shipped.first().toObject();
    for (const QJsonValue &v : shipped)
        if (v.toObject().value("standard").toBool())
            standard = v.toObject();
    const QString text = readText(m_dir + "/" + standard.value("file").toString());
    const QJsonObject gt = QJsonDocument::fromJson(text.toUtf8()).object();
    if (gt.isEmpty()) {
        emit toast(tr("The standard game type could not be read"));
        return;
    }
    if (!m_game->orderedLanes().isEmpty()) {
        previewText(text, {});
        return;
    }
    m_newPath.clear();
    m_newOwn = laidOut(gt, {});
    m_newDescription = gt.value("description").toString();
    load(compact(gt), standard.value("name").toString());
}

void OvcpGameTypes::save() {
    if (!m_path.isEmpty())
        write(m_name, m_path);
}

bool OvcpGameTypes::saveAs(const QString &name, bool replace) {
    const QString n = name.trimmed().isEmpty() ? tr("My game type") : name.trimmed();
    readPresets(); // makes the folder
    const QString path = m_folder + "/" + gameTypeFile(n);
    if (!replace && path != m_path && QFile::exists(path))
        return false;
    write(n, path);
    return true;
}

void OvcpGameTypes::saveCopy(const QString &name, const QString &folder) {
    write(name.trimmed().isEmpty() ? tr("My game type") : name.trimmed(), folder + "/" + gameTypeFile(name), true);
}

void OvcpGameTypes::write(const QString &name, const QString &path, bool copy) {
    const QString id = m_client->request("GAMETYPE GET " + OvcpLine::quote(name), [this, name, path, copy](const OvcpMessage &m) {
        QJsonObject gt = m.json();
        if (!m.ok() || gt.isEmpty()) {
            emit toast(tr("Not saved: %1").arg(refusalReason(m.head)));
            return;
        }
        // GAMETYPE GET knows no description, and nothing of this app's part
        if (!m_description.isEmpty())
            gt["description"] = m_description;
        const QJsonObject own = clientPart();
        gt["client"] = own;
        QSaveFile f(path);
        if (!f.open(QIODevice::WriteOnly) || f.write(QJsonDocument(gt).toJson(QJsonDocument::Indented)) < 0 || !f.commit()) {
            emit toast(tr("Cannot write %1").arg(path));
            return;
        }
        if (copy) {
            emit toast(tr("Saved %1 to %2").arg(name, QFileInfo(path).dir().dirName()));
            emit savedTo(path);
            return;
        }
        m_name = name;
        m_path = path;
        m_own = own;
        // what is there now is what was saved: a change right after is a change
        m_settle.stop();
        m_saved = mark();
        keep();
        check();
        readPresets();
        emit toast(tr("Saved %1").arg(name));
        emit savedTo(path);
    });
    if (id.isEmpty())
        emit toast(tr("Not saved: not connected to the server"));
}

// ---------- the pads ----------

void OvcpGameTypes::send(const QString &cmd, const QString &what, std::function<void()> done) {
    const QString id = m_client->request(cmd, [this, what, done](const OvcpMessage &m) {
        if (!m.ok()) {
            const QString why = refusalReason(m.head);
            emit toast(what + ": " + (why.isEmpty() ? tr("the server refused it") : why));
        } else if (done) {
            done();
        }
    });
    if (id.isEmpty())
        emit toast(tr("%1: not connected to the server").arg(what));
}

void OvcpGameTypes::setShow(const QString &addr, bool on) {
    QStringList hidden = m_game->hiddenPads();
    hidden.removeAll(addr);
    if (!on)
        hidden << addr;
    m_game->setPadView(m_game->padOrder(), hidden, m_game->useOrder());
    m_own = clientPart();
    keep();
}

void OvcpGameTypes::movePad(const QString &addr, int by) {
    const QStringList of = laneOrder(addr.section('-', 0, 0).toInt());
    if (const qsizetype from = of.indexOf(addr); from >= 0)
        placeLane(addr, addr.section('-', 0, 0).toInt(), int(qBound(qsizetype(0), from + by, of.size() - 1)));
}

QStringList OvcpGameTypes::laneOrder(int ch) const {
    QStringList of;
    for (const OvcpGame::LaneAt &l : m_game->orderedLanes())
        if (!ch || l.addr.section('-', 0, 0).toInt() == ch)
            of << l.addr;
    return of;
}

void OvcpGameTypes::placeLane(const QString &addr, int ch, int at) {
    if (const QString why = OvcpRules::laneStuck(m_game->lane(addr)); !why.isEmpty()) {
        emit toast(why); // it says which lane covers which: never while it plays (#316)
        return;
    }
    QStringList of = laneOrder(ch);
    const qsizetype was = of.indexOf(addr);
    of.removeAll(addr);
    at = qBound(0, at, int(of.size()));
    const auto put = [this, addr, ch, at](const QString &as, const QStringList &group) {
        QStringList order = laneOrder();
        order.removeAll(addr);
        // in front of the one it comes before, else after the last of the group
        const qsizetype next = at < group.size() ? order.indexOf(group[at]) : group.isEmpty() ? order.size() : order.indexOf(group.last()) + 1;
        order.insert(next < 0 ? order.size() : next, as);
        QStringList hidden = m_game->hiddenPads();
        hidden.replaceInStrings(QRegularExpression("^" + addr + "$"), as);
        // In-game has an order of its own: the one moved comes beside the same lane there, and no other moves
        QStringList use = m_game->useOrder();
        if (!use.isEmpty() && as != addr) {
            use.replaceInStrings(QRegularExpression("^" + addr + "$"), as); // to another bus: its place stays
        } else if (!use.isEmpty()) {
            use.removeAll(addr);
            const qsizetype i = at < group.size() ? use.indexOf(group[at]) : -1, last = at > 0 ? use.indexOf(group[at - 1]) : -1;
            use.insert(i >= 0 ? i : last >= 0 ? last + 1 : use.size(), as);
        }
        m_game->setPadView(order, hidden, use);
        m_own = clientPart();
        keep();
    };
    if (was >= 0) {
        if (was != at) {
            put(addr, of);
            emit placed(addr, int(was), addr, at);
        }
        return;
    }
    // to another group (#264): the server moves it with its songs, and its place in In-game stays
    const QString as = laneBetween(m_game->channels(), ch, at ? of[at - 1] : QString(), at < of.size() ? of[at] : QString());
    if (as.isEmpty())
        return;
    const int old = int(laneOrder(addr.section('-', 0, 0).toInt()).indexOf(addr));
    send(QString("LANE MOVE %1 %2").arg(addr, as), tr("Move lane"), [this, put, addr, as, of, old, at] {
        if (QJsonObject placed = m_own.value("ingame").toObject(); placed.contains(addr)) {
            placed[as] = placed.take(addr);
            m_own["ingame"] = placed;
        }
        put(as, of);
        emit moved(addr, as);
        emit placed(addr, old, as, at);
    });
}

static QString thenWords(const QString &to, int n, bool beat) {
    const QString how = beat ? QString("BEAT %1").arg(qBound(1, n, 64)) : QString("MIX %1").arg(qBound(0, n, 60000));
    return " THEN " + (to.isEmpty() ? "OFF" : to + " " + how);
}

/// What LANE ADD and LANE SET take of a setup, without its name: what is other than it `was`.
static QString lookWords(const QVariantMap &was, const QVariantMap &look) {
    const auto other = [&](const char *k) { return look.contains(k) && look.value(k) != was.value(k); };
    QString out;
    if (other("color") && !look.value("color").toString().isEmpty())
        out += " COLOR " + look.value("color").toString();
    if (other("icon") && !look.value("icon").toString().isEmpty())
        out += " ICON " + OvcpLine::quote(look.value("icon").toString());
    if (other("resume"))
        out += QString(" RESUME ") + (look.value("resume").toBool() ? "ON" : "OFF");
    // the length and the shape (#91) are one word's
    if (other("mix") || other("cut"))
        out += QString(" MIX %1 %2").arg(qBound(0, look.value("mix").toInt(), 60000)).arg(look.value("cut").toBool() ? "CUT" : "SMOOTH");
    const QVariantMap then = look.value("then").toMap(), had = was.value("then").toMap();
    if (look.contains("then") && (then.value("to") != had.value("to") || then.value("n") != had.value("n") || then.value("beat") != had.value("beat")))
        out += thenWords(then.value("to").toString(), then.value("n").toInt(), then.value("beat").toBool());
    if (const QStringList with = look.value("with").toStringList(); look.contains("with") && with != was.value("with").toStringList())
        out += " WITH " + (with.isEmpty() ? "OFF" : with.join(' '));
    return out;
}

void OvcpGameTypes::setLane(const QString &addr, const QVariantMap &was, const QVariantMap &look) {
    QString words = lookWords(was, look);
    if (const QString name = look.value("name").toString().trimmed(); !name.isEmpty() && name != was.value("name").toString())
        words = " NAME " + OvcpLine::quote(name) + words;
    if (!words.isEmpty())
        send("LANE SET " + addr + words, tr("Edit lane"));
}

void OvcpGameTypes::addLane(int ch, const QVariantMap &look) {
    const QList<Group> all = groups(m_game->channels());
    const QString addr = newLane(m_game->channels(), ch);
    if (addr.isEmpty()) {
        emit toast(tr("No buses set up: see default.toml on the server"));
        return;
    }
    // beside the music: a sound effect, one sound that every press has (#264)
    const bool sound = ch != all.first().ch;
    static const QVariantMap standard{{"color", ""}, {"icon", ""}, {"resume", false}, {"mix", 0}, {"cut", false}, {"with", QStringList()}};
    send("LANE ADD " + addr + " " + OvcpLine::quote(look.value("name").toString()) + (sound ? " LOOP ON" : "") + lookWords(standard, look), tr("Add lane"), [this, addr] {
        // last on the screen, whatever its layer; one that was there before may have been hidden
        QStringList order = laneOrder(), hidden = m_game->hiddenPads(), use = m_game->useOrder();
        use.removeAll(addr);
        order.removeAll(addr);
        hidden.removeAll(addr);
        m_game->setPadView(order << addr, hidden, use);
        emit added(addr);
    });
}

void OvcpGameTypes::removePad(const QString &addr) { send("LANE REMOVE " + addr, tr("Remove shortcut")); }

void OvcpGameTypes::setBuses(QList<int> shown) {
    std::sort(shown.begin(), shown.end());
    // all of them is what a game type that says nothing has
    if (shown.size() == groups(m_game->channels()).size())
        shown.clear();
    QJsonArray buses;
    for (const int ch : std::as_const(shown))
        buses << ch;
    if (buses.isEmpty())
        m_own.remove("buses");
    else
        m_own["buses"] = buses;
    m_game->setBuses(shown);
    keep();
    check();
}

void OvcpGameTypes::addBus(int ch) {
    QList<int> shown;
    for (const Group &g : groups(m_game->channels()))
        if (g.ch == ch || m_game->showsBus(g.ch))
            shown << g.ch;
    setBuses(shown);
}

void OvcpGameTypes::removeBus(int ch) {
    QList<int> shown;
    QString name;
    for (const Group &g : groups(m_game->channels())) {
        if (g.ch == ch)
            name = g.name;
        else if (m_game->showsBus(g.ch))
            shown << g.ch;
    }
    if (const qsizetype n = laneOrder(ch).size())
        emit toast(n == 1 ? tr("%1 has a lane: move or remove it first").arg(name) : tr("%1 has %2 lanes: move or remove them first").arg(name).arg(n));
    else if (shown.isEmpty())
        emit toast(tr("%1 is the only bus: it stays").arg(name));
    else
        setBuses(shown);
}

void OvcpGameTypes::rename(const QString &addr, const QString &name) {
    if (!name.trimmed().isEmpty())
        send(QString("LANE SET %1 NAME %2").arg(addr, OvcpLine::quote(name.trimmed())), tr("Name"));
}

void OvcpGameTypes::setFlag(const QString &addr, const QString &flag, bool on) {
    if (QStringList({"AUTO", "LOOP", "SHUFFLE", "HOLD", "RESUME"}).contains(flag))
        send(QString("LANE SET %1 %2 %3").arg(addr, flag, on ? "ON" : "OFF"), tr("Shortcut"));
}

void OvcpGameTypes::setThen(const QString &addr, const QString &to, int n, bool beat) {
    send(QString("LANE SET %1").arg(addr) + thenWords(to, n, beat), tr("Hand over"));
}

void OvcpGameTypes::setWith(const QString &addr, const QString &other, bool on) {
    QStringList with = m_game->lane(addr).value("with").toVariant().toStringList();
    with.removeAll(other);
    if (on)
        with << other;
    send(QString("LANE SET %1 WITH %2").arg(addr, with.isEmpty() ? "OFF" : with.join(' ')), tr("Shortcut"));
}
