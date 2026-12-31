#include "kitupdate.h"

#include "ovcpclient.h"
#include "settings.h"

#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QLocale>
#include <QNetworkReply>
#include <QRegularExpression>
#include <QSslCertificate>
#include <QSslConfiguration>
#include <QStandardPaths>
#include <QVersionNumber>

/// It takes a few minutes to start again; after that the page says as usual that there is no connection.
static constexpr int RestartSeconds = 180, AwaySeconds = 600;
/// The engine looks every 2 s for what the kit says of an update.
static constexpr int WhyMs = 5000;

static QVersionNumber number(const QString &v) { return QVersionNumber::fromString(v).normalized(); }

KitUpdate::KitUpdate(OvcpClient *client, Settings *settings, const QString &releases, std::function<QDateTime()> now, QObject *parent)
    : QObject(parent), m_client(client), m_settings(settings), m_releases(releases), m_now(now ? now : [] { return QDateTime::currentDateTime(); }), m_kept(settings->kitUpdate()) {
    connect(client, &OvcpClient::stateChanged, this, &KitUpdate::onState);
    connect(client, &OvcpClient::connectedChanged, this, &KitUpdate::onState);
    connect(client, &OvcpClient::accessChanged, this, &KitUpdate::changed);
    connect(&m_daily, &QTimer::timeout, this, &KitUpdate::daily);
    m_daily.start(10 * 60 * 1000);
    QTimer::singleShot(5000, this, &KitUpdate::daily);
    // the bar while it starts again
    connect(&m_every, &QTimer::timeout, this, &KitUpdate::changed);
    m_every.setInterval(1000);
    m_wait.setSingleShot(true);
    connect(&m_wait, &QTimer::timeout, this, [this] { if (m_work == Sent) work(Nothing); });
    m_why.setSingleShot(true);
    connect(&m_why, &QTimer::timeout, this, [this] { notTaken("send"); });
}

KitUpdate::~KitUpdate() {
    if (m_reply) {
        m_reply->disconnect(this);
        m_reply->abort();
    }
}

void KitUpdate::daily() {
    const QDateTime at = m_kept.value("looked").toDateTime();
    if (!m_kept.value("arch").toString().isEmpty() && (!at.isValid() || at.secsTo(m_now()) > 24 * 3600))
        look();
    emit changed(); // a new day
}

QString KitUpdate::folder() { return QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation) + "/updates"; }

QJsonObject KitUpdate::engine() const { return m_client->state().value("update").toObject(); }
bool KitUpdate::kitHere() const { return m_client->connected() && m_client->access() == "full" && !engine().isEmpty(); }
QString KitUpdate::key(const QJsonObject &u) const { return QString("%1 %2 %3").arg(u.value("state").toString(), u.value("version").toString()).arg(u.value("at").toInteger()); }

void KitUpdate::keep(const QString &key, const QVariant &v) {
    if (m_kept.value(key) == v)
        return;
    m_kept[key] = v;
    m_settings->setKitUpdate(m_kept);
}

void KitUpdate::work(Work w) {
    m_work = w;
    emit changed();
}

void KitUpdate::onState() {
    if (kitHere()) {
        const QJsonObject u = engine();
        const QString state = u.value("state").toString(), running = u.value("running").toString();
        if (u != m_was) {
            m_was = u;
            if (state == "restarting")
                m_restarts = m_now();
            else if (state != "installing")
                m_restarts = {};
            if (m_work == Sent && state != "none" && state != "checking" && state != "ready")
                m_work = Nothing;
            if (const QString why = saysWhy(); m_why.isActive() && !why.isEmpty())
                notTaken(why);
        }
        const bool first = m_kept.value("arch").toString().isEmpty();
        keep("running", running);
        keep("arch", u.value("arch").toString());
        // what it has now needs no room here any more
        const Release r{m_kept.value("version").toString(), {}, m_kept.value("name").toString(), {}, 0};
        if (!r.name.isEmpty() && number(running) >= number(r.version))
            QFile::remove(folder() + "/" + r.name);
        if (first)
            look();
    }
    // it is away, as it said that it would be
    m_restarts.isValid() && m_restarts.secsTo(m_now()) < AwaySeconds ? m_every.start() : m_every.stop();
    emit changed();
}

