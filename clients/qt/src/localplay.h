#pragma once
// The emergency songs (#404): when the box is gone, this computer can play a few songs of its own disk on its own sound card.
// Chosen beforehand in Setup › Sound; without any, nothing is offered. It never starts by itself, and it never stops by itself in the
// middle of a song: a box that is back is only told of.

#include <QElapsedTimer>
#include <QObject>
#include <QTimer>
#include <QUrl>
#include <QVariantList>

class OvcpClient;
class OvcpGame;
class Settings;
typedef struct PsPlayer PsPlayer;

class LocalPlay : public QObject {
    Q_OBJECT
    /// The box has been gone for more than a few seconds, and there are songs to play here.
    Q_PROPERTY(bool offered READ offered NOTIFY changed)
    /// What this computer plays: "", "break" or "goal"; the song's name; whether that is only tried, with the box there; and whether the
    /// box is there again.
    Q_PROPERTY(QString plays READ plays NOTIFY changed)
    Q_PROPERTY(QString song READ song NOTIFY changed)
    Q_PROPERTY(bool trying READ trying NOTIFY changed)
    Q_PROPERTY(bool back READ back NOTIFY changed)
    /// Why nothing is heard.
    Q_PROPERTY(QString error READ error NOTIFY changed)
    /// How long the box has been gone, "0:42"; empty while it is there.
    Q_PROPERTY(QString gone READ gone NOTIFY ticked)
    /// The songs chosen, {name, missing}, and the goal song (no name: none).
    Q_PROPERTY(QVariantList breaks READ breaks NOTIFY changed)
    Q_PROPERTY(QVariantMap goal READ goal NOTIFY changed)

public:
    /// `wait`: how long the box may be gone before this is offered, ms.
    LocalPlay(OvcpClient *client, OvcpGame *game, Settings *settings, QObject *parent = nullptr, int wait = 5000);
    ~LocalPlay() override;

    bool offered() const;
    QString plays() const { return m_plays; }
    QString song() const { return m_song; }
    bool trying() const { return !m_plays.isEmpty() && !m_alone; }
    bool back() const;
    QString error() const { return m_error; }
    QString gone() const;
    QVariantList breaks() const;
    QVariantMap goal() const;

    /// The break songs, one after the other and round again, on from where they were; the goal song, once.
    Q_INVOKABLE void playBreak();
    Q_INVOKABLE void playGoal();
    Q_INVOKABLE void stop();
    /// Setup: more break songs, one away, the goal song (an empty address: none).
    Q_INVOKABLE void addBreaks(const QList<QUrl> &files);
    Q_INVOKABLE void removeBreak(int index);
    Q_INVOKABLE void setGoal(const QUrl &file);

signals:
    void changed();
    void ticked();

private:
    void start(const QString &what, const QString &file);
    void next(int failed);
    bool there(const QString &file);
    void look();
    void end();

    OvcpClient *m_client;
    Settings *m_settings;
    PsPlayer *m_player = nullptr;
    QString m_plays, m_song, m_error;
    int m_next = 0, m_failed = 0;
    int m_wait;
    bool m_stopping = false, m_offered = false;
    bool m_alone = false; // the box was gone at some time while this played
    QElapsedTimer m_since;
    QTimer m_look, m_tick;
};
