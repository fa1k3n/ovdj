#pragma once
// The microphone of this computer to the arena (#158), while Announce is held; and the headphones on this computer (#90): OV DJ mixes them and sends them over the network, and the Rust library in sound/ plays
// them on an output here. On when the operator wants it (Setup › Sound), OV DJ sends it, and this computer may do everything.

#include <QObject>
#include <QTimer>
#include <QVariantList>

#include "ovcpgame.h"

class OvcpClient;
class Settings;
typedef struct PsListen PsListen;
typedef struct PsVoice PsVoice;

class DeskSound : public QObject, public OvcpGame::Talker {
    Q_OBJECT
    /// The server sends sound to desks: its headphones, or a channel of the arena.
    Q_PROPERTY(bool offered READ offered NOTIFY changed)
    /// What it sends: "PFL", the headphones, or the number of an arena channel.
    Q_PROPERTY(QString hears READ hears NOTIFY changed)
    /// "off", "connecting", "on" or "refused", and what is wrong in words.
    Q_PROPERTY(QString state READ state NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    /// How loud what came in the last moment was, 0 to 1.
    Q_PROPERTY(double level READ level NOTIFY levelChanged)
    /// This computer's outputs, {id, name}, the system's default first (id ""); looked up by lookUp().
    Q_PROPERTY(QVariantList outputs READ outputs NOTIFY outputsChanged)
    /// The server takes a voice.
    Q_PROPERTY(bool voiceOffered READ voiceOffered NOTIFY changed)
    /// "off", "connecting", "ready", "talking", "busy", "failed" or "refused"; what is wrong; how late it is heard, ms (0: not known).
    Q_PROPERTY(QString voiceState READ voiceState NOTIFY changed)
    Q_PROPERTY(QString voiceError READ voiceError NOTIFY changed)
    Q_PROPERTY(int voiceDelay READ voiceDelay NOTIFY changed)
    /// The microphone, dB, and whether that is loud enough to be sent.
    Q_PROPERTY(double micLevel READ micLevel NOTIFY micLevelChanged)
    Q_PROPERTY(bool micOpen READ micOpen NOTIFY micLevelChanged)
    Q_PROPERTY(QVariantList microphones READ microphones NOTIFY outputsChanged)

public:
    DeskSound(OvcpClient *client, OvcpGame *game, Settings *settings, QObject *parent = nullptr);
    ~DeskSound() override;

    bool offered() const;
    QString hears() const;
    QString state() const { return m_state; }
    QString error() const { return m_error; }
    double level() const { return m_level; }
    QVariantList outputs() const { return named(m_outputs); }
    /// Asks the system for its outputs, beside everything else.
    Q_INVOKABLE void lookUp();

    bool voiceOffered() const { return m_voiceOffered; }
    QString voiceState() const { return m_voiceState; }
    QString voiceError() const { return m_voiceError; }
    int voiceDelay() const { return m_voiceDelay; }
    double micLevel() const { return m_micLevel; }
    bool micOpen() const { return m_micOpen; }
    QVariantList microphones() const { return named(m_microphones); }
    /// The microphone is tried in Setup: its level shows, and nothing is sent.
    Q_INVOKABLE void tryMic(bool on);
    bool ready() const override;
    void hold(bool down) override;

signals:
    void changed();
    void levelChanged();
    void outputsChanged();
    void micLevelChanged();

private:
    void follow();
    void look();
    void stop();
    void followVoice();
    void lookVoice();
    /// The music is lowered as without a microphone, for as long as Announce is held.
    void fallBack(bool on);

    PsVoice *m_voice = nullptr;
    QString m_voiceWhat, m_voiceState = "off", m_voiceError;
    int m_voiceDelay = 0;
    double m_micLevel = -100;
    bool m_voiceOffered = false, m_micOpen = false, m_held = false, m_fellBack = false;
    /// The first is the computer's own choice, called so in the language of now.
    static QVariantList named(QVariantList all);
    QVariantList m_microphones;
    QTimer m_voiceTimer;

    OvcpClient *m_client;
    OvcpGame *m_game;
    Settings *m_settings;
    PsListen *m_listen = nullptr;
    QString m_what; // where from and where to, of m_listen
    QString m_state = "off", m_error;
    double m_level = 0;
    bool m_offered = false;
    QVariantList m_outputs;
    QTimer m_timer;
};
