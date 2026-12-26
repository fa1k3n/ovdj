// What the arena hears as a landscape (DC-59), and covers that go out softly.
#include "landscape.h"
#include "levelmeter.h"
#include "ovcpart.h"
#include "ovcpclient.h"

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
    // The mixer's master hears all buses: their sound adds up (#322). Requirements: DC-125
    void theMastersMeterHearsAllBuses() {
        LevelMeter m;
        m.setChannels({1, 2});
        m.hear(1, -20, -10, 0);
        QCOMPARE(m.peak(), -10.0);
        m.hear(2, -20, -10, 0);
        QCOMPARE(qRound(m.peak() * 10), -70); // two as loud: 3 dB up
        m.hear(3, -5, -1, 0);                 // not one of them
        QCOMPARE(qRound(m.peak() * 10), -70);
        m.hear(2, qQNaN(), qQNaN(), 40);
        QCOMPARE(qRound(m.peak() * 10), -100);
        m.setChannels({2});
        m.hear(2, qQNaN(), qQNaN(), 80);
        QCOMPARE(m.peak(), LevelMeter::Low);
    }

    // A level that is not renewed is over, each bus for itself, and a lost server's at once (#443). Requirements: DC-65, DC-125
    void aLevelThatIsNotRenewedIsOver() {
        LevelMeter m;
        m.setProperty("glides", true);
        m.setChannels({1, 2});
        m.hear(1, -20, -10, 0);
        m.hear(2, -20, -10, 0);
        m.tick(250); // a moment without is nothing
        QCOMPARE(qRound(m.peak() * 10), -70);
        m.hear(1, -20, -10, 250);
        m.tick(320); // the other one is gone
        QCOMPARE(qRound(m.peak() * 10), -100);
        m.tick(600);
        QCOMPARE(m.peak(), LevelMeter::Low);
        QCOMPARE(m.text(), QString::fromUtf8("–"));
        QVERIFY(m.drawn() > LevelMeter::Low); // softly, as always
        m.tick(1400);
        QCOMPARE(m.drawn(), LevelMeter::Low);
        m.hear(1, -20, -10, 2000);
        QCOMPARE(m.peak(), -10.0);
        m.reset();
        QCOMPARE(m.peak(), LevelMeter::Low);
        QCOMPARE(m.top(), LevelMeter::Low);
        QCOMPARE(m.drawn(), LevelMeter::Low);
    }

    // The mixer's bars go up at once and come down softly (#406); what is measured is as it was. Requirements: DC-147
    void theBarsComeDownSoftly() {
        LevelMeter m;
        m.setProperty("glides", true);
        m.hear(1, -14, -6, 0);
        QCOMPARE(m.drawn(), -6.0);
        m.hear(1, -30, -36, 40);
        QCOMPARE(m.peak(), -36.0);
        QVERIFY(m.drawn() > -9 && m.drawn() < -8); // 60 dB a second
        m.tick(140);
        QVERIFY(m.drawn() > -15 && m.drawn() < -14);
        m.hear(1, -30, -36, 2000);
        m.tick(2000);
        QCOMPARE(m.drawn(), -36.0);
        m.setProperty("glides", false);
        m.hear(1, -14, -6, 3000);
        m.hear(1, -30, -36, 3040);
        QCOMPARE(m.drawn(), -36.0);
    }

    // The round meter beside the landscape (#109): the number, the ring's peak and the highest peak that falls slowly.
    // Requirements: DC-65
    void theMeterSaysHowLoudAndHoldsTheHighestPeak() {
        LevelMeter m;
        m.setProperty("channel", 1);
        QCOMPARE(m.text(), QString::fromUtf8("–"));
        m.hear(2, -9, -1, 0); // another channel
        QCOMPARE(m.text(), QString::fromUtf8("–"));
        m.hear(1, -13.84, -4, 0);
        QCOMPARE(m.text(), QString::fromUtf8("−13.8"));
        QCOMPARE(m.peak(), -4.0);
        QCOMPARE(m.top(), -4.0);
        m.hear(1, -14, -20, 40);
        QCOMPARE(m.peak(), -20.0);
        m.hear(1, -14, -20, 1000); // renewed all the time, or it is over
        m.tick(1000);
        QCOMPARE(m.top(), -4.0); // held
        m.hear(1, -14, -20, 2500);
        m.tick(2500);
        QCOMPARE(m.top(), -12.0); // a second after the hold: 8 dB lower
        m.hear(1, -14, -20, 3500);
        m.tick(3500);
        QCOMPARE(m.top(), -20.0); // never under the peak now
        // silence: nothing measured, and the highest peak goes on falling to the bottom
        m.hear(1, qQNaN(), qQNaN(), 3600);
        QCOMPARE(m.text(), QString::fromUtf8("–"));
        QCOMPARE(m.peak(), LevelMeter::Low);
        m.tick(10000);
        QCOMPARE(m.top(), LevelMeter::Low);
        // a higher peak takes the line up at once, and is drawn red
        m.hear(1, -8, -1, 11000);
        QCOMPARE(m.top(), -1.0);
        m.setSize(QSizeF(120, 120));
        QImage img(120, 120, QImage::Format_ARGB32_Premultiplied);
        img.fill(Qt::black);
        QPainter p(&img);
        m.paint(&p);
        p.end();
        QVERIFY(reds(img) > 20);
        m.hear(1, -20, -30, 12000);
        m.tick(20000);
        img.fill(Qt::black);
        QPainter q(&img);
        m.paint(&q);
        q.end();
        QCOMPARE(reds(img), 0);
    }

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
        const QImage left = OvcpArtProvider::soft(img, "left"), down = OvcpArtProvider::soft(img, "down");
        QVERIFY(left.pixelColor(0, 50).alpha() < 4);
        QCOMPARE(left.pixelColor(99, 50).alpha(), 255);
        QCOMPARE(down.pixelColor(50, 0).alpha(), 255);
        QVERIFY(down.pixelColor(50, 99).alpha() < 4);
        const QImage corner = OvcpArtProvider::soft(img, "corner");
        QVERIFY(corner.pixelColor(99, 0).alpha() == 255 && corner.pixelColor(99, 95).alpha() < 10 && corner.pixelColor(0, 0).alpha() < 4);
        QCOMPARE(OvcpArtProvider::soft(img, ""), img);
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
