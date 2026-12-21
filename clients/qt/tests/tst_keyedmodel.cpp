// The keyed list (DC-26, #12): rows that stay are changed in place, never made again, so a tap that spans an update lands.
#include "keyedmodel.h"

#include <QSignalSpy>
#include <QTest>

static QVariantList rows(std::initializer_list<std::pair<const char *, const char *>> kv) {
    QVariantList out;
    for (auto [k, v] : kv)
        out << QVariantMap{{"key", k}, {"name", v}};
    return out;
}

class TestKeyedModel : public QObject {
    Q_OBJECT
private slots:
    void keepsRowsThatStay() {
        KeyedModel m("key", {"name"});
        m.setRows(rows({{"a", "A"}, {"b", "B"}, {"c", "C"}}));
        QCOMPARE(m.count(), 3);
        QCOMPARE(m.created(), 3);
        QSignalSpy changed(&m, &QAbstractItemModel::dataChanged);
        QSignalSpy inserted(&m, &QAbstractItemModel::rowsInserted);
        QSignalSpy removed(&m, &QAbstractItemModel::rowsRemoved);
        QSignalSpy reset(&m, &QAbstractItemModel::modelReset);
        // the same rows: nothing
        m.setRows(rows({{"a", "A"}, {"b", "B"}, {"c", "C"}}));
        QVERIFY(changed.isEmpty() && inserted.isEmpty() && removed.isEmpty());
        // one changes: only it, only its role
        m.setRows(rows({{"a", "A"}, {"b", "B2"}, {"c", "C"}}));
        QCOMPARE(changed.size(), 1);
        QCOMPARE(changed[0][0].toModelIndex().row(), 1);
        QCOMPARE(changed[0][2].value<QList<int>>().size(), 1);
        QCOMPARE(m.get(1).value("name").toString(), "B2");
        QCOMPARE(m.created(), 3);
        QVERIFY(reset.isEmpty());
    }

    void insertsMovesAndRemoves() {
        KeyedModel m("key", {"name"});
        m.setRows(rows({{"a", "A"}, {"b", "B"}, {"c", "C"}}));
        QSignalSpy moved(&m, &QAbstractItemModel::rowsMoved);
        QSignalSpy count(&m, &KeyedModel::countChanged);
        m.setRows(rows({{"c", "C"}, {"a", "A"}, {"d", "D"}}));
        QCOMPARE(m.count(), 3);
        QCOMPARE(m.get(0).value("key").toString(), "c");
        QCOMPARE(m.get(1).value("key").toString(), "a");
        QCOMPARE(m.get(2).value("key").toString(), "d");
        QCOMPARE(m.created(), 4); // only d is new
        QVERIFY(!moved.isEmpty());
        QCOMPARE(m.byKey("d").value("name").toString(), "D");
        QVERIFY(m.byKey("b").isEmpty());
        m.setRows({});
        QCOMPARE(m.count(), 0);
        QVERIFY(!count.isEmpty());
    }

    void rolesByName() {
        KeyedModel m("key", {"name", "st"});
        const auto roles = m.roleNames();
        QVERIFY(roles.values().contains("key") && roles.values().contains("name") && roles.values().contains("st"));
        m.setRows({QVariantMap{{"key", "x"}, {"name", "N"}, {"st", "cued"}}});
        QCOMPARE(m.data(m.index(0), roles.key("st")).toString(), "cued");
    }
};

QTEST_GUILESS_MAIN(TestKeyedModel)
#include "tst_keyedmodel.moc"
