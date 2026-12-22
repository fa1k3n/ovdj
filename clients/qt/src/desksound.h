#pragma once
// The headphones on this computer (#90): OV DJ mixes them and sends them over the network, and the Rust library in sound/ plays
// them on an output here. On when the operator wants it (Setup › Sound), OV DJ sends it, and this computer may do everything.

#include <QObject>
#include <QTimer>
#include <QVariantList>

class RcpClient;
class RcpGame;
class Settings;
typedef struct PsListen PsListen;

class DeskSound : public QObject {
    Q_OBJECT
    /// The server sends sound to desks, and has a headphones channel.
    Q_PROPERTY(bool offered READ offered NOTIFY changed)
    /// "off", "connecting", "on" or "refused", and what is wrong in words.
    Q_PROPERTY(QString state READ state NOTIFY changed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
    /// How loud what came in the last moment was, 0 to 1.
    Q_PROPERTY(double level READ level NOTIFY levelChanged)
    /// This computer's outputs, {id, name}, the system's default first (id ""); looked up by lookUp().
    Q_PROPERTY(QVariantList outputs READ outputs NOTIFY outputsChanged)

public:
    DeskSound(RcpClient *client, RcpGame *game, Settings *settings, QObject *parent = nullptr);
    ~DeskSound() override;

    bool offered() const;
    QString state() const { return m_state; }
    QString error() const { return m_error; }
    double level() const { return m_level; }
    QVariantList outputs() const { return m_outputs; }
    /// Asks the system for its outputs, beside everything else.
    Q_INVOKABLE void lookUp();

signals:
    void changed();
    void levelChanged();
    void outputsChanged();

private:
    void follow();
    void look();
    void stop();

    RcpClient *m_client;
    RcpGame *m_game;
    Settings *m_settings;
    PsListen *m_listen = nullptr;
    QString m_what; // where from and where to, of m_listen
    QString m_state = "off", m_error;
    double m_level = 0;
    bool m_offered = false;
    QVariantList m_outputs;
    QTimer m_timer;
};
