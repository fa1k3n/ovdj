// How a thing is taken in the hand (Grip.qml, #165): a press does nothing yet, a move past a few pixels starts the drag, and
// a release without one is a click. By touch the drag starts after a short hold, and before that a swipe scrolls the list.
#include <QQmlComponent>
#include <QQuickItem>
#include <QQuickView>
#include <QtTest>
#include <memory>

class TestGrip : public QObject {
    Q_OBJECT
    std::unique_ptr<QPointingDevice> finger{QTest::createTouchDevice()};
    std::unique_ptr<QQuickView> view;
    QQuickItem *root = nullptr;

    int count(const char *what) const { return root->property(what).toInt(); }
    double scrolled() const { return root->property("scrolled").toDouble(); }
    double aside() const { return root->property("aside").toDouble(); }
    void swipe(QPoint from, QPoint by) {
        for (int i = 1; i <= 10; ++i) {
            QTest::touchEvent(view.get(), finger.get()).move(1, from + by * i / 10);
            QTest::qWait(10);
        }
    }
    void press(QPoint at) { QTest::touchEvent(view.get(), finger.get()).press(1, at); }
    void release(QPoint at) { QTest::touchEvent(view.get(), finger.get()).release(1, at); }

private slots:
    void init() {
        view = std::make_unique<QQuickView>();
        QQmlComponent c(view->engine());
        // a list of lanes that scrolls up and down, and in it the empty part of one that scrolls sideways
        c.setData(R"(import QtQuick
Flickable {
    id: rows
    width: 300; height: 200; contentHeight: 800
    property int menus: 0
    function menuAt(p) { menus++ }
    property bool movable: true
    property int refusals: 0
    property int taps: 0
    property int lifts: 0
    property int drops: 0
    property int losses: 0
    property real scrolled: contentY
    property alias aside: strip.contentX
    property alias slides: grip.slides
    Flickable {
        id: strip
        width: 300; height: 800; contentWidth: 900; flickableDirection: Flickable.HorizontalFlick
        Grip {
            id: grip
            movable: rows.movable
            onRefused: rows.refusals++
            width: 900; height: 800
            property real x0
            onBegan: x0 = strip.contentX
            onSlid: by => strip.contentX = x0 - by
            onTapped: rows.taps++
            onLifted: rows.lifts++
            onDropped: rows.drops++
            onLost: rows.losses++
        }
    }
})",
                  QUrl::fromLocalFile(QStringLiteral(QML_DIR "/tst.qml")));
        root = qobject_cast<QQuickItem *>(c.create());
        QVERIFY2(root, qPrintable(c.errorString()));
        view->setContent({}, nullptr, root);
        view->resize(300, 200);
        view->show();
        QVERIFY(QTest::qWaitForWindowExposed(view.get()));
    }
    void cleanup() { view.reset(); }

    // Requirements: DC-61
    void aMouseDragStartsAfterAFewPixels() {
        QTest::mousePress(view.get(), Qt::LeftButton, {}, {100, 100});
        QTest::mouseMove(view.get(), {103, 104});
        QCOMPARE(count("lifts"), 0);
        QTest::mouseRelease(view.get(), Qt::LeftButton, {}, {103, 104});
        QCOMPARE(count("taps"), 1);
        QTest::mousePress(view.get(), Qt::LeftButton, {}, {100, 100});
        QTest::mouseMove(view.get(), {100, 120});
        QCOMPARE(count("lifts"), 1);
        QTest::mouseMove(view.get(), {100, 160});
        QTest::mouseRelease(view.get(), Qt::LeftButton, {}, {100, 160});
        QCOMPARE(count("drops"), 1);
        QCOMPARE(count("taps"), 1);
        QCOMPARE(scrolled(), 0);
    }
    // sideways with the mouse is the lane's own row of songs, when that is longer than what is seen
    void sidewaysScrollsTheLane() {
        root->setProperty("slides", true);
        QTest::mousePress(view.get(), Qt::LeftButton, {}, {200, 100});
        QTest::mouseMove(view.get(), {180, 102});
        QTest::mouseMove(view.get(), {100, 150});
        QTest::mouseRelease(view.get(), Qt::LeftButton, {}, {100, 150});
        QCOMPARE(aside(), 100);
        QCOMPARE(count("lifts") + count("taps") + count("drops"), 0);
    }
    void aSwipeScrolls() {
        press({100, 150});
        swipe({100, 150}, {0, -100});
        QVERIFY(scrolled() > 30);
        release({100, 50});
        QCOMPARE(count("lifts") + count("taps") + count("drops"), 0);
    }
    void aSwipeSidewaysScrollsTheLane() {
        press({200, 100});
        swipe({200, 100}, {-100, 0});
        QVERIFY(aside() > 30);
        release({100, 100});
        QCOMPARE(count("lifts") + count("taps") + count("drops"), 0);
    }
    void aHoldThenAMoveDrags() {
        press({100, 150});
        QCOMPARE(count("lifts"), 0);
        QTRY_COMPARE_WITH_TIMEOUT(count("lifts"), 1, 1000);
        swipe({100, 150}, {0, -100});
        release({100, 50});
        QCOMPARE(count("drops"), 1);
        QCOMPARE(count("taps"), 0);
        QCOMPARE(scrolled(), 0);
    }
    void whatDoesNotMoveHasItsMenuTooAndSaysNoOnlyToAMove() {
        root->setProperty("movable", false);
        press({100, 100});
        QTest::qWait(450);
        QCOMPARE(count("refusals"), 0);
        release({100, 100});
        QCOMPARE(count("menus"), 1);
        press({100, 100});
        QTest::qWait(450);
        swipe({100, 100}, {0, 60});
        release({100, 160});
        QCOMPARE(count("refusals"), 1);
        QCOMPARE(count("menus"), 1);
        QCOMPARE(count("lifts"), 0);
    }
    void aTouchWithoutAMoveIsAClick() {
        press({100, 100});
        release({100, 100});
        QCOMPARE(count("taps"), 1);
        QCOMPARE(count("lifts"), 0);
        QCOMPARE(count("menus"), 0);
    }
    void aHoldWithoutAMoveAsksForTheMenu() {
        press({100, 100});
        QTRY_COMPARE_WITH_TIMEOUT(count("lifts"), 1, 1000);
        QCOMPARE(count("menus"), 0); // it may still be dragged
        release({100, 100});
        QCOMPARE(count("menus"), 1);
        QCOMPARE(count("taps"), 0);
        QCOMPARE(count("losses"), 1);
        QCOMPARE(count("drops"), 0);
    }
};
QTEST_MAIN(TestGrip)
#include "tst_grip.moc"
