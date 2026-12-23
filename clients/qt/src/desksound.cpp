#include "desksound.h"
#include "puckspin_sound.h"
#include "rcpclient.h"
#include "rcpgame.h"
#include "settings.h"

#include <QCoreApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPointer>
#include <QThreadPool>

/// A text of the library, freed.
static QJsonDocument taken(char *text) {
    const QJsonDocument d = QJsonDocument::fromJson(text);
    ps_text_free(text);
    return d;
}

DeskSound::DeskSound(RcpClient *client, RcpGame *game, Settings *settings, QObject *parent)
    : QObject(parent), m_client(client), m_game(game), m_settings(settings), m_outputs{QVariantMap{{"id", ""}, {"name", "This computer's own choice"}}} {
    connect(client, &RcpClient::accessChanged, this, &DeskSound::follow);
    connect(client, &RcpClient::connectedChanged, this, &DeskSound::follow);
    connect(game, &RcpGame::changed, this, &DeskSound::follow);
    connect(settings, &Settings::listenChanged, this, &DeskSound::follow);
    m_timer.setInterval(100);
    connect(&m_timer, &QTimer::timeout, this, &DeskSound::look);
    follow();
}

DeskSound::~DeskSound() { ps_listen_stop(m_listen); }

bool DeskSound::offered() const { return m_client->soundPort() && !m_game->headphones().isEmpty(); }

void DeskSound::stop() {
    ps_listen_stop(std::exchange(m_listen, nullptr));
    m_timer.stop();
    m_what.clear();
    m_state = "off";
    m_error.clear();
    if (std::exchange(m_level, 0) != 0)
        emit levelChanged();
}

/// Starts, stops or changes what is listened to, as things are now.
void DeskSound::follow() {
    const bool on = offered() && m_settings->listenHere() && m_client->access() == "full";
    const QString what = on ? QString("%1\n%2\n%3\n%4").arg(m_client->host()).arg(m_client->soundPort()).arg(m_client->token(), m_settings->listenOutput()) : QString();
    if (what != m_what) {
        stop();
        if (on) {
            m_listen = ps_listen(m_client->host().toUtf8(), m_client->soundPort(), m_client->token().toUtf8(), m_settings->listenOutput().toUtf8());
            m_what = what;
            m_state = "connecting";
            m_timer.start();
        }
    } else if (m_offered == offered()) {
        return;
    }
    m_offered = offered();
    emit changed();
}

void DeskSound::look() {
    const QJsonObject o = taken(ps_listen_status(m_listen)).object();
    const double level = o.value("level").toDouble();
    if (qAbs(level - m_level) > 0.001) {
        m_level = level;
        emit levelChanged();
    }
    const QString state = o.value("state").toString(), error = o.value("error").toString();
    if (state != m_state || error != m_error) {
        m_state = state;
        m_error = error;
        emit changed();
    }
}

void DeskSound::lookUp() {
    QThreadPool::globalInstance()->start([self = QPointer(this)] {
        const QVariantList found = taken(ps_outputs()).array().toVariantList();
        QMetaObject::invokeMethod(qApp, [self, found] {
            if (!self)
                return;
            QVariantList all{self->m_outputs.first()};
            all += found;
            // the one chosen, unplugged now: still there to see
            const QString chosen = self->m_settings->listenOutput();
            if (std::none_of(all.cbegin(), all.cend(), [&](const QVariant &v) { return v.toMap().value("id").toString() == chosen; }))
                all << QVariantMap{{"id", chosen}, {"name", self->m_settings->listenOutputName() + " (not there now)"}};
            if (all != self->m_outputs) {
                self->m_outputs = all;
                emit self->outputsChanged();
            }
        });
    });
}
