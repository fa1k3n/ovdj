#include "localplay.h"
#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovdj_desktop_sound.h"
#include "settings.h"

#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>

static QVariantMap about(const QString &file) {
    if (file.isEmpty())
        return {{"name", ""}, {"missing", false}};
    const QFileInfo f(file);
    return {{"name", f.completeBaseName()}, {"missing", !f.isFile()}};
}

LocalPlay::LocalPlay(OvcpClient *client, OvcpGame *game, Settings *settings, QObject *parent, int wait)
    : QObject(parent), m_client(client), m_settings(settings), m_wait(wait) {
    m_look.setInterval(100);
    connect(&m_look, &QTimer::timeout, this, &LocalPlay::look);
    m_tick.setInterval(qMin(1000, wait));
    connect(&m_tick, &QTimer::timeout, this, [this] {
        emit ticked();
        if (offered() != m_offered) {
            m_offered = offered();
            emit changed();
        }
    });
    const auto follow = [this] {
        if (m_client->connected()) {
            m_since.invalidate();
            m_tick.stop();
        } else if (!m_since.isValid()) {
            m_since.start();
            m_alone = true;
            m_tick.start();
        }
        m_offered = offered();
        emit ticked();
        emit changed();
    };
    connect(client, &OvcpClient::connectedChanged, this, follow);
    connect(settings, &Settings::localChanged, this, &LocalPlay::changed);
    // Stop music, from whatever has that button or key, is all the music
    connect(game, &OvcpGame::stopPressed, this, &LocalPlay::stop);
    follow();
}

LocalPlay::~LocalPlay() { ps_play_end(m_player); }

bool LocalPlay::offered() const {
    return m_since.isValid() && m_since.elapsed() >= m_wait && (!m_settings->localBreaks().isEmpty() || !m_settings->localGoal().isEmpty());
}

bool LocalPlay::back() const { return !m_plays.isEmpty() && m_alone && m_client->connected(); }

QString LocalPlay::gone() const {
    if (!m_since.isValid())
        return {};
    const qint64 s = m_since.elapsed() / 1000;
    return QString("%1:%2").arg(s / 60).arg(s % 60, 2, 10, QChar('0'));
}

QVariantList LocalPlay::breaks() const {
    QVariantList all;
    for (const QString &f : m_settings->localBreaks())
        all << about(f);
    return all;
}

QVariantMap LocalPlay::goal() const { return about(m_settings->localGoal()); }

void LocalPlay::start(const QString &what, const QString &file) {
    ps_play_end(m_player);
    m_player = ps_play(file.toUtf8(), m_settings->localOutput().toUtf8());
    if (m_plays.isEmpty())
        m_alone = !m_client->connected();
    m_plays = what;
    m_song = about(file).value("name").toString();
    m_stopping = false;
    m_look.start();
    emit changed();
}

/// The next break song; `failed`: how many in a row could not be played.
void LocalPlay::next(int failed) {
    const QStringList all = m_settings->localBreaks();
    for (; failed < all.size(); failed++) {
        const int i = m_next % all.size();
        m_next = i + 1;
        if (!there(all.at(i)))
            continue;
        m_failed = failed;
        return start("break", all.at(i));
    }
    end();
}

/// Whether a song is there; if not, that is said.
bool LocalPlay::there(const QString &file) {
    const QVariantMap f = about(file);
    if (!f.value("missing").toBool())
        return true;
    m_error = tr("%1 is not on this computer any more").arg(f.value("name").toString());
    return false;
}

void LocalPlay::playBreak() {
    m_error.clear();
    if (!m_settings->localBreaks().isEmpty())
        next(0);
}

void LocalPlay::playGoal() {
    m_error.clear();
    if (const QString f = m_settings->localGoal(); !f.isEmpty() && there(f))
        start("goal", f);
    else
        emit changed();
}

void LocalPlay::stop() {
    if (!m_player)
        return;
    m_stopping = true;
    ps_play_fade(m_player);
}

void LocalPlay::end() {
    ps_play_end(std::exchange(m_player, nullptr));
    m_look.stop();
    m_plays.clear();
    m_song.clear();
    emit changed();
}

void LocalPlay::look() {
    char *text = ps_play_status(m_player);
    const QJsonObject o = QJsonDocument::fromJson(text).object();
    ps_text_free(text);
    if (!o.value("over").toBool())
        return;
    const QString error = o.value("error").toString();
    if (!error.isEmpty())
        m_error = tr("%1 could not be played: %2").arg(m_song, error);
    if (m_plays == "break" && !m_stopping)
        return next(error.isEmpty() ? 0 : m_failed + 1);
    end();
}

void LocalPlay::addBreaks(const QList<QUrl> &files) {
    QStringList all = m_settings->localBreaks();
    for (const QUrl &u : files)
        if (const QString f = u.toLocalFile(); !f.isEmpty() && !all.contains(f))
            all << f;
    m_settings->setLocalBreaks(all);
}

void LocalPlay::removeBreak(int index) {
    QStringList all = m_settings->localBreaks();
    if (index < 0 || index >= all.size())
        return;
    all.removeAt(index);
    m_settings->setLocalBreaks(all);
}

void LocalPlay::setGoal(const QUrl &file) { m_settings->setLocalGoal(file.toLocalFile()); }
