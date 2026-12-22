#pragma once
// The songs a venue holds, for a DJ who plans at home (#177): on the venue's computer the server's list is saved to a file, such as
// on a USB stick. The file has only what the song files say, nothing of Spotify's (MEDIA EXPORT).

#include <QObject>
#include <QSettings>
#include <QTimer>
#include <QVariantList>

class RcpClient;

class RcpVenues : public QObject {
    Q_OBJECT
    /// The venue's name, as typed the last time (key `venue/name`).
    Q_PROPERTY(QString venue READ venue NOTIFY venueChanged)
    /// The USB sticks plugged in: {name, path}. Looked for only while `looking`.
    Q_PROPERTY(QVariantList sticks READ sticks NOTIFY sticksChanged)
    Q_PROPERTY(bool looking READ looking WRITE setLooking NOTIFY lookingChanged)

public:
    explicit RcpVenues(RcpClient *client, QObject *parent = nullptr);

    QString venue() const { return m_venue; }
    QVariantList sticks() const { return m_sticks; }
    bool looking() const { return m_look.isActive(); }
    void setLooking(bool on);
    /// The file's name for a venue today: "Rink songs 2026-12-22.json".
    Q_INVOKABLE static QString fileName(const QString &venue);
    /// Save the songs of the server's computer to a folder (under fileName) or a file, given as a path or a file: address.
    Q_INVOKABLE void save(const QString &venue, const QString &to);

signals:
    void venueChanged();
    void sticksChanged();
    void lookingChanged();
    void toast(const QString &text);
    /// Saved: the file, and how many songs it has.
    void saved(const QString &path, int songs);

private:
    void look();
    RcpClient *m_client;
    QSettings m_store;
    QString m_venue;
    QVariantList m_sticks;
    QTimer m_look;
};