KitUpdate::Release KitUpdate::newer() const {
    const Release r{m_kept.value("version").toString(), m_kept.value("url").toString(), m_kept.value("name").toString(), m_kept.value("page").toString(), m_kept.value("size").toLongLong()};
    // one that was taken back is not offered again: a newer one is
    return !r.name.isEmpty() && r.version != m_kept.value("failed").toString() && number(r.version) > number(m_kept.value("running").toString()) ? r : Release{};
}

QString KitUpdate::fetched(const Release &r) const {
    const QString at = folder() + "/" + r.name;
    return !r.name.isEmpty() && QFileInfo(at).size() == r.size ? at : QString();
}

// ---------- finding and fetching it ----------

/// Nothing is said of this computer or of the kit: GitHub gets the question alone.
static QNetworkRequest ask(const QUrl &url) {
    QNetworkRequest r(url);
    r.setHeader(QNetworkRequest::UserAgentHeader, "OV DJ");
    r.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::NoLessSafeRedirectPolicy);
    r.setAttribute(QNetworkRequest::CookieSaveControlAttribute, QNetworkRequest::Manual);
    r.setAttribute(QNetworkRequest::CookieLoadControlAttribute, QNetworkRequest::Manual);
    return r;
}

void KitUpdate::look() {
    if (m_releases.isEmpty() || m_work != Nothing)
        return;
    QNetworkRequest q = ask(QUrl(m_releases));
    q.setRawHeader("Accept", "application/vnd.github+json");
    q.setTransferTimeout(20000);
    QNetworkReply *r = m_reply = m_net.get(q);
    connect(r, &QNetworkReply::finished, this, [this, r] { looked(r); });
    work(Looking);
}

void KitUpdate::looked(QNetworkReply *r) {
    r->deleteLater();
    // 404: no release has been made
    const bool none = r->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt() == 404;
    m_offline = r->error() != QNetworkReply::NoError && !none;
    if (!m_offline) {
        const QJsonObject o = none ? QJsonObject() : QJsonDocument::fromJson(r->readAll()).object();
        static const QRegularExpression tag("^v?(\\d+(?:\\.\\d+){1,2})$");
        const QString version = tag.match(o.value("tag_name").toString()).captured(1);
        Release found;
        if (!version.isEmpty() && !o.value("prerelease").toBool() && !o.value("draft").toBool())
            for (const QJsonValue &v : o.value("assets").toArray()) {
                const QJsonObject a = v.toObject();
                if (a.value("name").toString() == QString("ovdj-kit-%1-%2.ovdj-update").arg(version, m_kept.value("arch").toString()))
                    found = {version, a.value("browser_download_url").toString(), a.value("name").toString(), o.value("html_url").toString(), a.value("size").toInteger()};
            }
        // one fetched before, for nobody now
        if (const QString old = m_kept.value("name").toString(); !old.isEmpty() && old != found.name)
            QFile::remove(folder() + "/" + old);
        keep("version", found.version);
        keep("url", found.url);
        keep("name", found.name);
        keep("page", found.page);
        keep("size", found.size);
        keep("looked", m_now());
    }
    work(Nothing);
}

void KitUpdate::fetch(bool thenSend) {
    const Release r = newer();
    if (r.name.isEmpty() || m_work != Nothing)
        return;
    m_error.clear();
    m_thenSend = thenSend;
    if (const QString at = fetched(r); !at.isEmpty())
        return thenSend ? sendFile(at, r.version) : emit changed();
    QDir().mkpath(folder());
    m_file.setFileName(folder() + "/" + r.name + ".part");
    if (!m_file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        m_error = "room";
        return emit changed();
    }
    QNetworkRequest q = ask(QUrl(r.url));
    q.setTransferTimeout(60000); // without a byte
    QNetworkReply *n = m_reply = m_net.get(q);
    n->setReadBufferSize(8 << 20);
    m_done = 0;
    m_total = r.size;
    m_version = r.version;
    m_clock.start();
    const auto take = [this, n] {
        const QByteArray part = n->readAll();
        if (m_file.write(part) != part.size()) {
            m_error = "room";
            n->abort();
            return;
        }
        m_done += part.size();
        emit changed();
    };
    connect(n, &QNetworkReply::readyRead, this, take);
    connect(n, &QNetworkReply::finished, this, [this, n, r, take] {
        n->deleteLater();
        const bool stopped = m_work != Fetching;
        if (!stopped && n->error() == QNetworkReply::NoError)
            take();
        const bool whole = m_file.flush() && m_file.size() == r.size && n->error() == QNetworkReply::NoError && !stopped && m_error.isEmpty();
        m_file.close();
        const QString at = folder() + "/" + r.name;
        QFile::remove(at);
        if (!whole || !m_file.rename(at)) {
            m_file.remove();
            if (!stopped && m_error.isEmpty())
                m_error = "fetch";
            return work(Nothing);
        }
        m_work = Nothing;
        if (m_thenSend && kitHere())
            sendFile(at, r.version);
        emit changed();
    });
    work(Fetching);
}

