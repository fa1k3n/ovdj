#pragma once
// The devices that Engine has let in, in Setup › OV DJ Engine (#768, #770): how each came, for how long it is let in, and Keep and Forget.
// And the password that a computer with OV DJ Desktop may pair with instead of a PIN (#763). Both `KEEP` and the password are a box's.

#include <QObject>
#include <QTimer>
#include <QVariantList>

#include <functional>

class OvcpClient;
struct OvcpMessage;

class PairedDevices : public QObject {
    Q_OBJECT
    /// Somebody looks: the list is asked for, and again at least each minute, as the time goes.
    Q_PROPERTY(bool open MEMBER m_open WRITE setOpen NOTIFY changed)
    /// {name, me, user (who is logged in there), connected, where, role, roleName, left, how, lends (its time can be changed), kept}, this
    /// computer first and then by name.
    Q_PROPERTY(QVariantList list READ list NOTIFY changed)
    /// Who logs in with a name and a password (#925): {name, first (by the engine's password), me, here, where, role, roleName, count, devices}.
    Q_PROPERTY(QVariantList users READ users NOTIFY changed)
    /// Engine is a box that lets devices in for a time, and may have a password.
    Q_PROPERTY(bool lends READ lends NOTIFY changed)
    /// The roles that a device can be given (#846): [{is, name, says}]; none with an Engine from before them.
    Q_PROPERTY(QVariantList roles READ roles NOTIFY changed)
    Q_PROPERTY(bool hasPassword READ hasPassword NOTIFY changed)
    /// Why the last password was not taken.
    Q_PROPERTY(QString wrong READ wrong NOTIFY changed)
    Q_PROPERTY(bool busy READ busy NOTIFY changed)

public:
    explicit PairedDevices(OvcpClient *client, QObject *parent = nullptr);

    void setOpen(bool on);
    QVariantList list() const { return m_list; }
    QVariantList users() const { return m_users; }
    bool lends() const { return m_lends; }
    QVariantList roles() const;
    bool hasPassword() const { return m_password; }
    QString wrong() const { return m_wrong; }
    bool busy() const { return m_busy; }

    Q_INVOKABLE void keep(const QString &name, bool on);
    Q_INVOKABLE void setRole(const QString &name, const QString &role);
    Q_INVOKABLE void forget(const QString &name);
    /// `passwordKept` says that it is done, and `wrong` why it is not.
    Q_INVOKABLE void setPassword(const QString &password);
    Q_INVOKABLE void removePassword();
    /// As `setPassword` tells how it went.
    Q_INVOKABLE void addUser(const QString &name, const QString &role, const QString &password);
    /// `old`: a user changes their own.
    Q_INVOKABLE void setUserPassword(const QString &name, const QString &password, const QString &old = {});
    Q_INVOKABLE void setUserRole(const QString &name, const QString &role);
    Q_INVOKABLE void logOut(const QString &name);
    Q_INVOKABLE void removeUser(const QString &name);
    Q_INVOKABLE void clearWrong();

    /// "4 h 10 min left"
    static QString leftOf(qint64 seconds);

signals:
    void changed();
    void passwordKept();
    void toast(const QString &text);

private:
    void ask();
    void askPassword();
    void askUsers();
    void choose(const QString &password, const QString &line, const std::function<void()> &then = {});
    void clear();
    void order(const QString &line);
    void refused(const OvcpMessage &m);

    OvcpClient *m_client;
    QTimer m_again;
    QVariantList m_list, m_users, m_first;
    QString m_wrong;
    bool m_open = false, m_lends = false, m_password = false, m_busy = false;
};
