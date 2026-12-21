#include "util.h"

#include <QTest>

class TestUtil : public QObject {
    Q_OBJECT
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