// ---------- sending it ----------

void KitUpdate::send(const QUrl &file) {
    if (m_work != Nothing || !kitHere())
        return;
    static const QRegularExpression name("^ovdj-kit-(\\d+(?:\\.\\d+)*)-");
    sendFile(file.isLocalFile() ? file.toLocalFile() : file.toString(), name.match(file.fileName()).captured(1));
}

void KitUpdate::sendFile(const QString &path, const QString &version) {
    m_error.clear();
    m_version = version;
    auto *file = new QFile(path);
    if (!file->open(QIODevice::ReadOnly)) {
        delete file;
        m_error = "file";
        return emit changed();
    }
    QUrl to;
    const quint16 secure = m_client->secureWebPort();
    to.setScheme(secure ? "https" : "http");
    to.setHost(m_client->host());
    to.setPort(secure ? secure : engine().value("port").toInt(80));
    to.setPath("/update");
    QNetworkRequest q(to);
    q.setHeader(QNetworkRequest::UserAgentHeader, "OV DJ");
    q.setHeader(QNetworkRequest::ContentTypeHeader, "application/octet-stream");
    if (const QString t = m_client->token(); !t.isEmpty())
        q.setRawHeader("Authorization", "Bearer " + t.toUtf8());
    m_before = key(engine());
    m_done = 0;
    m_total = file->size();
    m_clock.start();
    QNetworkReply *r = m_reply = m_net.post(q, file); // read from the disk as it goes
    if (secure) {
        // the box's own certificate: its key is looked at before anything is sent (this comes first)
        r->ignoreSslErrors();
        connect(r, &QNetworkReply::encrypted, this, [r, key = m_client->key()] {
            if (OvcpClient::keyOf(r->sslConfiguration().peerCertificate().toDer()) != key)
                r->abort();
        });
    }
    file->setParent(r); // also after a stop it is read for a moment
    connect(r, &QNetworkReply::uploadProgress, this, [this](qint64 n, qint64) {
        m_done = qMax(m_done, n);
        emit changed();
    });
    connect(r, &QNetworkReply::finished, this, [this, r] { sent(r); });
    work(Sending);
}

void KitUpdate::sent(QNetworkReply *r) {
    r->deleteLater();
    if (m_work != Sending)
        return; // stopped here
    if (auto *file = r->findChild<QFile *>())
        file->close(); // Windows removes no file that is open
    const QJsonObject o = QJsonDocument::fromJson(r->isOpen() ? r->readAll() : QByteArray()).object();
    if (o.value("ok").toBool()) {
        m_wait.start(10000); // until the engine says that it waits
        return work(Sent);
    }
    // The engine's own word. Without one the send broke off. A large file that is refused at its beginning is closed on while it is
    // sent, and the answer is lost with it (#554): the engine's state says why in a moment.
    QString why = o.value("error").toString();
    if (why.isEmpty())
        why = saysWhy();
    why.isEmpty() ? m_why.start(WhyMs) : notTaken(why);
}

QString KitUpdate::saysWhy() const {
    const QJsonObject u = engine();
    return u.value("state") == "refused" && u.value("by") != "stick" && key(u) != m_before ? u.value("why").toString() : QString();
}

void KitUpdate::notTaken(const QString &why) {
    m_why.stop();
    // what the state says is shown from there, and closed there
    m_error = saysWhy().isEmpty() ? why : QString();
    if (why == "damaged" || why == "signature")
        if (const Release n = newer(); !n.name.isEmpty())
            QFile::remove(folder() + "/" + n.name); // the next press fetches it again
    work(Nothing);
}

