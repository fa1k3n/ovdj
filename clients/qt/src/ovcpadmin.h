#pragma once
// What only an admin screen sees (#232), in Setup › Admin: the list of every song the arena heard, saved for the reports to STIM
// and SAMI (PLAYLOG EXPORT), whether it was changed afterwards (PLAYLOG VERIFY), a private session, and who else is an admin.

#include <QObject>
#include <QVariantList>

#include <functional>

class OvcpClient;
struct OvcpMessage;

class OvcpAdmin : public QObject {
    Q_OBJECT
    /// The server says this computer is an admin.
    Q_PROPERTY(bool on READ on NOTIFY changed)
    /// Nothing that is played is written down, until the next game.
    Q_PROPERTY(bool closed READ closed NOTIFY changed)
    /// The games with songs, newest first: {game, day (yyyy-mm-dd), shown, teams, songs}.
    Q_PROPERTY(QVariantList games READ games NOTIFY changed)
    /// The sponsors that something was played for in what was asked last (sponsorsIn): {name, times, text}.
    Q_PROPERTY(QVariantList sponsors READ sponsors NOTIFY changed)
    /// The paired screens that can be admins: {name, admin, me}.
    Q_PROPERTY(QVariantList screens READ screens NOTIFY changed)
    /// What came of the last save and the last check: {text, more, bad}; empty before.
    Q_PROPERTY(QVariantMap saved READ saved NOTIFY changed)
    Q_PROPERTY(QVariantMap checked READ checked NOTIFY changed)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)

public:
    explicit OvcpAdmin(OvcpClient *client, QObject *parent = nullptr);

    bool on() const;
    bool closed() const;
    QVariantList games() const { return m_games; }
    QVariantList screens() const { return m_screens; }
    QVariantList sponsors() const { return m_sponsors; }
    QVariantMap saved() const { return m_saved; }
    QVariantMap checked() const { return m_checked; }
    bool busy() const { return m_busy > 0; }

    /// Ask for the games and the screens again: the tab is opened.
    Q_INVOKABLE void refresh();
    /// The songs of one game (0: all games) or of the days from..to (yyyy-mm-dd, both included), to a file given as a path or a
    /// file: address. `form`: "CSV" or "TEXT".
    Q_INVOKABLE void save(int game, const QString &from, const QString &to, const QString &form, const QString &file);
    /// Whose songs were played in it (#403), into `sponsors`; the same days as `save`.
    Q_INVOKABLE void sponsorsIn(int game, const QString &from, const QString &to);
    /// The report to one sponsor, or of each of them (empty), as `save`.
    Q_INVOKABLE void saveSponsor(const QString &sponsor, int game, const QString &from, const QString &to, const QString &form, const QString &file);
    /// "Songs played 2026-12-23.csv"
    Q_INVOKABLE static QString fileName(const QString &day, const QString &form);
    /// "Sponsor report The Ice Bakery 2026-12-23.csv"
    Q_INVOKABLE static QString sponsorFile(const QString &sponsor, const QString &day, const QString &form);
    /// A day there is, written yyyy-mm-dd.
    Q_INVOKABLE static bool isDay(const QString &day);
    /// Whether the list was changed; with the check sum at the end of a report, whether that report still holds.
    Q_INVOKABLE void check(const QString &sum);
    Q_INVOKABLE void setClosed(bool on);
    Q_INVOKABLE void setAdmin(const QString &name, bool on);

signals:
    void changed();
    /// Something could not be done, for a toast.
    void refused(const QString &why);

private:
    /// Sends it; `done` gets the reply. Not connected: nothing.
    void ask(const QString &line, std::function<void(const OvcpMessage &)> done);
    void screensAgain();
    void askSponsors();
    /// The answer's text to the file; what came of it is in m_saved. `n`: "3 songs", "3 times". False: nothing was saved.
    bool write(const OvcpMessage &m, const QString &file, const QString &none, const std::function<QString(int)> &n);
    void clear();

    OvcpClient *m_client;
    QVariantList m_games, m_screens, m_sponsors;
    QString m_sponsorsOf; // what they were asked for
    QVariantMap m_saved, m_checked;
    int m_busy = 0;
    bool m_was = false;
};
