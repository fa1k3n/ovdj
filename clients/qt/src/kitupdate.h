#pragma once
// The updates of a portable kit's OV DJ Engine (#490), in Setup › OV DJ Engine. The engine says what its update is doing (UPDATE); this
// computer finds a newer release at GitHub, fetches it to its own disk, and sends it over the engine's web port (POST /update).
// The kit's own Wi-Fi has no internet, so what was found is kept, and it is looked for and fetched also while the kit is away.
// The nightly builds are never offered.

#include <QDateTime>
#include <QElapsedTimer>
#include <QFile>
#include <QJsonObject>
#include <QNetworkAccessManager>
#include <QObject>
#include <QPointer>
#include <QTimer>
#include <QUrl>
#include <QVariantMap>

#include <functional>

class OvcpClient;
class QNetworkReply;
class Settings;

class KitUpdate : public QObject {
    Q_OBJECT
    /// The panel is shown: the engine is a kit's, and this screen may do everything; or one is away, and there is something for it.
    Q_PROPERTY(bool shown READ shown NOTIFY changed)
    /// What the panel says: {state, title, text, tone ("", "ok" or "warn"), done (0 to 1, -1: no bar), buttons: [{is, text, main}]}.
    Q_PROPERTY(QVariantMap row READ row NOTIFY changed)
    /// Something waits for an answer: a dot on the tab.
    Q_PROPERTY(bool asks READ asks NOTIFY changed)
    /// Which network the kit is on (#655): {title, text, wrong, tone}; empty where it is no kit.
    Q_PROPERTY(QVariantMap network READ network NOTIFY changed)
    /// The notice, once for each version: {title, text}; empty: none.
    Q_PROPERTY(QVariantMap notice READ notice NOTIFY changed)

public:
    static inline const QString Releases = QStringLiteral("https://api.github.com/repos/fa1k3n/ovdj/releases/latest");

    /// `releases`: where the newest release is told; empty: it is not looked for. `now`: the time (the tests).
    KitUpdate(OvcpClient *client, Settings *settings, const QString &releases, std::function<QDateTime()> now = {}, QObject *parent = nullptr);
    ~KitUpdate() override;

    bool shown() const;
    QVariantMap row() const;
    bool asks() const;
    QVariantMap network() const;
    QVariantMap notice() const;

    /// What a button of the row says: "install", "fetch", "stop", "later", "look", "news" or "ok".
    Q_INVOKABLE void press(const QString &is);
    /// A file chosen by hand.
    Q_INVOKABLE void send(const QUrl &file);
    /// The notice is answered: Install, or Later.
    Q_INVOKABLE void answer(bool install);

    /// Where the updates are kept.
    static QString folder();

signals:
    void changed();
    void openLink(const QString &url);

private:
    enum Work { Nothing, Looking, Fetching, Sending, Sent };
    struct Release {
        QString version, url, name, page;
        qint64 size = 0;
    };

    QJsonObject engine() const;
    bool kitHere() const;
    void onState();
    void daily();
    void look();
    void looked(QNetworkReply *r);
    void fetch(bool thenSend);
    void sendFile(const QString &path, const QString &version);
    void sent(QNetworkReply *r);
    /// The kit did not take what was sent: its word for why, or "send".
    void notTaken(const QString &why);
    /// The kit's own word for why, when its state has it: of a file sent since `m_before`.
    QString saysWhy() const;
    void stop();
    void work(Work w);
    void keep(const QString &key, const QVariant &v);
    /// The release that was found, when it is newer than what the kit has.
    Release newer() const;
    QString fetched(const Release &r) const;
    QString key(const QJsonObject &u) const;
    /// "62 %, about 2 minutes left."
    QString left() const;

    OvcpClient *m_client;
    Settings *m_settings;
    QString m_releases;
    std::function<QDateTime()> m_now;
    QVariantMap m_kept;
    QNetworkAccessManager m_net;
    QPointer<QNetworkReply> m_reply;
    QFile m_file; // what is fetched
    QElapsedTimer m_clock;
    QTimer m_daily, m_every, m_wait, m_why;
    Work m_work = Nothing;
    bool m_thenSend = false, m_offline = false;
    QString m_version, m_error;
    QString m_before;           // what the engine said when the last file began to be sent
    qint64 m_done = 0, m_total = 0;
    QJsonObject m_was;          // what the engine said last, also while it is away
    QDateTime m_restarts;       // when it said that it starts again
};
