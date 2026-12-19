#include "util.h"

#include <QTest>

class TestUtil : public QObject {
    Q_OBJECT
    QVariantMap slot() {
        return {{"id", "home"}, {"next", 1}, {"team", "home"}, {"ic", "goal"},
                {"tracks", QVariantList{QVariantMap{{"t", "A"}, {"st", "x"}}, QVariantMap{{"t", "B"}, {"st", "w"}}, QVariantMap{{"t", "C"}, {"st", "w"}}}}};
    }
private slots:
    void formatsTimes() {
        QCOMPARE(Util::fmt(0), "0:00");
        QCOMPARE(Util::fmt(75.4), "1:15");
        QCOMPARE(Util::fmt(59.6), "1:00");
        QCOMPARE(Util::fmt(1200), "20:00");
        QCOMPARE(Util::fmt(-3), "0:00");
        QCOMPARE(Util::fmt1(75.44), "1:15.4");
        QCOMPARE(Util::fmt1(3.5), "0:03.5");
        QCOMPARE(Util::fmt1(59.96), "1:00.0");
    }
    void findsWhereATrackStops() {
        QCOMPARE(Util::trackEnd({{"dur", 120}, {"start", 3.5}, {"len", 30}}), 33.5);
        QCOMPARE(Util::trackEnd({{"dur", 120}, {"start", 100}, {"len", 30}}), 120.0);
        QCOMPARE(Util::trackEnd({{"dur", 120}, {"start", 10}, {"len", 0}}), 120.0);
    }
    void tellsTheStateOfEachTrack() {
        const QVariantMap s = slot();
        QCOMPARE(Util::trackState(s, 0, {}), "x");
        QCOMPARE(Util::trackState(s, 1, {}), "n");
        QCOMPARE(Util::trackState(s, 2, {}), "w");
        const QVariantMap playing{{"kind", "slot"}, {"id", "home"}, {"i", 2}};
        QCOMPARE(Util::trackState(s, 2, playing), "p");
        QVariantMap preview = playing;
        preview["preview"] = true;
        QCOMPARE(Util::trackState(s, 2, preview), "w");
        QCOMPARE(Util::trackState(s, 2, QVariantMap{{"kind", "queue"}, {"i", 2}}), "w");
        QVariantMap none = s;
        none["next"] = QVariant();
        QCOMPARE(Util::trackState(none, 1, {}), "w");
        QCOMPARE(Util::playedCount(s), 1);
    }
    void picksTheSlotPhoto() {
        QCOMPARE(Util::photoFor(slot()), "home");
        QCOMPARE(Util::photoFor({{"team", "away"}, {"ic", "goal"}}), "away");
        QCOMPARE(Util::photoFor({{"ic", "zamboni"}}), "int");
        QCOMPARE(Util::photoFor({{"ic", "puck"}}), "pause");
        QCOMPARE(Util::photoFor({{"ic", "timeout"}}), "");
        QCOMPARE(Util::photoUrl("pen", QColor("#9c6f82")), "image://photo/pen/9c6f82");
        QCOMPARE(Util::photoUrl("", QColor("#9c6f82")), "");
    }
    void coverUrlsSurviveAnyTitle() {
        QCOMPARE(Util::coverUrl("AC/DC #1? 100%", false), "image://cover/AC%2FDC%20%231%3F%20100%25");
        QVERIFY(Util::coverUrl("x", true).endsWith("?played"));
    }
    void measuresContrast() {
        QCOMPARE(qRound(Util::contrast(Qt::black, Qt::white) * 10), 210);
        QCOMPARE(Util::contrast(QColor("#777777"), QColor("#777777")), 1.0);
    }
};

QTEST_GUILESS_MAIN(TestUtil)
#include "tst_util.moc"
