#include "shortcuts.h"

#include <QJsonDocument>
#include <QRandomGenerator>
#include <QTest>

using namespace Shortcuts;

// Requirements: DC-150, DC-151.
class TestShortcuts : public QObject {
    Q_OBJECT
    static QStringList lanes(int n) {
        QStringList l;
        for (int i = 0; i < n; ++i)
            l << QString("1-%1").arg(10 * (i + 1));
        return l;
    }
    static Shortcut get(const List &l, const QString &id) {
        for (const Shortcut &s : l)
            if (s.id == id)
                return s;
        return {};
    }
private slots:
    /// The six of a game as in the approved picture: two wide ones, Announce as an L, the three buttons in the corner.
    void asItComes() {
        const List l = standard(lanes(6));
        QCOMPARE(get(l, "1-10").cells(), QRect(0, 0, 2, 1));
        QCOMPARE(get(l, "1-20").cells(), QRect(0, 1, 2, 1));
        QCOMPARE(get(l, "1-30").cells(), QRect(2, 0, 1, 1));
        QCOMPARE(get(l, "1-40").cells(), QRect(3, 0, 1, 1));
        QCOMPARE(get(l, "1-60").cells(), QRect(3, 1, 1, 1));
        QCOMPARE(get(l, "announce").cells(), QRect(4, 0, 2, 2));
        QCOMPARE(get(l, "handover").at, QPoint(3, 2));
        QCOMPARE(get(l, "stopnow").at, QPoint(5, 2));
        QCOMPARE(l.first().id, "1-10"); // F1
    }
    void everyLaneHasAShortcutAsLongAsThereIsRoom() {
        for (int n = 0; n <= 30; ++n) {
            const List l = standard(lanes(n));
            QVERIFY2(valid(l), qPrintable(QString::number(n)));
            QCOMPARE(l.size(), std::min(n, 20) + 4);
            QCOMPARE(rows(l), n <= 11 ? 3 : 4);
        }
    }
    void aBlockThatGrowsMovesTheOthersAside() {
        const List l = standard(lanes(6));
        const auto big = sized(l, "1-30", 'M');
        QVERIFY(big && valid(*big));
        QCOMPARE(get(*big, "1-30").cells(), QRect(2, 0, 2, 1));
        QCOMPARE(get(*big, "1-10"), get(l, "1-10")); // one that is not in the way stays
        QCOMPARE(big->size(), l.size());
        QCOMPARE(rows(*big), 3);
        // at the edge it goes to the left, and at the bottom upwards
        const auto corner = sized(l, "stopnow", 'L');
        QVERIFY(corner && valid(*corner));
        QCOMPARE(get(*corner, "stopnow").cells().right(), Cols - 1);
    }
    void whereThereIsNoRoomASizeIsRefused() {
        const List l = standard(lanes(20)); // 24 cells in use
        QVERIFY(!sized(l, "1-10", 'M'));
        QVERIFY(!added(l, {"s1", {}, {}, {}, 'S', {}, {{"stop", {}}}}));
        QVERIFY(sized(standard(lanes(11)), "1-10", 'L')); // it takes the fourth row
    }
    void aBlockMovesToAFreePlaceOrTrades() {
        const List l = standard(lanes(6));
        QCOMPARE(get(moved(l, "1-30", {0, 2}), "1-30").at, QPoint(0, 2));
        const List t = moved(l, "1-30", {3, 0});
        QCOMPARE(get(t, "1-30").at, QPoint(3, 0));
        QCOMPARE(get(t, "1-40").at, QPoint(2, 0));
        QCOMPARE(moved(l, "1-30", {4, 0}), l); // Announce does not fit there
        QCOMPARE(moved(l, "no", {0, 2}), l);
    }
    void stopNowIsAlwaysThere() {
        List l = standard(lanes(2));
        QVERIFY(!mayRemove(l, "stopnow"));
        QCOMPARE(removed(l, "stopnow"), l);
        QVERIFY(!mayDo(l, "stopnow", {{"stop", {}}}));
        QVERIFY(mayDo(l, "stopnow", {{"stopnow", {}}, {"play", "1-10"}}));
        for (const char *id : {"announce", "handover", "stop", "1-10"})
            QVERIFY(mayRemove(l, id));
        // with a copy of it either can go, and then the other stays
        l = *added(l, {freeId(l), {}, {}, {}, 'S', {}, {{"stopnow", {}}}});
        QVERIFY(mayRemove(l, "stopnow"));
        l = removed(l, "stopnow");
        QVERIFY(!mayRemove(l, "s1"));
        QVERIFY(valid(l));
        // a file without one gets it back
        QVERIFY(valid(read(QJsonDocument::fromJson(R"([{"id":"1-10","size":"M","at":[4,2],"actions":[{"do":"play","with":"1-10"}]}])").array())));
    }
    void aLaneThatIsGoneTakesItsActionWithIt() {
        List l = standard(lanes(3));
        for (Shortcut &s : l)
            if (s.id == "1-10")
                s.actions << Action{"play", "1-20"};
        const List left = without(l, {"1-20"});
        QCOMPARE(left.size(), l.size() - 1);
        QCOMPARE(get(left, "1-10").actions.size(), 1);
        const List moved = renamed(l, "1-20", "2-5");
        QCOMPARE(get(moved, "2-5").lane(), "2-5");
        QCOMPARE(get(moved, "1-10").actions.last().arg, "2-5");
    }
    void itIsKeptInTheFile() {
        List l = standard(lanes(7));
        l[0].name = "Mål", l[0].color = "#f0a050", l[0].icon = "horn";
        l[0].actions << Action{"run", "3"};
        l[7].actions[0].arg = "hold";
        QCOMPARE(read(write(l)), l);
    }
    /// Whatever a file says, there is a grid with everything in its place.
    void aDamagedListIsMended() {
        const List l = read(QJsonDocument::fromJson(R"([1, {"id":"a"}, {"id":"b","size":"XL","at":["x"],"actions":[{"do":"fly"},{"do":"stop"}]},
            {"id":"b","actions":[{"do":"stop"}]}, {"id":"c","size":"L","at":[99,-4],"actions":[{"do":"play","with":"1-10"}]},
            {"id":"d","actions":[{"do":"play"}]}, {"id":"stopnow","actions":[{"do":"stop"}]}])").array());
        QVERIFY(valid(l));
        QCOMPARE(l.size(), 3); // b, c and Stop now
        QCOMPARE(get(l, "stopnow").actions, QList<Action>{Action({"stopnow", {}})});
    }
    /// A layout of #123 comes over with the nearest sizes, and with everything on it.
    void theFreeSizesOfBeforeAreSnapped() {
        const QMap<QString, QRect> b{{"1-10", {0, 0, 16, 12}}, {"1-20", {16, 0, 8, 6}}, {"1-30", {16, 6, 5, 6}}, {"announce", {24, 0, 8, 12}},
                                     {"handover", {24, 12, 8, 4}}, {"stop", {24, 16, 8, 4}}, {"stopnow", {24, 20, 8, 4}}};
        const List l = fromBefore(b, lanes(4)); // and a lane it does not have
        QVERIFY(valid(l));
        QCOMPARE(l.size(), 8);
        QCOMPARE(get(l, "1-10").size, 'L');
        QCOMPARE(get(l, "1-10").at, QPoint(0, 0));
        QCOMPARE(get(l, "1-30").size, 'S');
        QCOMPARE(fromBefore({}, lanes(4)), standard(lanes(4)));
    }
    void anyLayoutOfBeforeComesOver() {
        QRandomGenerator r(351);
        for (int i = 0; i < 500; ++i) {
            const QStringList of = lanes(r.bounded(0, 24));
            QMap<QString, QRect> b;
            for (const QString &id : of + QStringList{"announce", "handover", "stop", "stopnow"})
                b[id] = {r.bounded(0, 28), r.bounded(0, 20), r.bounded(4, 32), r.bounded(4, 24)};
            const List l = fromBefore(b, of);
            QVERIFY(valid(l));
            QCOMPARE(l.size(), std::min<qsizetype>(24, of.size() + 4));
        }
    }
    void whateverIsDoneNothingIsCovered() {
        QRandomGenerator r(123);
        for (int n : {1, 6, 11, 16}) {
            List l = standard(lanes(n));
            const qsizetype all = l.size();
            for (int i = 0; i < 3000; ++i) {
                const QString id = l[r.bounded(l.size())].id;
                if (r.bounded(2))
                    l = moved(l, id, {r.bounded(-2, 8), r.bounded(-2, 6)});
                else if (const auto s = sized(l, id, "SML"[r.bounded(3)]))
                    l = *s;
                QVERIFY2(valid(l) && l.size() == all, qPrintable(id));
            }
        }
    }
};

QTEST_GUILESS_MAIN(TestShortcuts)
#include "tst_shortcuts.moc"
