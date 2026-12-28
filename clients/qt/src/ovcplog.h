#pragma once
// What the OVCP terminal shows (DC-18): every line of the app's OVCP connection, kept from the start so the terminal
// shows what came before it was opened. OvcpLog holds them (the latest 5000 messages); OvcpLogView is what the
// terminal lists, with or without TIME events.

#include <QAbstractListModel>
#include <QDateTime>
#include <QPointer>
#include <QSortFilterProxyModel>
#include <QStringList>

class OvcpClient;
struct OvcpMessage;

class OvcpLog : public QAbstractListModel {
    Q_OBJECT
public:
    enum Kind { Sent, Ok, Error, Event, Note };
    enum Role { TimeRole = Qt::UserRole + 1, ArrowRole, KindRole, HeadRole, BodyRole, TagRole, IsTimeRole, KeepaliveRole };
    struct Entry {
        QDateTime at;
        Kind kind;
        QString head;
        QStringList body;
        /// "REQ id" on a line sent, "RES id" on its reply.
        QString tag;
        bool isTime = false;
        /// The keepalive PING and its reply.
        bool keepalive = false;
    };
    static constexpr int Max = 5000;

    explicit OvcpLog(QObject *parent = nullptr);
    /// Logs everything this client sends and gets.
    void attach(OvcpClient *client);
    /// A line as it was typed.
    void send(const QString &line);

    void append(Entry e);
    const Entry &entry(int row) const { return m_entries.at(row); }
    Q_INVOKABLE void clear();

    static QString arrow(Kind k);
    static QString kindName(Kind k);
    /// One message as plain text: time, arrow, head, tag, and the body lines indented.
    static QString plain(const Entry &e);
    static Entry fromMessage(const OvcpMessage &m, const QDateTime &at = QDateTime::currentDateTime());

    int rowCount(const QModelIndex &parent = {}) const override { return parent.isValid() ? 0 : int(m_entries.size()); }
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

private:
    QPointer<OvcpClient> m_client;
    QList<Entry> m_entries;
};

class OvcpLogView : public QSortFilterProxyModel {
    Q_OBJECT
    Q_PROPERTY(bool hideTime READ hideTime WRITE setHideTime NOTIFY hideTimeChanged)
    /// The keepalive PINGs, every 5 s, are hidden unless asked for.
    Q_PROPERTY(bool showKeepalive READ showKeepalive WRITE setShowKeepalive NOTIFY showKeepaliveChanged)
public:
    explicit OvcpLogView(OvcpLog *log, QObject *parent = nullptr);
    bool hideTime() const { return m_hideTime; }
    void setHideTime(bool on);
    bool showKeepalive() const { return m_showKeepalive; }
    void setShowKeepalive(bool on);

    /// The messages shown, as plain text; the latest `last` of them when it is above 0.
    Q_INVOKABLE QString text(int last = 0) const;
    /// Puts text() on the clipboard.
    Q_INVOKABLE void copy() const;
    Q_INVOKABLE void clear();
    /// The terminal's line goes to the engine, and shows here as it goes.
    Q_INVOKABLE void send(const QString &line);

signals:
    void hideTimeChanged();
    void showKeepaliveChanged();

protected:
    bool filterAcceptsRow(int row, const QModelIndex &parent) const override;

private:
    OvcpLog *m_log;
    bool m_hideTime = false;
    bool m_showKeepalive = false;
    void refilter();
};
