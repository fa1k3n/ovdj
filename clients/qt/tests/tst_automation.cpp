// The automation port: what Robot tests can see and do, and that it stays on this computer (DC-15).
#include "automation.h"
#include "settings.h"

#include <QJsonArray>
#include <QNetworkInterface>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

static const char *QML = R"(
import QtQuick
Window {
    width: 400; height: 300; visible: true
    property int clicks: 0
    property int rights: 0
    property string lastKey: ""
    Item {
        anchors.fill: parent; focus: true
        Keys.onPressed: (e) => lastKey = e.key === Qt.Key_F2 ? "F2" : e.key === Qt.Key_Escape ? "Esc" : e.text
        Rectangle {
            objectName: "button"; width: 100; height: 40; color: "gray"
            Text { objectName: "label"; text: "Press <b>me</b>"; textFormat: Text.PlainText }
            MouseArea { anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: (m) => m.button === Qt.RightButton ? rights++ : clicks++ }
        }
        Rectangle { objectName: "hidden"; visible: false; width: 10; height: 10 }
        Rectangle { objectName: "off"; y: 50; width: 50; height: 30; enabled: false; MouseArea { anchors.fill: parent; onClicked: clicks += 100 } }
        Rectangle { objectName: "row-1"; y: 100; width: 50; height: 20 }
        Rectangle { objectName: "row-2"; y: 130; width: 50; height: 20 }
        TextInput { objectName: "field"; y: 160; width: 100; height: 20 }
    }
}
)";

class TestAutomation : public QObject {
    Q_OBJECT
    QQmlApplicationEngine *qml = nullptr;
    QQuickWindow *window = nullptr;
    QTemporaryDir dir;
    Settings *settings = nullptr;
    Automation *a = nullptr;

    QJsonObject call(const QJsonObject &req) { return a->handle(req); }

private slots:
    void initTestCase() {
        QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path());
        settings = new Settings;
        qml = new QQmlApplicationEngine;
        qml->loadData(QML);
        QVERIFY(!qml->rootObjects().isEmpty());
        window = qobject_cast<QQuickWindow *>(qml->rootObjects().first());
        QVERIFY(QTest::qWaitForWindowExposed(window));
        a = new Automation(window, settings);
    }
    void cleanupTestCase() {
        delete a;
        delete qml;
        delete settings;
    }

    void findsItemsByName() {
        QJsonObject r = call({{"op", "find"}, {"name", "button"}});
        QVERIFY(r["exists"].toBool());
        QVERIFY(r["visible"].toBool());
        QCOMPARE(r["text"].toString(), "Press <b>me</b>");
        r = call({{"op", "find"}, {"name", "hidden"}});
        QVERIFY(r["exists"].toBool());
        QVERIFY(!r["visible"].toBool());
        QVERIFY(!call({{"op", "find"}, {"name", "nothing"}})["exists"].toBool());
        QCOMPARE(call({{"op", "names"}, {"prefix", "row-"}})["names"].toArray(), QJsonArray({"row-1", "row-2"}));
    }
    void clicksLikeAMouse() {
        QVERIFY(call({{"op", "click"}, {"name", "button"}})["ok"].toBool());
        QVERIFY(call({{"op", "click"}, {"name", "button"}, {"button", "right"}})["ok"].toBool());
        QCOMPARE(window->property("clicks").toInt(), 1);
        QCOMPARE(window->property("rights").toInt(), 1);
    }
    void refusesToClickWhatCannotBeClicked() {
        QJsonObject r = call({{"op", "click"}, {"name", "hidden"}});
        QVERIFY(!r["ok"].toBool());
        QVERIFY(r["error"].toString().contains("not visible"));
        r = call({{"op", "click"}, {"name", "off"}});
        QVERIFY(!r["ok"].toBool());
        QVERIFY(r["error"].toString().contains("disabled"));
        QCOMPARE(window->property("clicks").toInt(), 1);
        QVERIFY(!call({{"op", "click"}, {"name", "nothing"}})["ok"].toBool());
    }
    void pressesKeysAndTypes() {
        QVERIFY(call({{"op", "key"}, {"key", "F2"}})["ok"].toBool());
        QCOMPARE(window->property("lastKey").toString(), "F2");
        QVERIFY(call({{"op", "key"}, {"key", "Escape"}})["ok"].toBool());
        QCOMPARE(window->property("lastKey").toString(), "Esc");
        QVERIFY(!call({{"op", "key"}, {"key", "Hyper"}})["ok"].toBool());
        QVERIFY(call({{"op", "type"}, {"name", "field"}, {"text", "Norrby"}})["ok"].toBool());
        QCOMPARE(call({{"op", "text"}, {"name", "field"}})["text"].toString(), "Norrby");
        QCOMPARE(call({{"op", "prop"}, {"name", "button"}, {"prop", "width"}})["value"].toDouble(), 100.0);
    }
    void reportsSettingsAndState() {
        const QJsonObject s = call({{"op", "settings"}});
        QCOMPARE(s["skin"].toString(), settings->skin());
        QCOMPARE(s["ovcp"].toString(), settings->ovcpAddress());
        const QJsonObject st = call({{"op", "state"}});
        QVERIFY(st["ok"].toBool());
        QVERIFY(!st["connected"].toBool());
    }
    void listensOnlyOnThisComputer() {
        QVERIFY(a->listen(0));
        QTcpSocket s;
        s.connectToHost(QHostAddress::LocalHost, a->port());
        QVERIFY(s.waitForConnected(2000));
        s.write("{\"op\":\"find\",\"name\":\"button\"}\n");
        QTRY_VERIFY(s.canReadLine());
        QVERIFY(s.readLine().contains("\"exists\":true"));
        // not on any other address of this computer
        for (const QHostAddress &addr : QNetworkInterface::allAddresses()) {
            if (addr.isLoopback() || addr.protocol() != QAbstractSocket::IPv4Protocol)
                continue;
            QTcpSocket other;
            other.connectToHost(addr, a->port());
            QVERIFY2(!other.waitForConnected(500), qPrintable(addr.toString()));
        }
    }
};

QTEST_MAIN(TestAutomation)
#include "tst_automation.moc"
