#include "covers.h"
#include "ovcpart.h"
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
    // Requirements: DC-79.
    void aLanesCoverIsAStripThatComesInFromTheLeft() {
        QImage red(40, 40, QImage::Format_ARGB32);
        red.fill(QColor(200, 40, 30));
        const QImage s = OvcpArtProvider::strip(OvcpArtProvider::cover("x", 100, 0, false, red), 9);
        QCOMPARE(s.size(), QSize(200, 138));
        QVERIFY(qAlpha(s.pixel(1, 69)) < 10);
        QVERIFY(qAlpha(s.pixel(100, 69)) > 100 && qAlpha(s.pixel(100, 69)) < 180);
        QVERIFY(qAlpha(s.pixel(197, 69)) > 240);
        QCOMPARE(qAlpha(s.pixel(199, 0)), 0); // its right corners are round
        QSize size;
        OvcpArtProvider art;
        art.requestImage("100/9-pad/0/x", &size, {});
        QCOMPARE(size, QSize(200, 138));
    }

    // Requirements: DC-77.
    void aSongsMarkIsAFolderOrSpotifys() {
        QSize size;
        OvcpMarkProvider marks;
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
        engine.addImageProvider("ovcpicon", new OvcpIconProvider);
        QQmlComponent c(&engine);
        c.setData("import QtQuick\nimport \"" + QUrl::fromLocalFile(QML_DIR).toEncoded() + R"("
            Window { width: 100; height: 200; color: "black"
                property alias list: list
                Flickable { id: list; width: 100; height: 100; clip: true; contentHeight: 400
                    OvcpIcon { x: 20; y: 80; size: 40; name: "puck"; color: "#ffffff" } } })", QUrl("inline.qml"));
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
        const QImage c = OvcpArtProvider::cover("spotify:track:x", 20, 4, false, red);
        QCOMPARE(c.size(), QSize(40, 40)); // twice the size, for scaled screens
        QCOMPARE(QColor(c.pixel(20, 20)), QColor(200, 40, 30));
        QCOMPARE(qAlpha(c.pixel(0, 0)), 0); // the corner is rounded off
        const QImage g = OvcpArtProvider::cover("spotify:track:x", 20, 4, true, red);
        QCOMPARE(qRed(g.pixel(20, 20)), qGreen(g.pixel(20, 20)));
        QVERIFY(OvcpArtProvider::cover("spotify:track:x", 20, 4, false) != c); // no real one: made up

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
