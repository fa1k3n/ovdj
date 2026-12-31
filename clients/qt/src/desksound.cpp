#include "desksound.h"
#include "ovdj_desktop_sound.h"
#include "ovcplink.h"
#include "ovcpgame.h"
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

DeskSound::DeskSound(OvcpLink *link, OvcpGame *game, Settings *settings, QObject *parent)
    : QObject(parent), m_link(link), m_game(game), m_settings(settings), m_outputs{QVariantMap{{"id", ""}}} {
    m_microphones = m_outputs;
    m_game->setTalker(this);
    connect(link, &OvcpLink::accessChanged, this, &DeskSound::follow);
    connect(link, &OvcpLink::connectedChanged, this, &DeskSound::follow);
    connect(game, &OvcpGame::changed, this, &DeskSound::follow);
    connect(settings, &Settings::listenChanged, this, &DeskSound::follow);
    m_timer.setInterval(100);
    connect(&m_timer, &QTimer::timeout, this, &DeskSound::look);
    connect(link, &OvcpLink::accessChanged, this, &DeskSound::followVoice);
    connect(link, &OvcpLink::connectedChanged, this, &DeskSound::followVoice);
    connect(settings, &Settings::micChanged, this, &DeskSound::followVoice);
    m_voiceTimer.setInterval(50);
    connect(&m_voiceTimer, &QTimer::timeout, this, &DeskSound::lookVoice);
    follow();
    followVoice();
}

QVariantList DeskSound::named(QVariantList all) {
    all[0] = QVariantMap{{"id", ""}, {"name", tr("This computer's own choice")}};
    return all;
}

DeskSound::~DeskSound() {
    m_game->setTalker(nullptr);
    ps_voice_stop(m_voice);
    ps_listen_stop(m_listen);
}

bool DeskSound::offered() const { return m_link->soundPort() && !m_game->deskOutput().isEmpty(); }

QString DeskSound::hears() const { return m_game->deskOutput(); }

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
    const bool on = offered() && m_settings->listenHere() && m_link->access() == "full";
    const QString what = on ? QString("%1\n%2\n%3\n%4").arg(m_link->host()).arg(m_link->soundPort()).arg(m_link->token() + m_link->key(), m_settings->listenOutput()) : QString();
    if (what != m_what) {
        stop();
        if (on) {
            m_listen = ps_listen(m_link->host().toUtf8(), m_link->soundPort(), m_link->token().toUtf8(), m_link->key().toUtf8(), m_settings->listenOutput().toUtf8());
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
        const QVariantList outputs = taken(ps_outputs()).array().toVariantList(), inputs = taken(ps_inputs()).array().toVariantList();
        QMetaObject::invokeMethod(qApp, [self, outputs, inputs] {
            if (!self)
                return;
            using Chosen = QList<std::pair<QString, QString>>;
            const auto all = [&](const QVariantList &found, const Chosen &chosen) {
                QVariantList all{self->m_outputs.first()};
                all += found;
                // one chosen, unplugged now: still there to see
                for (const auto &[id, name] : chosen)
                    if (std::none_of(all.cbegin(), all.cend(), [&](const QVariant &v) { return v.toMap().value("id").toString() == id; }))
                        all << QVariantMap{{"id", id}, {"name", tr("%1 (not there now)").arg(name)}};
                return all;
            };
            const Settings *s = self->m_settings;
            const QVariantList out = all(outputs, {{s->listenOutput(), s->listenOutputName()}, {s->localOutput(), s->localOutputName()}}), in = all(inputs, {{s->micInput(), s->micInputName()}});
            if (out != self->m_outputs || in != self->m_microphones) {
                self->m_outputs = out;
                self->m_microphones = in;
                emit self->outputsChanged();
            }
        });
    });
}

bool DeskSound::ready() const { return m_voiceState == "ready" || m_voiceState == "talking"; }

/// Starts, stops or changes the voice's connection, as things are now. The microphone itself is opened only when it is held.
void DeskSound::followVoice() {
    const bool offered = m_link->soundPort(), on = offered && m_settings->micOn() && m_link->access() == "full";
    const QString what = on ? QString("%1\n%2\n%3\n%4").arg(m_link->host()).arg(m_link->soundPort()).arg(m_link->token() + m_link->key(), m_settings->micInput()) : QString();
    if (what != m_voiceWhat) {
        ps_voice_stop(std::exchange(m_voice, nullptr));
        m_voiceTimer.stop();
        m_voiceWhat = what;
        m_voiceState = on ? "connecting" : "off";
        m_voiceError.clear();
        m_voiceDelay = 0;
        m_micLevel = -100;
        m_micOpen = false;
        if (m_held && m_link->connected())
            fallBack(true);
        if (on) {
            m_voice = ps_voice(m_link->host().toUtf8(), m_link->soundPort(), m_link->token().toUtf8(), m_link->key().toUtf8(), m_link->name().toUtf8(), m_settings->micInput().toUtf8());
            m_voiceTimer.start();
        }
        emit micLevelChanged();
    } else if (offered == m_voiceOffered) {
        ps_voice_set(m_voice, m_settings->micGain(), m_settings->micGate());
        return;
    }
    ps_voice_set(m_voice, m_settings->micGain(), m_settings->micGate());
    m_voiceOffered = offered;
    emit changed();
    m_game->talkChanged();
}

void DeskSound::lookVoice() {
    const QJsonObject o = taken(ps_voice_status(m_voice)).object();
    const double level = o.value("level").toDouble(-100);
    const bool open = o.value("open").toBool();
    if (qAbs(level - m_micLevel) > 0.5 || open != m_micOpen) {
        m_micLevel = level;
        m_micOpen = open;
        emit micLevelChanged();
    }
    const QString state = o.value("state").toString(), error = o.value("error").toString();
    const int delay = o.value("delay").toInt();
    if (state == m_voiceState && error == m_voiceError && delay == m_voiceDelay)
        return;
    const bool news = state != m_voiceState;
    m_voiceState = state;
    m_voiceError = error;
    m_voiceDelay = delay;
    if (news && m_held && (state == "busy" || state == "failed" || state == "refused" || state == "connecting")) {
        const QString by = o.value("by").toString();
        if (state == "busy" && !by.isEmpty())
            emit m_game->toast(tr("%1 is talking: wait until they are done").arg(by));
        else {
            emit m_game->toast(tr("The arena does not hear you: %1").arg(error.isEmpty() ? tr("the connection was lost") : error));
            fallBack(true);
        }
    }
    if (news)
        m_game->talkChanged();
    emit changed();
}

void DeskSound::tryMic(bool on) { ps_voice_try(m_voice, on); }

void DeskSound::hold(bool down) {
    m_held = down;
    ps_voice_hold(m_voice, down, m_game->duck() / 100.0, unsigned(qMax(0, m_settings->micChannel())));
    if (!down)
        fallBack(false);
}

void DeskSound::fallBack(bool on) {
    if (on == m_fellBack)
        return;
    m_fellBack = on;
    m_game->duckHeld(on);
}
