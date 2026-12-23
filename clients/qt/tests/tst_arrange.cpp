#include "arrange.h"

#include <QJsonDocument>
#include <QRandomGenerator>
#include <QTest>

using namespace Arrange;

// Requirements: DC-106.
class TestArrange : public QObject {
    Q_OBJECT
    QStringList pads(int n) {
        QStringList l;
        for (int i = 0; i < n; ++i)
            l << QString("1-%1").arg(10 * (i + 1));
        return l;
    }
private slots:
    void theStandardLayoutHasEverything() {
        for (int n = 0; n <= 20; ++n)
            QVERIFY2(valid(standard(pads(n)), ids(pads(n))), qPrintable(QString("%1 shortcuts").arg(n)));
        const Blocks b = standard(pads(6));
        QCOMPARE(b["1-10"].width(), 2 * b["1-20"].width()); // the first is wide, as In-game's
        QCOMPARE(b["1-20"].left(), b["1-10"].right() + 1);
        QCOMPARE(b["announce"].right(), Cols - 1);
    }
    void aBlockMovesToAFreePlaceOrTrades() {
        const Blocks b{{"1-10", {0, 0, 6, 6}}, {"1-20", {10, 0, 8, 8}}, {"stop", {20, 0, 5, 4}}};
        QCOMPARE(moved(b, "1-10", {2, 10})["1-10"], QRect(2, 10, 6, 6));
        QCOMPARE(moved(b, "1-10", {-9, 99})["1-10"], QRect(0, Rows - 6, 6, 6)); // never outside
        const Blocks t = moved(b, "1-10", {11, 1});
        QCOMPARE(t["1-10"], QRect(10, 0, 8, 8));
        QCOMPARE(t["1-20"], QRect(0, 0, 6, 6));
        QCOMPARE(moved(b, "1-10", {5, 0}), b); // a little on another: neither free nor a trade
        QCOMPARE(moved(b, "nothing", {5, 0}), b);
        // no trade that leaves one too small
        const Blocks small{{"announce", {0, 0, 8, 8}}, {"1-10", {10, 0, 4, 5}}};
        QCOMPARE(moved(small, "announce", {8, 0}), small);
    }
    void aBlockGrowsAsFarAsThereIsRoom() {
        const Blocks b{{"1-10", {0, 0, 6, 6}}, {"1-20", {10, 0, 8, 8}}};
        QCOMPARE(resized(b, "1-10", {20, 9})["1-10"], QRect(0, 0, 10, 9));
        QCOMPARE(resized(b, "1-10", {1, 1})["1-10"], QRect(QPoint(0, 0), least("1-10")));
        QCOMPARE(resized(b, "1-20", {99, 99})["1-20"], QRect(10, 0, Cols - 10, Rows));
    }
    void anotherShortcutGetsAPlaceAndAGoneOneIsDropped() {
        Blocks b = standard(pads(6));
        const QStringList now = ids({"1-10", "1-20", "1-30", "1-40", "1-50", "1-70"}); // 1-60 went, 1-70 came
        const Blocks f = fit(b, now);
        QVERIFY(valid(f, now));
        QVERIFY(!f.contains("1-60"));
        QCOMPARE(f["1-10"], b["1-10"]);
    }
    void whatCannotShowEverythingIsNotUsed() {
        const QStringList now = ids(pads(1));
        QVERIFY(fit({}, now).isEmpty());
        Blocks full{{"1-10", {0, 0, Cols, 15}}, {"announce", {0, 15, 8, 9}}, {"handover", {8, 15, 8, 9}}, {"stop", {16, 15, 8, 9}}, {"stopnow", {24, 15, 8, 9}}};
        QVERIFY(valid(fit(full, now), now));
        QVERIFY(fit(full, ids(pads(2))).isEmpty()); // no room for one more
        Blocks over = full;
        over["stop"] = {10, 15, 8, 9};
        QVERIFY(fit(over, now).isEmpty()); // on each other
        over["stop"] = {30, 15, 8, 9};
        QVERIFY(fit(over, now).isEmpty()); // outside
        over["stop"] = {16, 15, 2, 1};
        QVERIFY(fit(over, now).isEmpty()); // too small to press
    }
    // An arrangement from before the sound effects were shortcuts (#264): they take the place they had together, the rest stays.
    void theSoundEffectsTakeThePlaceTheyHadTogether() {
        const Blocks b{{"1-10", {0, 0, 12, 20}}, {"1-20", {12, 0, 12, 20}}, {"sounds", {0, 20, 24, 4}},
                       {"announce", {24, 0, 8, 6}}, {"handover", {24, 6, 8, 6}}, {"stop", {24, 12, 8, 6}}, {"stopnow", {24, 18, 8, 6}}};
        const QStringList now = ids({"1-10", "1-20", "2-10", "2-20", "2-30", "2-40", "2-50", "2-60"});
        const Blocks f = fit(b, now);
        QVERIFY(valid(f, now));
        for (const char *id : {"1-10", "1-20", "announce", "stopnow"})
            QCOMPARE(f[id], b[id]);
        QCOMPARE(f["2-10"].top(), 20);
    }
    void itIsKeptInTheFile() {
        const Blocks b = standard(pads(7));
        QCOMPARE(read(write(b)), b);
        const Blocks bad = read(QJsonDocument::fromJson(R"({"stop": "x", "1-10": [1, 2], "1-20": [0, "a", 4, 4], "announce": [0, 0, 99999999, 5]})").object());
        QVERIFY(fit(bad, ids({"1-20"})).isEmpty());
    }
    void whateverIsDraggedNothingIsCovered() {
        QRandomGenerator r(123);
        for (int n : {1, 4, 7, 12}) {
            const QStringList all = ids(pads(n));
            Blocks b = standard(pads(n));
            for (int i = 0; i < 4000; ++i) {
                const QString id = all[r.bounded(all.size())];
                b = r.bounded(2) ? moved(b, id, {r.bounded(-5, 40), r.bounded(-5, 30)}) : resized(b, id, {r.bounded(0, 40), r.bounded(0, 30)});
                QVERIFY2(valid(b, all), qPrintable(id));
            }
        }
    }
};

QTEST_GUILESS_MAIN(TestArrange)
#include "tst_arrange.moc"
