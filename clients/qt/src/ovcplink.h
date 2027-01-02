#pragma once
// The app's one connection as the pages and the controllers may see it (#560): whether it is there and what it may do, the pairing,
// what the arena sounds like, and a way for a controller's press. QML has it as `Ovcp`. Nothing of its own: it passes on what
// OvcpClient says, which only the views know. In main it is made after the views, so that these have heard of a change first.

#include "ovcpline.h"

#include <QList>
#include <QObject>
#include <QStringList>
#include <QVariantMap>
#include <functional>
#include <utility>

class OvcpClient;

class OvcpLink : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString address READ address NOTIFY addressChanged)
    Q_PROPERTY(QString name READ name NOTIFY addressChanged)
    Q_PROPERTY(bool connected READ connected NOTIFY connectedChanged)
    /// "full", "readonly", "none" (it must be paired first), "" (not said yet).
    Q_PROPERTY(QString access READ access NOTIFY accessChanged)
    /// What this computer may do (#846): "admin", "dj", "volunteer" or "viewer"; "" while it is not let in.
    Q_PROPERTY(QString role READ role NOTIFY accessChanged)
    /// Its role, in words.
    Q_PROPERTY(QString roleName READ roleName NOTIFY accessChanged)
    /// It may play the whole show, and what only an Admin may: devices, network, updates and venues.
    Q_PROPERTY(bool dj READ dj NOTIFY accessChanged)
    Q_PROPERTY(bool admin READ admin NOTIFY accessChanged)
    /// A Volunteer or a Viewer: only In-game and a little of Setup is shown. As it was last, while Engine is away.
    Q_PROPERTY(bool limited READ limited NOTIFY accessChanged)
    Q_PROPERTY(bool paired READ paired NOTIFY accessChanged)
    Q_PROPERTY(QString pairedName READ pairedName NOTIFY accessChanged)
    Q_PROPERTY(QString pairError READ pairError NOTIFY accessChanged)
    Q_PROPERTY(bool pairClosed READ pairClosed NOTIFY pairClosedChanged)
    /// A PIN lets this computer in for a time only, and there is a password to pair with instead (#763, #770).
    Q_PROPERTY(bool lends READ lends NOTIFY accessChanged)
    Q_PROPERTY(bool takesPassword READ takesPassword NOTIFY accessChanged)
    /// Who is logged in here, by a name of their own (#925).
    Q_PROPERTY(QString user READ user NOTIFY accessChanged)
    /// What answers has another key than the Engine this computer paired with (#664).
    Q_PROPERTY(bool stranger READ stranger NOTIFY strangerChanged)
    Q_PROPERTY(QString before READ before NOTIFY accessChanged)
    Q_PROPERTY(QVariantMap pin READ pin NOTIFY pinChanged)
    Q_PROPERTY(int tracksRev READ tracksRev NOTIFY tracksChanged)

public:
    using Callback = std::function<void(const OvcpMessage &)>;

    explicit OvcpLink(OvcpClient *client, QObject *parent = nullptr);

    QString address() const;
    QString name() const;
    bool connected() const;
    QString access() const;
    QString role() const;
    QString roleName() const;
    bool dj() const;
    bool admin() const;
    bool limited() const { return m_limited; }
    bool may(const QString &least) const;
    bool paired() const;
    QString pairedName() const;
    QString pairError() const;
    bool pairClosed() const;
    bool lends() const;
    bool takesPassword() const;
    QString user() const;
    bool stranger() const;
    Q_INVOKABLE void acceptStranger();
    QString before() const;
    QVariantMap pin() const;
    int tracksRev() const;
    Q_INVOKABLE void pair(const QString &pin);
    Q_INVOKABLE void pairByPassword(const QString &password, const QString &user = {});
    Q_INVOKABLE void unpair();
    Q_INVOKABLE void askPin();
    Q_INVOKABLE void hidePin();
    Q_INVOKABLE QString trackArt(const QString &clip) const;

    /// Where the sound goes to and from this computer (#90): the port is 0 when it does not.
    QString host() const;
    quint16 soundPort() const;
    QString token() const;
    /// The box's key, which a connection of one's own there checks (#664); empty: it is in plain text.
    QString key() const;
    /// The streaming tracks whose title is known: clip and title.
    QList<std::pair<QString, QString>> titles() const;
    /// Asks for what the channels sound like, `spectrum` and `loudness`.
    void listen();
    /// A controller's press: the lines are OvcpRules' or a view's, and the answer goes to `done`.
    void press(const QString &line, Callback done = {});
    /// What was pressed goes out now, before the app ends.
    void flush();

signals:
    void addressChanged();
    void connectedChanged();
    void accessChanged();
    void pairRefused();
    void pairClosedChanged();
    /// Its own: a page asks for the PIN's dialog again (#732).
    void pinWanted();
    /// Somebody else logs in on this computer: the same dialog, over an app that is in (#925).
    void loginWanted();
    void letIn();
    void pinChanged();
    void strangerChanged();
    void tracksChanged();
    void spectrum(int channel, const QList<int> &bands);
    void loudness(int channel, double lufs, double peak);

private:
    OvcpClient *m_client;
    bool m_limited = false;
};
