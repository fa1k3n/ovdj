#pragma once
// The card of a show is made here (#453): the matches in order, who is in each, and everyone's entrance. A wrestler is a lane with a
// name, a corner (its colour), a sting and a theme; the card says no more than which lanes. What it is comes from OvcpGame, as the
// server has it; every change is one `CARD SET` with all of it, and is shown before the server has answered.

#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QStringList>
#include <QVariantMap>
#include <functional>

class OvcpClient;
class OvcpGame;
class OvcpViews;

class OvcpCard : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString red READ red CONSTANT)
    Q_PROPERTY(QString blue READ blue CONSTANT)

public:
    OvcpCard(OvcpClient *client, OvcpGame *game, OvcpViews *views, QObject *parent = nullptr);

    /// The corners, as the lanes' colours.
    static QString red() { return QStringLiteral("#f08a6a"); }
    static QString blue() { return QStringLiteral("#6fb3f0"); }

    // matches by number, from 1
    Q_INVOKABLE void addMatch();
    Q_INVOKABLE void nameMatch(int n, const QString &name);
    /// To the place `to`; the one that is now stays now.
    Q_INVOKABLE void moveMatch(int n, int to);
    Q_INVOKABLE void removeMatch(int n);
    /// Into a match, last; one past the last is a new one. No change when they are in it.
    Q_INVOKABLE void put(const QString &addr, int n);
    Q_INVOKABLE void takeOut(const QString &addr, int n);
    /// From one match to another.
    Q_INVOKABLE void trade(const QString &addr, int from, int to);
    /// `is`: {name, color, sting, theme, matches: [numbers]}; an empty `addr`: a new one.
    Q_INVOKABLE void save(const QString &addr, const QVariantMap &is);
    /// From the show, with the lane.
    Q_INVOKABLE void removePerson(const QString &addr);
    /// Where a song's start is set: in Media.
    Q_INVOKABLE void openMedia(const QString &clip);

    /// Each command sent, for the tests.
    QStringList sent;

signals:
    void toast(const QString &text);
    void mediaAsked(const QString &clip);

private:
    void send(const QString &cmd, std::function<void(bool)> done = {});
    QJsonArray matches() const;
    /// All of it, with these matches; `now`: the match that is now, 0 for as it was.
    void set(const QJsonArray &matches, int now = 0);
    void into(const QString &addr, const QVariantList &numbers);

    OvcpClient *m_client;
    OvcpGame *m_game;
    OvcpViews *m_views;
};
