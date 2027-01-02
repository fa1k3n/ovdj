#pragma once
// When the Engine this computer connects to does not answer (#1021): says so after a while, and looks for others that do, to be used in one
// press: the one on this computer, a box by its name (ovdj.local, which the system asks the network for), and those it is paired with.
// What is chosen there is for now only. The one it had is asked for all the time, and is gone back to when it answers: by itself, or, when
// music has been heard on the other one since, when the person says so.

#include <QHash>
#include <QObject>
#include <QStringList>
#include <QTimer>
#include <QVariantList>

#include <functional>

class OvcpClient;

class EngineFinder : public QObject {
    Q_OBJECT
    /// Nothing has answered at the address for a while.
    Q_PROPERTY(bool unreached READ unreached NOTIFY changed)
    /// The address as a person writes it, without the usual port; and that it is this computer's own.
    Q_PROPERTY(QString at READ at NOTIFY changed)
    Q_PROPERTY(bool here READ here NOTIFY changed)
    /// Those that answer meanwhile: {address, name, here}.
    Q_PROPERTY(QVariantList seen READ seen NOTIFY changed)
    /// The one it had, while another is used for now; else empty. And whether it answers again, and waits to be asked for.
    Q_PROPERTY(QString home READ home NOTIFY changed)
    Q_PROPERTY(bool homeAnswers READ homeAnswers NOTIFY changed)

public:
    /// How long it may be silent, how often others are looked for, and how long they have to answer.
    static constexpr int PatienceMs = 10000, EveryMs = 5000, AnswerMs = 3000;
    /// No more than these are offered, in the order of `places` and then the paired ones.
    static constexpr int Most = 3;

    EngineFinder(OvcpClient *client, const QStringList &places, QObject *parent = nullptr, int patience = PatienceMs, int every = EveryMs);
    /// Whether a song, or somebody who speaks, is heard on the Engine used now. OvcpClient::state() does not follow what plays: it is In-game that knows.
    void setSounds(std::function<bool()> sounds) { m_sounds = std::move(sounds); }

    bool unreached() const { return m_unreached; }
    QString at() const;
    bool here() const;
    QVariantList seen() const;
    QString home() const;
    bool homeAnswers() const { return m_homeAnswers; }

    /// Use this one for now.
    Q_INVOKABLE void use(const QString &address);
    Q_INVOKABLE void goHome();
    /// This one is the one from now on.
    Q_INVOKABLE void stay();
    /// Cancel in the PIN's dialog, and in the one about another key. While another is used for now: to the one that is kept. Else `before`, the last to let this computer in, is
    /// gone back to for now only, when it was used for now, and the address kept is as it was. False: this is no matter of ours, and `before` is the address again.
    Q_INVOKABLE bool cancel(const QString &before);
    /// This address was chosen in Setup: there is nothing to go back to.
    void chosen(const QString &address);

signals:
    void changed();
    /// To be kept as the address.
    void kept(const QString &address);
    void toast(const QString &text);

private:
    void forget();
    void judge();
    void listen();
    void look();
    void ask(const QString &address);
    void answered(const QString &address, const QString &key);
    void silent(const QString &address);
    QStringList candidates() const;

    OvcpClient *m_client;
    QStringList m_places;
    std::function<bool()> m_sounds;
    QTimer m_patience, m_look;
    bool m_unreached = false, m_homeAnswers = false, m_used = false, m_told = false; // told: the one used for now has said what plays
    QString m_home;
    QString m_lent, m_kept; // the last one used for now, and the address that was kept meanwhile
    QHash<QString, QString> m_seen; // address → its key, empty in plain text
    QStringList m_asking;
};
