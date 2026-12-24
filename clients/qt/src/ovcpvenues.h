#pragma once
// The songs a venue holds, for a DJ who plans at home. On the venue's computer the server's list is saved to a file, such as
// on a USB stick (#177); it has only what the song files say, nothing of Spotify's (MEDIA EXPORT). At home such lists are read,
// one a venue, and a song is found on Spotify when the DJ asks, and confirmed (#178, VENUE, STREAMING FIND and MATCH).

#include <QDateTime>
#include <QObject>
#include <QSettings>
#include <QTimer>
#include <QVariantList>

class OvcpClient;

class OvcpVenues : public QObject {
    Q_OBJECT
    /// The venue's name, as typed the last time (key `venue/name`).
    Q_PROPERTY(QString venue READ venue NOTIFY venueChanged)
    /// The USB sticks plugged in: {name, path}. Looked for only while `looking`.
    Q_PROPERTY(QVariantList sticks READ sticks NOTIFY sticksChanged)
    /// The venues' lists on the sticks: {name, path, stick}.
    Q_PROPERTY(QVariantList files READ files NOTIFY sticksChanged)
    /// The game types on the sticks (#179): {name, path, stick, venue, songs}.
    Q_PROPERTY(QVariantList plans READ plans NOTIFY sticksChanged)
    /// The venues whose lists were read: {venue, songs, using, age, old}, and the one planned for (empty: none).
    Q_PROPERTY(QVariantList lists READ lists NOTIFY listsChanged)
    Q_PROPERTY(QVariantMap planned READ planned NOTIFY listsChanged)
    /// What Spotify may have for the song asked about last: {clip, state: "", "asking", "found" or "failed", text,
    /// tracks: [{clip, title, artist, length, by, longer}]}, times in seconds.
    Q_PROPERTY(QVariantMap search READ search NOTIFY searchChanged)
    Q_PROPERTY(bool looking READ looking WRITE setLooking NOTIFY lookingChanged)

public:
    explicit OvcpVenues(OvcpClient *client, QObject *parent = nullptr);

    QString venue() const { return m_venue; }
    QVariantList sticks() const { return m_sticks; }
    bool looking() const { return m_look.isActive(); }
    void setLooking(bool on);
    /// The file's name for a venue today: "Rink songs 2026-12-22.json".
    Q_INVOKABLE static QString fileName(const QString &venue);
    /// Save the songs of the server's computer to a folder (under fileName) or a file, given as a path or a file: address.
    Q_INVOKABLE void save(const QString &venue, const QString &to);

    QVariantList files() const { return m_files; }
    QVariantList plans() const { return m_plans; }
    QVariantList lists() const { return m_lists; }
    QVariantMap planned() const { return m_planned; }
    QVariantMap search() const { return m_search; }
    /// Read a venue's list from a file: a path or a file: address.
    Q_INVOKABLE void read(const QString &from);
    /// Plan for a venue; empty: for none.
    Q_INVOKABLE void use(const QString &venue);
    Q_INVOKABLE void remove(const QString &venue);
    /// Ask Spotify which track a song is; the answer comes in `search`.
    Q_INVOKABLE void find(const QString &clip);
    /// The DJ says: it is this track; empty: none.
    Q_INVOKABLE void match(const QString &clip, const QString &track);
    /// The DJ says a song marked "check the points" is right as it is (#179).
    Q_INVOKABLE void checked(const QString &clip);
    /// "made today", "made 3 days ago"
    static QString age(qint64 made, const QDateTime &now);

signals:
    void listsChanged();
    void searchChanged();
    void venueChanged();
    void sticksChanged();
    void lookingChanged();
    void toast(const QString &text);
    /// Saved: the file, and how many songs it has.
    void saved(const QString &path, int songs);

private:
    void look();
    void takeLists();
    void ask(const QString &cmd, const QString &failed);
    OvcpClient *m_client;
    QSettings m_store;
    QString m_venue;
    QVariantList m_sticks, m_files, m_plans, m_lists;
    int m_lookers = 0; // the views that want the sticks; one opens before the other closes
    QVariantMap m_planned, m_search;
    QTimer m_look;
};
