#pragma once
// The check before a game (#401): "am I ready?". The engine's own checks come from CHECK; the Stream Deck, the controllers and the
// microphone belong to this desk and are added here. It only looks: nothing on it changes anything, but a test sound that is pressed.

#include <QElapsedTimer>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QTimer>
#include <QSet>
#include <QVariantList>

#include <functional>

class OvcpClient;
struct OvcpMessage;

class GameCheck : public QObject {
    Q_OBJECT
    /// There is an answer to show: false before the first, and from an engine that has no CHECK.
    Q_PROPERTY(bool known READ known NOTIFY changed)
    /// The worst of them: "ok", "warn", "bad", or "wait" while something is not known yet.
    Q_PROPERTY(QString is READ is NOTIFY changed)
    /// "3 things to look at", what they mean for the game, and the same in a few words for In-game.
    Q_PROPERTY(QString title READ title NOTIFY changed)
    Q_PROPERTY(QString note READ note NOTIFY changed)
    Q_PROPERTY(QString brief READ brief NOTIFY changed)
    /// What to look at, the worst first, and the rest: [{id, name, is, says}].
    Q_PROPERTY(QVariantList trouble READ trouble NOTIFY changed)
    Q_PROPERTY(QVariantList fine READ fine NOTIFY changed)
    /// The songs that are not found: [{lane, title, artist, where, why, silent}].
    Q_PROPERTY(QVariantList missing READ missing NOTIFY changed)
    /// The arena's outputs and the headphones': [{key, name, bus, is, says, can}].
    Q_PROPERTY(QVariantList arena READ arena NOTIFY changed)
    Q_PROPERTY(QVariantList headphones READ headphones NOTIFY changed)
    /// The output that sounds now (its key), after a press.
    Q_PROPERTY(QString testing READ testing NOTIFY testingChanged)
    /// The card on In-game was closed (#823): until another game or session, or something new to look at.
    Q_PROPERTY(bool closed READ closed NOTIFY changed)
    /// The game goes on: its clock was seen to move. One left standing yesterday does not count.
    Q_PROPERTY(bool playing READ playing NOTIFY changed)
    /// Somebody looks at it: it follows what changes.
    Q_PROPERTY(bool watched READ watched WRITE setWatched NOTIFY watchedChanged)
    /// The game page shows the score: the check is for a game (#920).
    Q_PROPERTY(bool game READ game NOTIFY changed)
    /// What is open over the page: "", "songs" or "sound".
    Q_PROPERTY(QString open MEMBER m_open NOTIFY openChanged)

public:
    /// What only this desk knows: Controls::list, and the microphone if Announce uses it (else an empty state).
    struct Desk {
        QVariantList controls;
        QString mic, micError;
        QString site; // the name of the site that the game is on
        bool sleeps = false; // the system does not let the app keep it awake (#767)
    };
    /// How long what changes is gathered before it asks again, and how long a test sound is.
    static constexpr int SoonMs = 500, ToneMs = 1500;

    explicit GameCheck(OvcpClient *client, QObject *parent = nullptr);
    /// Is it a game, or a party where In-game shows no score (#920)? The words say so.
    void setGame(bool on);
    bool game() const { return m_game; }
    void setDesk(std::function<Desk()> desk);

    bool known() const { return m_known; }
    QString is() const { return m_is; }
    QString title() const;
    QString note() const;
    QString brief() const;
    QVariantList trouble() const { return m_trouble; }
    QVariantList fine() const { return m_fine; }
    QVariantList missing() const;
    QVariantList arena() const { return outputs(false); }
    QVariantList headphones() const { return outputs(true); }
    QString testing() const { return m_testing; }
    bool closed() const { return m_closed; }
    bool playing() const { return m_playing; }
    bool watched() const { return m_watched; }
    void setWatched(bool on);

    /// Asks the engine again, now.
    Q_INVOKABLE void again();
    /// Closes the card on In-game.
    Q_INVOKABLE void close();
    /// A short tone on this output (a key of `arena` or `headphones`).
    Q_INVOKABLE void test(const QString &key);

public slots:
    /// The desk's part is another, or the language.
    void retell();

signals:
    void changed();
    void testingChanged();
    void watchedChanged();
    void openChanged();
    void toast(const QString &text);

private:
    void soon();
    void follow(bool first);
    void reopen();
    QSet<QString> troubles() const;
    void answered(const OvcpMessage &m);
    QVariantList deskRows() const;
    QVariantList outputs(bool headphones) const;
    QJsonObject line(const QString &check) const;

    OvcpClient *m_client;
    bool m_game = true;
    std::function<Desk()> m_desk;
    QTimer m_soon, m_tone;
    QJsonArray m_checks;
    QString m_at; // hh:mm of the last answer
    QVariantList m_trouble, m_fine;
    QString m_is = "wait", m_testing, m_open;
    QString m_clock; // the game's, as it was last
    bool m_known = false, m_watched = false, m_playing = false, m_closed = false;
    QSet<QString> m_seen; // what there was to look at when it was closed, and still is
};
