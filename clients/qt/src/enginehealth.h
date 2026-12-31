#pragma once
// How OV DJ Engine is (#737), for Setup › OV DJ Engine › Health: the topic HEALTH as graphs and rows with their words. It is asked
// for when the page is opened, and listened to for as long as the app is connected; nothing of it is kept on the disk.

#include <QDateTime>
#include <QHash>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QVariantList>
#include <QVariantMap>

#include <functional>

class OvcpClient;

class EngineHealth : public QObject {
    Q_OBJECT
    /// The page is shown.
    Q_PROPERTY(bool open MEMBER m_open WRITE setOpen NOTIFY changed)
    /// This game, and not the last hour.
    Q_PROPERTY(bool game MEMBER m_game WRITE setGame NOTIFY changed)
    /// There is something to show; else `why` says why not.
    Q_PROPERTY(bool there READ there NOTIFY changed)
    Q_PROPERTY(QString why READ why NOTIFY changed)
    /// The line on top: {is ("ok", "warn", "bad"), title, text}.
    Q_PROPERTY(QVariantMap top READ top NOTIFY changed)
    /// The times under each graph, five of them, and what a graph needs to say when a point was: {from, to} in ms since 1970.
    Q_PROPERTY(QStringList times READ times NOTIFY changed)
    Q_PROPERTY(QVariantMap span READ span NOTIFY changed)
    /// A graph by its name ("temp", "cpu", "press", "site", "dropouts"): {points (null: not known), every, value, unit, low, high,
    /// ticks, limits: [{at, text}], empty (what it says without any)}; empty where the computer cannot say.
    Q_PROPERTY(QVariantMap graphs READ graphs NOTIFY changed)
    /// Rows: {name, points and high (a small graph), or gaps ([[from, to]], parts of the time: a strip), text, value, unit}.
    Q_PROPERTY(QVariantList uses READ uses NOTIFY changed)
    Q_PROPERTY(QVariantMap outputs READ outputs NOTIFY changed)
    Q_PROPERTY(QVariantList devices READ devices NOTIFY changed)
    /// {title, value, rows, note}; empty where there is no Wi-Fi of its own or a venue's.
    Q_PROPERTY(QVariantMap wifi READ wifi NOTIFY changed)

public:
    /// `now`: the time (the tests).
    explicit EngineHealth(OvcpClient *client, std::function<QDateTime()> now = {}, QObject *parent = nullptr);

    void setOpen(bool open);
    void setGame(bool game);
    bool there() const { return m_why.isEmpty() && !m_now.isEmpty(); }
    QString why() const;
    QVariantMap top() const;
    QStringList times() const;
    QVariantMap span() const;
    QVariantMap graphs() const;
    QVariantList uses() const;
    QVariantMap outputs() const;
    QVariantList devices() const;
    QVariantMap wifi() const;
    /// The time of `ms` since 1970, as under a graph.
    Q_INVOKABLE QString clock(double ms) const;

signals:
    void changed();

private:
    void ask();
    void forget();
    void heard(const QJsonObject &body);
    /// The list of `key` for the time that is shown; empty: this computer cannot say.
    QVariantList points(const QString &key) const;
    /// What it was last, null when it is not known now.
    QJsonValue last(const QString &key) const;
    /// How many ms the graphs show.
    double width() const;
    double every() const;
    QString at(double engineMs) const;
    /// The marks of `what` (and of `name`), as parts of the time shown.
    QVariantList gaps(const QString &what, const QString &name = {}) const;
    QJsonObject lastMark(const QString &what) const;

    OvcpClient *m_client;
    std::function<QDateTime()> m_clock;
    bool m_open = false, m_game = false, m_asked = false;
    /// "" or the code that it was refused with.
    QString m_why;
    QJsonObject m_now, m_limits, m_hour, m_long;
    QJsonArray m_marks;
    /// The engine's time of the last point, and ours.
    double m_at = 0, m_ours = 0;
    /// New points since all of it was asked for.
    int m_since = 0;
    /// Each device's delay since it was first heard of here; Engine only says what it is now.
    QHash<QString, QVariantList> m_delays;
};