void KitUpdate::stop() {
    if (m_work != Fetching && m_work != Sending)
        return;
    m_why.stop();
    m_work = Nothing;
    if (m_reply)
        m_reply->abort();
    emit changed();
}

void KitUpdate::press(const QString &is) {
    const QString state = engine().value("state").toString();
    if (is == "install") {
        keep("noticed", newer().version.isEmpty() ? engine().value("version").toString() : newer().version);
        keep("again", {});
        if (kitHere())
            keep("seen", key(engine()));
        m_error.clear();
        // a newer one than the one that is there already goes before it
        const bool there = state == "ready" && number(engine().value("version").toString()) >= number(newer().version);
        if (there)
            m_client->request("UPDATE INSTALL");
        else
            fetch(true);
    } else if (is == "fetch") {
        fetch(false);
    } else if (is == "stop") {
        stop();
    } else if (is == "later") {
        // asked again tomorrow
        keep("again", m_now().date().addDays(1));
        keep("noticed", {});
        m_client->request("UPDATE LATER");
    } else if (is == "look") {
        m_error.clear();
        look();
    } else if (is == "news") {
        const Release r = newer();
        const QString v = engine().value("version").toString();
        emit openLink(!r.page.isEmpty() ? r.page : "https://github.com/fa1k3n/ovdj/releases/tag/v" + v);
    } else if (is == "ok") {
        m_error.clear();
        if (state == "back")
            keep("failed", engine().value("version").toString());
        keep("seen", key(engine()));
    }
    emit changed();
}

void KitUpdate::answer(bool install) {
    const QString v = newer().version;
    keep("noticed", v.isEmpty() ? engine().value("version").toString() : v);
    keep("again", {});
    if (install)
        press("install");
    emit changed();
}

// ---------- what is said ----------

bool KitUpdate::shown() const {
    if (kitHere())
        return true;
    const bool starts = m_restarts.isValid() && m_restarts.secsTo(m_now()) < AwaySeconds;
    return !m_client->connected() && (starts || m_work == Fetching || !newer().name.isEmpty());
}

bool KitUpdate::asks() const {
    const QString s = shown() ? row().value("state").toString() : QString();
    return s == "ready" || s == "back" || s == "refused" || s == "error";
}

QVariantMap KitUpdate::network() const {
    const QJsonObject n = m_client->state().value("network").toObject();
    if (!m_client->connected() || n.isEmpty())
        return {};
    const QString own = n.value("own").toString(), venue = n.value("venue").toString(), address = n.value("address").toString();
    const bool there = !address.isEmpty(), at = n.value("wifi").toString() == "venue";
    QString wrong = n.value("error").toString();
    if (!wrong.isEmpty())
        wrong = wrong.at(0).toUpper() + wrong.mid(1) + ".";
    // without an address it is on its way there
    const QString title = at ? (there ? tr("On %1") : tr("Joining %1 …")).arg(venue) : there ? tr("On its own network, %1").arg(own) : tr("Starting its own network …");
    const QString text = there ? tr("At %1 (ovdj.local)").arg(address) : at ? tr("It may take a minute. If it cannot, its own network %1 comes back.").arg(own) : QString();
    return {{"title", title}, {"text", text}, {"wrong", wrong}, {"tone", there ? "ok" : "warn"}};
}

QVariantMap KitUpdate::notice() const {
    if (!kitHere() || row().value("state") != "ready")
        return {};
    const QString v = row().value("version").toString();
    const QDate again = m_kept.value("again").toDate();
    if (m_kept.value("noticed").toString() == v || (again.isValid() && m_now().date() < again))
        return {};
    return {{"title", tr("An update for OV DJ Engine is ready")}, {"text", tr("OV DJ %1. It takes about 5 minutes, when nothing plays.").arg(v)}};
}

QString KitUpdate::left() const {
    const int percent = m_total > 0 ? int(100 * m_done / m_total) : 0;
    const qint64 ms = m_clock.elapsed();
    if (ms < 5000 || m_done <= 0)
        return tr("%1 %").arg(percent) + ".";
    const int min = int(double(m_total - m_done) / double(m_done) * double(ms) / 60000.0 + 0.999);
    return min <= 1 ? tr("%1 %, less than a minute left.").arg(percent) : tr("%1 %, about %2 minutes left.").arg(percent).arg(min);
}

