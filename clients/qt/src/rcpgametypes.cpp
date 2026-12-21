#include "rcpgametypes.h"
#include "rcpclient.h"
#include "rcpgame.h"
#include "rcpline.h"
#include "rcprules.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QSaveFile>
#include <QUrl>

using namespace RcpRules;

static QString localPath(const QString &pathOrUrl) {
    const QUrl u(pathOrUrl);
    return u.isLocalFile() ? u.toLocalFile() : pathOrUrl;
}

RcpGameTypes::RcpGameTypes(RcpClient *client, RcpGame *game, const QString &dir, QObject *parent)
    : QObject(parent), m_client(client), m_game(game), m_dir(dir) {
    QFile f(m_dir + "/index.json");
    if (f.open(QIODevice::ReadOnly))
        m_shipped = QJsonDocument::fromJson(f.readAll()).array().toVariantList();
    connect(game, &RcpGame::changed, this, &RcpGameTypes::changed);
}

bool RcpGameTypes::hasLanes() const {
    for (const QJsonValue &c : m_game->channels())
        if (!c.toObject().value("layers").toObject().isEmpty())
            return true;
    return false;
}

QVariantList RcpGameTypes::now() const {
    QList<QPair<QJsonObject, QString>> all; // lane, "ch-layer"
    const QJsonObject chans = m_game->channels();
    for (auto c = chans.begin(); c != chans.end(); ++c) {
        const QJsonObject layers = c->toObject().value("layers").toObject();
        for (auto l = layers.begin(); l != layers.end(); ++l)
            all << qMakePair(l->toObject(), c.key() + "-" + l.key());
    }
    auto num = [](const QString &a) { return qMakePair(a.section('-', 0, 0).toInt(), a.section('-', 1, 1).toInt()); };
    std::sort(all.begin(), all.end(), [&](const auto &a, const auto &b) {
        const bool pa = isPreset(a.first), pb = isPreset(b.first);
        return pa != pb ? pb : num(a.second) < num(b.second);
    });
    QVariantList out;
    for (const auto &[lane, addr] : all) {
        const auto [icon, color] = lookOf(lane);
        out << QVariantMap{{"name", lane.value("name").toString()}, {"icon", icon}, {"color", color}, {"pad", isPreset(lane)}, {"addr", addr}};
    }
    return out;
}

QString RcpGameTypes::nowText() const {
    const QVariantList all = now();
    if (all.isEmpty())
        return "No pads yet: load a game type.";
    int fx = 0;
    for (const QVariant &v : all)
        fx += v.toMap().value("pad").toBool();
    const int pads = int(all.size()) - fx;
    const QString name = m_game->session().value("name").toString();
    return (name.isEmpty() ? QString() : name + " · ") + QString("%1 pad%2, %3 sound effect%4").arg(pads).arg(pads == 1 ? "" : "s").arg(fx).arg(fx == 1 ? "" : "s");
}

QString RcpGameTypes::readShipped(const QString &file) const {
    // only the files index.json names
    for (const QVariant &v : m_shipped)
        if (v.toMap().value("file").toString() == file) {
            QFile f(m_dir + "/" + file);
            if (f.open(QIODevice::ReadOnly))
                return QString::fromUtf8(f.readAll());
        }
    return {};
}

void RcpGameTypes::loadShipped(const QString &file) {
    for (const QVariant &v : m_shipped)
        if (v.toMap().value("file").toString() == file && v.toMap().value("standard").toBool() && !hasLanes()) {
            loadStandard();
            return;
        }
    const QString text = readShipped(file);
    if (text.isEmpty()) {
        emit toast("That game type could not be read");
        return;
    }
    previewText(text);
}

void RcpGameTypes::loadFile(const QString &pathOrUrl) {
    QFile f(localPath(pathOrUrl));
    if (!f.open(QIODevice::ReadOnly)) {
        m_preview = {{"kind", "error"}, {"title", "NOT LOADED"}, {"error", QString("%1 could not be read").arg(QFileInfo(f).fileName())}};
        emit previewChanged();
        return;
    }
    previewText(QString::fromUtf8(f.readAll()));
}

