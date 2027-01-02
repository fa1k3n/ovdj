#include "ovcplog.h"
#include "ovcpclient.h"

#include <QClipboard>
#include <QGuiApplication>
#include <QRegularExpression>

OvcpLog::OvcpLog(QObject *parent) : QAbstractListModel(parent) {}

void OvcpLog::attach(OvcpClient *client) {
    m_client = client;
    connect(client, &OvcpClient::sentLine, this, [this](const QString &line, const QString &req, bool keepalive) {
        append({QDateTime::currentDateTime(), Sent, line, {}, req.isEmpty() ? QString() : "REQ " + req, false, keepalive});
    });
    connect(client, &OvcpClient::received, this, [this](const OvcpMessage &m) { append(fromMessage(m)); });
    connect(client, &OvcpClient::notice, this, [this](const QString &text) { append({QDateTime::currentDateTime(), Note, text, {}, {}}); });
}

void OvcpLog::send(const QString &line) {
    if (m_client)
        m_client->send(line);
}

void OvcpLogView::send(const QString &line) { m_log->send(line); }

OvcpLog::Entry OvcpLog::fromMessage(const OvcpMessage &m, const QDateTime &at) {
    // a picture is not to be read
    QStringList body = m.name == "THUMBNAIL" && m.ok() ? QStringList{QString("(a picture, %1 kB)").arg(m.body.value(0).size() * 3 / 4 / 1024)} : m.body;
    // nor is a Wi-Fi password (#878), which is in the code to scan too
    static const QRegularExpression password(R"re(("password"\s*:\s*)"(?:[^"\\]|\\.)*")re"), code(R"re(("qr"\s*:\s*)\[[^\]]*\])re");
    if (m.name == "NETWORK")
        body.replaceInStrings(password, "\\1\"…\"").replaceInStrings(code, "\\1\"…\"");
    // an error may quote the line that was sent
    QString head = m.head;
    if (m.kind != OvcpMessage::Event && !m.ok()) {
        head = OvcpLine::shown(head);
        for (QString &l : body)
            l = OvcpLine::shown(l);
    }
    Entry e{at, Ok, head, body, m.req.isEmpty() ? QString() : "RES " + m.req, false, m.keepalive};
    if (m.kind == OvcpMessage::Event) {
        e.kind = Event;
        e.isTime = m.name == "TIME";
    } else if (m.kind == OvcpMessage::Stray || !m.ok()) {
        e.kind = Error;
    }
    return e;
}

void OvcpLog::append(Entry e) {
    if (m_entries.size() >= Max) {
        const int drop = Max / 10;
        beginRemoveRows({}, 0, drop - 1);
        m_entries.remove(0, drop);
        endRemoveRows();
    }
    beginInsertRows({}, int(m_entries.size()), int(m_entries.size()));
    m_entries << std::move(e);
    endInsertRows();
}

void OvcpLog::clear() {
    beginResetModel();
    m_entries.clear();
    endResetModel();
}

QString OvcpLog::arrow(Kind k) {
    switch (k) {
    case Sent: return QStringLiteral("→");
    case Ok:
    case Error: return QStringLiteral("←");
    case Event: return QStringLiteral("⇐");
    case Note: return QStringLiteral("·");
    }
    return {};
}

QString OvcpLog::kindName(Kind k) {
    switch (k) {
    case Sent: return "sent";
    case Ok: return "ok";
    case Error: return "error";
    case Event: return "event";
    case Note: return "note";
    }
    return {};
}

QString OvcpLog::plain(const Entry &e) {
    QString s = e.at.toString("HH:mm:ss.zzz") + ' ' + arrow(e.kind) + ' ' + e.head;
    if (!e.tag.isEmpty())
        s += "  [" + e.tag + ']';
    for (const QString &l : e.body)
        s += "\n    " + l;
    return s;
}

QVariant OvcpLog::data(const QModelIndex &index, int role) const {
    if (!index.isValid() || index.row() >= m_entries.size())
        return {};
    const Entry &e = m_entries.at(index.row());
    switch (role) {
    case TimeRole: return e.at.toString("HH:mm:ss.zzz");
    case ArrowRole: return arrow(e.kind);
    case KindRole: return kindName(e.kind);
    case Qt::DisplayRole:
    case HeadRole: return e.head;
    case BodyRole: return e.body;
    case TagRole: return e.tag;
    case IsTimeRole: return e.isTime;
    case KeepaliveRole: return e.keepalive;
    }
    return {};
}

QHash<int, QByteArray> OvcpLog::roleNames() const {
    return {{TimeRole, "time"}, {ArrowRole, "arrow"}, {KindRole, "kind"}, {HeadRole, "head"},
            {BodyRole, "body"}, {TagRole, "tag"},     {IsTimeRole, "isTime"}, {KeepaliveRole, "keepalive"}};
}

OvcpLogView::OvcpLogView(OvcpLog *log, QObject *parent) : QSortFilterProxyModel(parent), m_log(log) { setSourceModel(log); }

// the flag is already changed: the rows are filtered again
void OvcpLogView::refilter() {
#if QT_VERSION >= QT_VERSION_CHECK(6, 10, 0)
    beginFilterChange();
    endFilterChange(QSortFilterProxyModel::Direction::Rows);
#else
    invalidateRowsFilter();
#endif
}

void OvcpLogView::setHideTime(bool on) {
    if (on == m_hideTime)
        return;
    m_hideTime = on;
    refilter();
    emit hideTimeChanged();
}

void OvcpLogView::setShowKeepalive(bool on) {
    if (on == m_showKeepalive)
        return;
    m_showKeepalive = on;
    refilter();
    emit showKeepaliveChanged();
}

bool OvcpLogView::filterAcceptsRow(int row, const QModelIndex &) const {
    const OvcpLog::Entry &e = m_log->entry(row);
    return !(m_hideTime && e.isTime) && (m_showKeepalive || !e.keepalive);
}

QString OvcpLogView::text(int last) const {
    QStringList out;
    const int n = rowCount();
    for (int r = last > 0 ? qMax(0, n - last) : 0; r < n; ++r)
        out << OvcpLog::plain(m_log->entry(mapToSource(index(r, 0)).row()));
    return out.join('\n');
}

void OvcpLogView::copy() const {
    if (auto *cb = QGuiApplication::clipboard())
        cb->setText(text());
}

void OvcpLogView::clear() { m_log->clear(); }
