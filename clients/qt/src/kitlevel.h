#pragma once
// How loud a box's sound card is (#736), in Setup › Sound: one of four choices, after what it is plugged into (`OUTPUTLEVEL`).

#include <QObject>

class OvcpClient;

class KitLevel : public QObject {
    Q_OBJECT
    /// The engine is a box's, and this device may change it.
    Q_PROPERTY(bool on READ on NOTIFY changed)
    /// "headphones", "mic", "line-10" or "line+4".
    Q_PROPERTY(QString level READ level NOTIFY changed)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)

public:
    explicit KitLevel(OvcpClient *client, QObject *parent = nullptr);

    bool on() const;
    QString level() const;
    bool busy() const { return m_busy; }

    Q_INVOKABLE void set(const QString &level);

signals:
    void changed();
    /// The sound card did not take it: what was chosen is not what is on.
    void failed();
    void toast(const QString &text);

private:
    OvcpClient *m_client;
    bool m_busy = false;
};