void RcpGameTypes::previewText(const QString &text) {
    QJsonParseError err;
    const QJsonDocument doc = QJsonDocument::fromJson(text.toUtf8(), &err);
    if (!doc.isObject()) {
        m_preview = {{"kind", "error"}, {"title", "NOT LOADED"}, {"error", "Not a game type file: " + (err.error ? err.errorString() : QString("not a JSON object"))}};
        m_json.clear();
        emit previewChanged();
        return;
    }
    const QJsonObject gt = doc.object();
    const QString json = QString::fromUtf8(QJsonDocument(gt).toJson(QJsonDocument::Compact));
    sent << "GAMETYPE CHECK";
    const QString id = m_client->request("GAMETYPE CHECK " + json, [this, gt, json](const RcpMessage &m) {
        if (!m.ok()) {
            m_preview = {{"kind", "error"}, {"title", "NOT LOADED"}, {"error", refusalReason(m.head)}};
            m_json.clear();
        } else {
            const GameTypePreview p = gameTypePreview(gt, m.json());
            // the pads gone, as they look now
            QVariantList gone;
            for (const QVariant &v : now())
                if (p.gone.contains(v.toMap().value("addr").toString()))
                    gone << v;
            QVariantList after;
            for (const QJsonObject &l : p.after) {
                QJsonObject x = l;
                x["pad"] = l.value("pad").toBool();
                const auto [icon, color] = lookOf(x);
                after << QVariantMap{{"name", l.value("name").toString()}, {"icon", icon}, {"color", color}, {"pad", l.value("pad").toBool()}};
            }
            m_preview = {{"kind", "preview"}, {"name", p.name}, {"description", p.description}, {"after", after}, {"gone", gone},
                         {"missing", p.missing}, {"mustStop", p.mustStop}};
            m_json = json;
        }
        emit previewChanged();
    });
    if (id.isEmpty())
        emit toast("Game type: not connected to the server");
}

void RcpGameTypes::confirm() {
    if (m_json.isEmpty() || m_preview.value("kind") != "preview")
        return;
    load(m_json, m_preview.value("name").toString());
}

void RcpGameTypes::cancel() {
    m_preview.clear();
    m_json.clear();
    emit previewChanged();
}

void RcpGameTypes::load(const QString &json, const QString &name) {
    if (m_busy)
        return;
    m_busy = true;
    emit previewChanged();
    sent << "GAMETYPE LOAD";
    const QString id = m_client->request("GAMETYPE LOAD " + json, [this, name](const RcpMessage &m) {
        m_busy = false;
        if (!m.ok()) {
            const bool stop = m.code == 403 && m.head.contains("stop the music");
            m_preview = {{"kind", "error"},
                         {"title", QString("%1 WAS NOT LOADED").arg(name.isEmpty() ? QString("THE GAME TYPE") : name.toUpper())},
                         {"error", stop ? QString("Stop the music first: a game type loads only while nothing plays.") : refusalReason(m.head)}};
        } else {
            const QJsonObject done = m.json();
            QStringList missing;
            for (const QJsonValue &v : done.value("missing").toArray())
                missing << v.toObject().value("clip").toString();
            m_preview = {{"kind", "done"}, {"name", done.value("name").toString(name)}, {"missing", missing}};
            emit toast(done.value("name").toString(name) + " loaded");
        }
        m_json.clear();
        emit previewChanged();
    });
    if (id.isEmpty()) {
        m_busy = false;
        emit previewChanged();
        emit toast("Game type: not connected to the server");
    }
}

void RcpGameTypes::loadStandard() {
    QVariantMap standard;
    for (const QVariant &v : m_shipped)
        if (v.toMap().value("standard").toBool())
            standard = v.toMap();
    if (standard.isEmpty() && !m_shipped.isEmpty())
        standard = m_shipped.first().toMap();
    if (standard.isEmpty()) {
        emit toast("No standard game type came with this app");
        return;
    }
    const QString text = readShipped(standard.value("file").toString());
    const QJsonDocument doc = QJsonDocument::fromJson(text.toUtf8());
    if (!doc.isObject()) {
        emit toast("The standard game type could not be read");
        return;
    }
    if (!hasLanes())
        load(QString::fromUtf8(doc.toJson(QJsonDocument::Compact)), standard.value("name").toString());
    else
        previewText(text);
}

QString RcpGameTypes::fileName(const QString &name) const { return gameTypeFile(name.trimmed().isEmpty() ? QString("My game type") : name); }

void RcpGameTypes::save(const QString &name, const QString &pathOrUrl) {
    const QString n = name.trimmed().isEmpty() ? QString("My game type") : name.trimmed();
    QString path = localPath(pathOrUrl);
    if (QFileInfo(path).isDir())
        path = QDir(path).filePath(gameTypeFile(n));
    sent << "GAMETYPE GET " + RcpLine::quote(n);
    const QString id = m_client->request("GAMETYPE GET " + RcpLine::quote(n), [this, path](const RcpMessage &m) {
        if (!m.ok()) {
            emit toast("Save game type: " + refusalReason(m.head));
            return;
        }
        QSaveFile f(path);
        if (!f.open(QIODevice::WriteOnly)) {
            emit toast("Cannot write " + path);
            return;
        }
        f.write(QJsonDocument(m.json()).toJson(QJsonDocument::Indented));
        if (!f.commit()) {
            emit toast("Cannot write " + path);
            return;
        }
        emit toast("Saved as " + QFileInfo(path).fileName());
        emit savedTo(path);
    });
    if (id.isEmpty())
        emit toast("Save game type: not connected to the server");
}
