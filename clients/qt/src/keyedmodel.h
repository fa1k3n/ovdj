#pragma once
// A list for QML whose rows are kept across updates (#12, DC-26): setRows() matches the new rows to the old ones by
// their key, changes the rows that stay in place (dataChanged), moves, inserts and removes the others. A delegate
// under a finger is never replaced by a redraw, so a tap that spans one still lands.
// Each row is a QVariantMap; every map key is a role of the same name.

#include <QAbstractListModel>
#include <QVariantList>

class KeyedModel : public QAbstractListModel {
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY countChanged)
public:
    /// `key`: the field that names a row; `roles`: every field a row may have.
    KeyedModel(const QString &key, const QStringList &roles, QObject *parent = nullptr);

    void setRows(const QVariantList &rows);
    int count() const { return int(m_rows.size()); }
    Q_INVOKABLE QVariantMap get(int row) const { return m_rows.value(row); }
    /// The row with this key, or an empty map.
    Q_INVOKABLE QVariantMap byKey(const QString &key) const;
    /// How many times rows were created (inserted), for the tests.
    int created() const { return m_created; }

    int rowCount(const QModelIndex &parent = {}) const override { return parent.isValid() ? 0 : count(); }
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

signals:
    void countChanged();

private:
    QString keyOf(const QVariantMap &row) const { return row.value(m_key).toString(); }
    QString m_key;
    QStringList m_roles;
    QList<QVariantMap> m_rows;
    int m_created = 0;
};
