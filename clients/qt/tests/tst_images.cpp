#include "images.h"
#include "util.h"

#include <QTest>

class TestImages : public QObject {
    Q_OBJECT
private slots:
    void aTitleAlwaysGetsTheSameCover() {
        const QImage a = CoverProvider::cover("Light the Lamp", 64, false);
        QCOMPARE(a.size(), QSize(64, 64));
        QCOMPARE(CoverProvider::cover("Light the Lamp", 64, false), a);
        QVERIFY(CoverProvider::cover("Goal Horn Anthem", 64, false) != a);
    }
    void aPlayedCoverIsGray() {
        const QImage g = CoverProvider::cover("Light the Lamp", 32, true);
        for (int y = 4; y < 28; y += 5)
            for (int x = 4; x < 28; x += 5) {
                const QRgb p = g.pixel(x, y);
                QCOMPARE(qRed(p), qGreen(p));
                QCOMPARE(qGreen(p), qBlue(p));
            }
    }
    void theProviderDecodesTheTitleAndSize() {
        CoverProvider cp;
        QSize size;
        const QImage img = cp.requestImage(QUrl::toPercentEncoding("AC/DC #1?"), &size, QSize(40, 40));
        QCOMPARE(size, QSize(40, 40));
        QCOMPARE(img, CoverProvider::cover("AC/DC #1?", 40, false));
    }
};

QTEST_MAIN(TestImages)
#include "tst_images.moc"
