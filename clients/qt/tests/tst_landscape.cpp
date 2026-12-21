// What the arena hears as a landscape (DC-59), and covers that go out softly.
#include "landscape.h"
#include "rcpart.h"
#include "rcpclient.h"

#include <QPainter>
#include <QSignalSpy>
#include <QTest>

class TestLandscape : public QObject {
    Q_OBJECT
    static QList<int> tone(int band, int level) {
        QList<int> b(SoundLandscape::Bands, 0);
        b[band] = level;
        return b;
    }
    static QImage draw(SoundLandscape &l) {
        const QImage lines = l.picture(844, 200);
        QImage img(lines.size(), QImage::Format_ARGB32_Premultiplied);
        img.fill(Qt::black);
        QPainter(&img).drawImage(0, 0, lines);
        return img;
    }
    /// How many pixels are mostly red.
    static int reds(const QImage &img) {
        int n = 0;
        for (int y = 0; y < img.height(); ++y)
            for (int x = 0; x < img.width(); ++x) {
                const QColor c = img.pixelColor(x, y);
                n += c.red() > 180 && c.green() < 120;
            }
        return n;
    }
private slots:
    void theNewestIsInFrontAndTheChannelsAreOne() {
        SoundLandscape l;
        l.hear(1, tone(10, 80));
        l.hear(2, tone(20, 50));
        QVERIFY(l.moving());
        QVERIFY(l.step());
        QCOMPARE(l.rows().size(), SoundLandscape::Rows);
        QCOMPARE(l.rows()[0][10], 80);
        QCOMPARE(l.rows()[0][20], 50);
        l.hear(1, tone(10, 30));
        l.step();
        QCOMPARE(l.rows()[0][10], 30);
        QCOMPARE(l.rows()[1][10], 80);
        l.hear(1, {1, 2, 3}); // another number of bands: not ours
        l.step();
        QCOMPARE(l.rows()[0][10], 30);
    }
    void itGoesFlatWhenNothingComes() {
        SoundLandscape l;
        QSignalSpy moving(&l, &SoundLandscape::movingChanged);
        l.hear(1, tone(5, 99));
        int steps = 0;
        while (l.step() && ++steps < 200) { }
        QVERIFY(steps >= SoundLandscape::Rows && steps < SoundLandscape::Rows + 10);
        QTRY_VERIFY(!l.moving());
        QCOMPARE(moving.count(), 2);
    }
    void loudIsRedAndSoftIsNot() {
        SoundLandscape loud, soft;
        QList<int> all(SoundLandscape::Bands, 95), some(SoundLandscape::Bands, 40);
        loud.hear(1, all);
        soft.hear(1, some);
        loud.step();
        soft.step();
        QVERIFY(reds(draw(loud)) > 200);
        QCOMPARE(reds(draw(soft)), 0);
    }
    void aCoverGoesOutSoftly() {
        QImage img(100, 100, QImage::Format_ARGB32_Premultiplied);
        img.fill(Qt::white);
        const QImage left = RcpArtProvider::soft(img, "left"), down = RcpArtProvider::soft(img, "down");
        QVERIFY(left.pixelColor(0, 50).alpha() < 4);
        QCOMPARE(left.pixelColor(99, 50).alpha(), 255);
        QCOMPARE(down.pixelColor(50, 0).alpha(), 255);
        QVERIFY(down.pixelColor(50, 99).alpha() < 4);
        const QImage corner = RcpArtProvider::soft(img, "corner");
        QVERIFY(corner.pixelColor(99, 0).alpha() == 255 && corner.pixelColor(99, 95).alpha() < 10 && corner.pixelColor(0, 0).alpha() < 4);
        QCOMPARE(RcpArtProvider::soft(img, ""), img);
    }
    void aFrameIsQuick() {
        SoundLandscape l;
        for (int i = 0; i < 60; ++i) {
            QList<int> b;
            for (int k = 0; k < SoundLandscape::Bands; ++k)
                b << (k * 37 + i * 53) % 100;
            l.hear(1, b);
            l.step();
        }
        QBENCHMARK { draw(l); }
    }
};
QTEST_MAIN(TestLandscape)
#include "tst_landscape.moc"
