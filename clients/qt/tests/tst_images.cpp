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
    void aPhotoTakesTheSlotColour() {
        const QColor c("#b07a62");
        const QImage img = PhotoProvider::photo("home", c, 200);
        QVERIFY(!img.isNull());
        QCOMPARE(img.width(), 200);
        int checked = 0;
        for (int y = 5; y < img.height(); y += 23)
            for (int x = 5; x < img.width(); x += 23) {
                const QColor p = img.pixelColor(x, y);
                if (p.value() < 40 || p.red() == 255 || p.green() == 255 || p.blue() == 255)
                    continue;  // too dark or clipped to tell the hue
                QVERIFY2(qAbs(p.hslHue() - c.hslHue()) <= 4, qPrintable(QString("hue %1 at %2,%3").arg(p.hslHue()).arg(x).arg(y)));
                ++checked;
            }
        QVERIFY(checked > 20);
    }
    void everySlotPhotoIsThere() {
        for (const char *p : {"home", "away", "pause", "pen", "pp", "int"})
            QVERIFY2(!PhotoProvider::photo(p, Qt::gray, 50).isNull(), p);
        QVERIFY(PhotoProvider::photo("../../etc/passwd", Qt::gray, 50).isNull());
    }
};

QTEST_MAIN(TestImages)
#include "tst_images.moc"
