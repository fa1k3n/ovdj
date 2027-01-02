#pragma once
// The Automation view (#335): the scripts of the engine that run by themselves, each with its settings, on or off. The engine has
// them and runs them; here they are listed, set up and made, and what they did is shown. (automation.h is the tests' port.)

#include <QElapsedTimer>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QSet>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>

class OvcpClient;
struct OvcpMessage;

class OvcpAutomation : public QObject {
    Q_OBJECT
    /// The engine has an automation: one from before #335 has not.
    Q_PROPERTY(bool known READ known NOTIFY changed)
    /// `runs`: a shortcut can run it (#351).
    /// {id, title, on, runs, says (what it does, in one line), error, fired ("19:42")}.
    Q_PROPERTY(QVariantList instances READ instances NOTIFY changed)
    /// {id, title, about, shipped, error}, the venue's own first: the list is long (#414).
    Q_PROPERTY(QVariantList scripts READ scripts NOTIFY changed)
    /// What else they did, the latest first: {time, title, text, bad}.
    Q_PROPERTY(QVariantList log READ log NOTIFY changed)
    /// The one whose settings are shown, or the new one being filled in (id 0); empty: none. {id, whose (for
    /// type(), set() and rename(): a value typed for it goes to it, also when another has been chosen since, #883), script, title, own (its own name),
    /// on, error, ready (nothing is missing), fields: [{key, type, label, value, text, given, optional, side, of: [{value, label}], but}]}.
    Q_PROPERTY(QVariantMap chosen READ chosen NOTIFY changed)
    /// The script that is read: {id, file, shipped, text}; empty: none.
    Q_PROPERTY(QVariantMap reading READ reading NOTIFY changed)
    /// What the scripts tell now (#414), the soonest over first: {id, text, time ("4:12", empty for words alone), soon (less than
    /// 10 s), deck (on the Stream Deck too)}. Those closed on this computer are left out.
    Q_PROPERTY(QVariantList alerts READ alerts NOTIFY counted)
    /// The alerts there have been, the latest first: {time, title, text}.
    Q_PROPERTY(QVariantList alerted READ alerted NOTIFY changed)
    /// The folder of the venue's own scripts, on the computer that runs the engine: they are changed only there (#339).
    Q_PROPERTY(QString folder READ folder NOTIFY changed)

public:
    explicit OvcpAutomation(OvcpClient *client, QObject *parent = nullptr);

    bool known() const { return m_known; }
    QVariantList instances() const;
    QVariantList scripts() const;
    QVariantList log() const;
    QVariantMap chosen() const;
    QVariantMap reading() const { return m_reading; }
    QString folder() const { return m_folder; }
    QVariantList alerts() const;
    QVariantList alerted() const;
    /// The one for the Stream Deck's alert key; empty: none.
    QVariantMap deckAlert() const;
    /// This computer shows it no more; the other screens go on.
    Q_INVOKABLE void closeAlert(const QString &id);

    Q_INVOKABLE void choose(int id);
    /// The one that is this lane's hand-over, in its view (#330).
    Q_INVOKABLE void openLane(const QString &addr);
    /// A new one of this script, to be filled in; add() makes it.
    Q_INVOKABLE void begin(const QString &script);
    Q_INVOKABLE void add();
    /// Nothing is chosen, begun or read.
    Q_INVOKABLE void drop();
    /// A setting of the chosen one, or of `whose`, at once; null: as the script has it. One that is gone by then gets nothing.
    Q_INVOKABLE void set(const QString &key, const QVariant &value, const QString &whose = {});
    /// What was typed for a number; what is no number is left out.
    Q_INVOKABLE void type(const QString &key, const QString &text, const QString &whose = {});
    /// A player's song in a list of players (#402): that number's, in the place of the one it had. No name: those are never saved.
    Q_INVOKABLE void setPlayer(const QString &key, int number, const QString &clip);
    Q_INVOKABLE void removePlayer(const QString &key, int number);
    /// One step more or less.
    Q_INVOKABLE void step(const QString &key, int by);
    Q_INVOKABLE void rename(const QString &name, const QString &whose = {});
    Q_INVOKABLE void setOn(int id, bool on);
    Q_INVOKABLE void remove(int id);
    Q_INVOKABLE void read(const QString &script);
    Q_INVOKABLE void closeReading();

signals:
    void changed();
    void counted();
    /// Something could not be done, for a toast.
    void refused(const QString &why);
    /// Its view is asked for.
    void asked();

private:
    /// `changed`, and not at once.
    void later();
    void ask(const QString &line, std::function<void(const OvcpMessage &)> done = {});
    void readScripts();
    void readLog();
    void clear();
    void readAlerts();
    QVariantList lines(bool alerts) const;
    QJsonObject instance(int id) const;
    QJsonObject script(const QString &id) const;
    QString title(const QJsonObject &instance) const;
    QString laneName(const QString &addr) const;
    /// A setting as it reads: a lane's name, a choice's words, "4 s".
    QString shown(const QJsonObject &param, const QJsonValue &value) const;
    QJsonValue value(const QJsonObject &param) const;
    QJsonObject param(const QString &key) const { return param(key, chosenScript()); }
    QJsonObject param(const QString &key, const QString &script) const;
    /// One that has a value typed for it: its number, or 0 for the new one being filled in, and its script; no script: it is gone.
    struct One {
        int id;
        QString script;
    };
    One one(const QString &whose) const;
    /// The parameters of the chosen one, as they are given.
    QJsonObject given() const;
    QString chosenScript() const;

    OvcpClient *m_client;
    QJsonObject m_scripts; // by ID
    QList<QJsonObject> m_log; // the oldest first
    QString m_folder;
    QString m_new;     // the script of the new one
    QJsonObject m_draft; // and its parameters
    QVariantMap m_reading;
    int m_id = 0;
    bool m_known = false;
    struct Alert {
        QJsonObject is;       // as the server last said it,
        QElapsedTimer since;  // and when that was
    };
    QList<Alert> m_alerts;
    QSet<QString> m_closed;
    QTimer m_count;
};