QVariantMap KitUpdate::row() const {
    const auto button = [](const char *is, const QString &text, bool main = false) { return QVariant(QVariantMap{{"is", is}, {"text", text}, {"main", main}}); };
    const auto make = [](const char *state, const QString &title, const QString &text, const QVariantList &buttons = {}, const char *tone = "", double done = -1) {
        return QVariantMap{{"state", state}, {"title", title}, {"text", text}, {"buttons", buttons}, {"tone", tone}, {"done", done}, {"version", ""}};
    };
    const bool here = kitHere();
    const QJsonObject u = here ? engine() : m_was;
    const QString state = u.value("state").toString(), version = u.value("version").toString(), running = m_kept.value("running").toString(), why = u.value("why").toString();
    const bool stick = u.value("by").toString() == "stick", seen = m_kept.value("seen").toString() == key(u);
    const QString nothing = tr("Nothing was changed.");
    const double part = m_total > 0 ? double(m_done) / double(m_total) : 0;
    const QString waits = tr("It is installed when the music has stopped and no game is on.");

    if (m_work == Fetching)
        return make("fetching", tr("Fetching OV DJ %1").arg(m_version), left() + " " + (m_thenSend ? tr("Then it is sent to OV DJ Engine. The music plays as usual.") : tr("It is kept on this computer until OV DJ Engine is here.")),
                    {button("stop", tr("Stop"))}, "", part);
    if (m_work == Sending)
        return make("sending", m_version.isEmpty() ? tr("Sending the update to OV DJ Engine") : tr("Sending %1 to OV DJ Engine").arg(m_version),
                    left() + " " + tr("The music plays as usual, and this device has to stay on."), {button("stop", tr("Stop sending"))}, "", part);
    if (m_work == Sent)
        return make("waiting", m_version.isEmpty() ? tr("The update is on OV DJ Engine, and waits") : tr("%1 is on OV DJ Engine, and waits").arg(m_version), waits);

    if (m_restarts.isValid() && (!here || state == "restarting") && m_restarts.secsTo(m_now()) < AwaySeconds)
        return make("restarting", tr("OV DJ Engine is being updated"), tr("It starts again now. This device finds it by itself, in about 2 minutes."), {}, "",
                    qMin(0.95, double(m_restarts.secsTo(m_now())) / RestartSeconds));

    // `why` is the kit's word, from its state or from the answer to what was sent here
    const auto refused = [&](const QString &why, bool stick) {
        const QVariantList ok{button("ok", tr("Close"))};
        if (why == "signature" || why == "kind")
            return make("refused", tr("That is not an update from OV DJ"), stick ? tr("The file on the USB stick was not taken. Nothing was changed.") : tr("The file was not taken. Nothing was changed."), ok, "warn");
        if (why == "damaged")
            return make("refused", tr("The update is damaged"), stick ? tr("Copy it to the USB stick again. Nothing was changed.") : tr("Fetch it again. Nothing was changed."), ok, "warn");
        if (why == "nightly")
            return make("refused", tr("That is a nightly build"), tr("OV DJ Engine takes finished releases only. Nothing was changed."), ok, "warn");
        if (why == "arch")
            return make("refused", tr("That update is for another kind of computer"), nothing, ok, "warn");
        if (why == "same")
            return make("refused", tr("OV DJ Engine has that version already"), nothing, ok, "warn");
        if (why == "older")
            return make("refused", tr("OV DJ Engine has a newer version already"), nothing, ok, "warn");
        if (why == "space")
            return make("refused", tr("There is no room for the update on OV DJ Engine"), tr("Remove songs from it that are not used. Nothing was changed."), ok, "warn");
        if (why == "failed-before")
            return make("refused", tr("That update did not work before"), tr("It is not tried again from the USB stick. Nothing was changed."), ok, "warn");
        return make("refused", tr("The update could not be installed"), tr("OV DJ Engine goes on with %1, as before.").arg(running), ok, "warn");
    };

    if (!m_error.isEmpty()) {
        const QVariantList again = m_error == "file" ? QVariantList{button("ok", tr("Close"))} : QVariantList{button("install", tr("Try again"))};
        const QVariantList buttons = newer().name.isEmpty() ? QVariantList{button("ok", tr("Close"))} : again;
        if (m_error == "room")
            return make("error", tr("There is no room for the update on this computer"), tr("It needs about %1. Nothing was changed.").arg(QLocale().formattedDataSize(newer().size)), buttons, "warn");
        if (m_error == "fetch")
            return make("error", tr("The update could not be fetched"), tr("Is this computer on the internet? Nothing was changed."), buttons, "warn");
        if (m_error == "file")
            return make("error", tr("The file could not be read"), nothing, buttons, "warn");
        if (m_error == "busy")
            return make("error", tr("OV DJ Engine is busy with an update already"), tr("Try again in a while. Nothing was changed."), buttons, "warn");
        if (QStringList{"signature", "kind", "damaged", "nightly", "arch", "same", "older", "space"}.contains(m_error))
            return refused(m_error, false);
        return make("error", tr("The update was not sent"), tr("The connection to OV DJ Engine was lost on the way. Nothing was changed."), buttons, "warn");
    }

    if (here && state == "checking")
        return make("checking", tr("OV DJ Engine is getting an update"), stick ? tr("From the USB stick. The music plays as usual.") : tr("Another device sends it. The music plays as usual."));
    if (here && state == "waiting")
        return make("waiting", stick ? tr("The USB stick has OV DJ %1").arg(version) : tr("%1 is on OV DJ Engine, and waits").arg(version), waits, {button("later", tr("Not now"))});
    if (here && state == "installing")
        return make("restarting", tr("OV DJ Engine is being updated"), tr("It gets %1 ready, and starts again when nothing plays.").arg(version));
    if (here && state == "updated" && !seen)
        return make("updated", tr("OV DJ Engine is updated to %1").arg(version), tr("Songs, shortcuts and settings are as before."), {button("news", tr("What is new")), button("ok", tr("Close"))}, "ok");
    if (here && state == "refused" && !seen)
        return refused(why, stick);
    if (here && state == "back" && !seen) {
        QVariantList buttons{button("ok", tr("Close"))};
        if (!newer().name.isEmpty())
            buttons << button("install", tr("Try again"));
        return make("back", tr("The update to %1 did not work").arg(version), tr("OV DJ Engine is back on %1, as before. Nothing is lost.").arg(running), buttons, "warn");
    }
    const auto ready = [&](const QString &v, const QString &text, const QVariantList &buttons) {
        QVariantMap m = make("ready", tr("OV DJ %1 is ready for OV DJ Engine").arg(v), text, buttons);
        m["version"] = v;
        return m;
    };
    const Release r = newer();
    if (!here && !r.name.isEmpty())
        return fetched(r).isEmpty() ? ready(r.version, tr("Fetch it while this computer is on the internet. It is installed when OV DJ Engine is here."), {button("news", tr("What is new")), button("fetch", tr("Fetch"), true)})
                                    : ready(r.version, tr("It is on this computer. Connect to OV DJ Engine to install it."), {button("news", tr("What is new"))});
    const bool there = here && state == "ready" && number(version) > number(running);
    if (there && (r.name.isEmpty() || number(version) >= number(r.version)))
        return ready(version, tr("It has %1 now. It is installed when the music has stopped, and OV DJ Engine starts again once.").arg(running), {button("install", tr("Install"), true)});
    if (!r.name.isEmpty())
        return ready(r.version, tr("It has %1 now. It takes about 5 minutes, and OV DJ Engine starts again once.").arg(running), {button("news", tr("What is new")), button("install", tr("Install"), true)});

    QString text = tr("It has not been looked for a newer version yet.");
    if (m_work == Looking)
        text = tr("Looking for a newer version …");
    else if (m_offline)
        text = tr("This computer is not on the internet, so it cannot look for a newer version.");
    else if (const QDateTime at = m_kept.value("looked").toDateTime(); at.isValid()) {
        const QString failed = m_kept.value("failed").toString();
        const QString when = at.date() == m_now().date() ? tr("today, %1").arg(at.toString("HH:mm")) : at.toString("yyyy-MM-dd, HH:mm");
        text = !failed.isEmpty() && failed == m_kept.value("version").toString() ? tr("%1 did not work here, so it is not offered again. Looked for %2.").arg(failed, when)
                                                                                 : tr("The newest version. Looked for %1.").arg(when);
    }
    return make("none", tr("OV DJ %1").arg(running), text, {button("file", tr("Choose a file…")), button("look", tr("Look again"))});
}
