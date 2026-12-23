#include "images.h"
#include "rcpart.h"
#include "util.h"

#include <QQmlComponent>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickWindow>
#include <QSignalSpy>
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

    // Requirements: DC-79.
    void aLanesCoverIsAStripThatComesInFromTheLeft() {
        QImage red(40, 40, QImage::Format_ARGB32);
        red.fill(QColor(200, 40, 30));
        const QImage s = RcpArtProvider::strip(RcpArtProvider::cover("x", 100, 0, false, red), 9);
        QCOMPARE(s.size(), QSize(200, 138));
        QVERIFY(qAlpha(s.pixel(1, 69)) < 10);
        QVERIFY(qAlpha(s.pixel(100, 69)) > 100 && qAlpha(s.pixel(100, 69)) < 180);
        QVERIFY(qAlpha(s.pixel(197, 69)) > 240);
        QCOMPARE(qAlpha(s.pixel(199, 0)), 0); // its right corners are round
        QSize size;
        RcpArtProvider art;
        art.requestImage("100/9-pad/0/x", &size, {});
        QCOMPARE(size, QSize(200, 138));
    }

    // Requirements: DC-77.
    void aSongsMarkIsAFolderOrSpotifys() {
        QSize size;
        RcpMarkProvider marks;
        const QImage folder = marks.requestImage("folder/14/ff0000", &size, {}), spotify = marks.requestImage("spotify/14/ff0000", &size, {});
        QCOMPARE(size, QSize(28, 28)); // twice the size, for scaled screens
        QCOMPARE(QColor(folder.pixel(4, 14)), QColor(255, 0, 0)); // its left side, in the colour asked for
        QCOMPARE(qAlpha(folder.pixel(14, 15)), 0);
        QCOMPARE(QColor(spotify.pixel(14, 2)), QColor(0x1e, 0xd7, 0x60));
        QVERIFY(marks.requestImage("venue/14/ff0000", &size, {}) != folder); // DC-83
    }

    // Requirements: DC-37 (#219). An icon in a scrolled list is drawn in the list only, and is gone when it is scrolled away.
    void anIconStaysInsideItsList() {
        QQmlEngine engine;
        engine.addImageProvider("rcpicon", new RcpIconProvider);
        QQmlComponent c(&engine);
        c.setData("import QtQuick\nimport \"" + QUrl::fromLocalFile(QML_DIR).toEncoded() + R"("
            Window { width: 100; height: 200; color: "black"
                property alias list: list
                Flickable { id: list; width: 100; height: 100; clip: true; contentHeight: 400
                    RcpIcon { x: 20; y: 80; size: 40; name: "puck"; color: "#ffffff" } } })", QUrl("inline.qml"));
        const std::unique_ptr<QObject> top(c.create());
        QVERIFY2(top, qPrintable(c.errorString()));
        auto *window = qobject_cast<QQuickWindow *>(top.get());
        window->show();
        QVERIFY(QTest::qWaitForWindowExposed(window));
        const auto lit = [&](int from, int to) {
            const QImage img = window->grabWindow().scaled(100, 200);
            int n = 0;
            for (int y = from; y < to; ++y)
                for (int x = 0; x < 100; ++x)
                    n += qGray(img.pixel(x, y)) > 40;
            return n;
        };
        QTRY_VERIFY(lit(0, 100) > 0);
        QCOMPARE(lit(100, 200), 0); // its lower half is under the list's edge
        auto *list = top->property("list").value<QObject *>();
        list->setProperty("contentY", 40);
        QTRY_VERIFY(lit(40, 80) > 60);
        list->setProperty("contentY", 200);
        QTRY_COMPARE(lit(0, 200), 0);
    }

    // Requirements: DC-52. A real cover fills the square (its middle part), rounded, gray once played; the cache
    // reads a data: address and tells when it is in.
    void aRealCoverIsDrawnRoundedAndGray() {
        QImage red(80, 40, QImage::Format_ARGB32);
        red.fill(QColor(200, 40, 30));
        const QImage c = RcpArtProvider::cover("spotify:track:x", 20, 4, false, red);
        QCOMPARE(c.size(), QSize(40, 40)); // twice the size, for scaled screens
        QCOMPARE(QColor(c.pixel(20, 20)), QColor(200, 40, 30));
        QCOMPARE(qAlpha(c.pixel(0, 0)), 0); // the corner is rounded off
        const QImage g = RcpArtProvider::cover("spotify:track:x", 20, 4, true, red);
        QCOMPARE(qRed(g.pixel(20, 20)), qGreen(g.pixel(20, 20)));
        QVERIFY(RcpArtProvider::cover("spotify:track:x", 20, 4, false) != c); // no real one: made up

        ArtCache *cache = ArtCache::instance();
        const QString url = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEklEQVR4nGM4EWVzIsqGAUIBACiGBXknl9AjAAAAAElFTkSuQmCC";
        QSignalSpy spy(cache, &ArtCache::changed);
        QVERIFY(!cache->ready(url));
        QVERIFY(spy.wait(1000));
        QVERIFY(cache->ready(url));
        QCOMPARE(cache->image(url).size(), QSize(2, 2));
        QVERIFY(cache->image("https://example.invalid/none").isNull());
    }
};

QTEST_MAIN(TestImages)
#include "tst_images.moc"
