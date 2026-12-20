#include "keyedmodel.h"

#include <QSet>

KeyedModel::KeyedModel(const QString &key, const QStringList &roles, QObject *parent)
    : QAbstractListModel(parent), m_key(key), m_roles(roles) {
    if (!m_roles.contains(key))
        m_roles.prepend(key);
}

QVariantMap KeyedModel::byKey(const QString &key) const {
    for (const QVariantMap &r : m_rows)
        if (keyOf(r) == key)
            return r;
    return {};
}

void KeyedModel::setRows(const QVariantList &rows) {
    const int before = count();
    QSet<QString> want;
    for (const QVariant &v : rows)
        want.insert(keyOf(v.toMap()));
    // the rows that go
    for (int i = count() - 1; i >= 0; --i) {
        if (!want.contains(keyOf(m_rows[i]))) {
            beginRemoveRows({}, i, i);
            m_rows.removeAt(i);
            endRemoveRows();
        }
    }
    // the rows in their new order: changed in place, moved up from further down, or new
    for (int i = 0; i < rows.size(); ++i) {
        const QVariantMap row = rows[i].toMap();
        const QString k = keyOf(row);
        int at = -1;
        for (int j = i; j < count(); ++j)
            if (keyOf(m_rows[j]) == k) {
                at = j;
                break;
            }
        if (at < 0) {
            beginInsertRows({}, i, i);
            m_rows.insert(i, row);
            endInsertRows();
            ++m_created;
            continue;
        }
        if (at != i) {
            beginMoveRows({}, at, at, {}, i);
            m_rows.move(at, i);
            endMoveRows();
        }
        if (m_rows[i] != row) {
            QList<int> changed;
            for (int r = 0; r < m_roles.size(); ++r)
                if (m_rows[i].value(m_roles[r]) != row.value(m_roles[r]))
                    changed << Qt::UserRole + 1 + r;
            m_rows[i] = row;
            emit dataChanged(index(i), index(i), changed);
        }
    }
    // a key given twice: the extra rows go
    if (count() > rows.size()) {
        beginRemoveRows({}, int(rows.size()), count() - 1);
        m_rows.resize(rows.size());
        endRemoveRows();
    }
    if (count() != before)
        emit countChanged();
}

QVariant KeyedModel::data(const QModelIndex &index, int role) const {
    if (!index.isValid() || index.row() >= count())
        return {};
    const int r = role - Qt::UserRole - 1;
    if (r < 0 || r >= m_roles.size())
        return {};
    return m_rows[index.row()].value(m_roles[r]);
}

QHash<int, QByteArray> KeyedModel::roleNames() const {
    QHash<int, QByteArray> out;
    for (int r = 0; r < m_roles.size(); ++r)
        out.insert(Qt::UserRole + 1 + r, m_roles[r].toUtf8());
    return out;
}
