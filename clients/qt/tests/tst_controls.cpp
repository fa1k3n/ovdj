// Setup › Controllers (#435) with controllers in memory, against a fake OVCP server: any number of a kind, each physical one once,
// each with settings of its own; one that is off is neither read nor lit; what was set before there was a list is bound to the
// first one found.
#include "control.h"
#include "controller.h"
#include "controls.h"
#include "deckkeys.h"
#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcplink.h"
#include "settings.h"
#include "shuttle.h"
#include "streamdeck.h"

#include <QFile>
#include <QJsonDocument>
#include <QPointer>
#include <QSettings>
#include <QSignalSpy>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>

// invented names only
static const char *Channels = R"({
 "1":{"duck":1.0,"layers":{
   "50":{"name":"Away goal","foreground":null,"suspended":null,"background":{"clip":"goals/unstoppable","length":60000},"waiting":[],"played":[]},
   "60":{"name":"Home goal","foreground":{"clip":"goals/rock-the-rink","position":86000,"length":198000,"paused":false},"suspended":null,"background":null,"waiting":[],"played":[]}}},
 "2":{"duck":1.0,"layers":{
   "20":{"name":"Goal horn","foreground":null,"suspended":null,"background":{"clip":"sfx/goal-horn"},"waiting":[],"played":[]}}}})";
static const char *Match = R"({"connected":false,"home":{"name":"Norrtuna HC","code":"NOR"},"away":{"name":"Hamreby IK","code":"HAM"},
 "score":{"home":2,"away":1},"period":2,"clock":"32:47","events":[]})";

class FakeServer : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    QList<QTcpSocket *> sockets;
    QStringList lines;
    QJsonObject channels = QJsonDocument::fromJson(Channels).object();
    QJsonObject headphones;
    QJsonObject whole() const {
        QJsonObject o{{"channels", channels}};
        if (!headphones.isEmpty())
            o["pfl"] = headphones;
        return o;
    }
    /// Takes MIXER and does not answer.
    bool mute = false;
    /// Says no to a command that begins so.
    QString refuse;
    FakeServer() {
        connect(&server, &QTcpServer::newConnection, this, [this] {
            while (QTcpSocket *s = server.nextPendingConnection()) {
                sockets << s;
                connect(s, &QTcpSocket::readyRead, this, [this, s] {
                    while (s->canReadLine())
                        answer(s, QString::fromUtf8(s->readLine()).trimmed());
                });
            }
        });
        server.listen(QHostAddress::LocalHost);
    }
    ~FakeServer() override { drop(); }
    void drop() {
        for (QTcpSocket *s : std::exchange(sockets, {})) {
            s->disconnect(this);
            s->abort();
            s->deleteLater();
        }
    }
    QString address() const { return QString("127.0.0.1:%1").arg(server.serverPort()); }
    void push(const QString &name, const QString &json) {
        for (QTcpSocket *s : sockets)
            s->write(QString("101 %1\r\n%2\r\n").arg(name, json).toUtf8());
    }
    QStringList commands() const {
        QStringList out;
        for (const QString &l : lines)
            out << (l.startsWith("REQ ") ? l.section(' ', 2) : l);
        return out;
    }
    void answer(QTcpSocket *s, const QString &line) {
        lines << line;
        const QString req = line.section(' ', 1, 1), cmd = line.section(' ', 2), name = cmd.section(' ', 0, 0);
        if (mute && name == "MIXER")
            return;
        const QString res = "RES " + req + " ";
        QString out;
        if (name == "HELLO")
            out = res + "201 HELLO OK\r\n{\"server\":\"OV DJ 0.1\",\"protocol\":\"0.1\",\"access\":\"full\"}\r\n";
        else if (name == "SUBSCRIBE")
            out = res + "201 SUBSCRIBE OK\r\n" +
                  QJsonDocument(QJsonObject{{"seq", 0}, {"rev", 1}, {"channels", channels}, {"pfl", headphones}, {"match", QJsonDocument::fromJson(Match).object()},
                                            {"session", QJsonObject{{"name", "Saturday"}, {"modified", false}}}})
                      .toJson(QJsonDocument::Compact) + "\r\n";
        else if (name == "INFO")
            out = res + "201 INFO OK\r\n" + QJsonDocument(whole()).toJson(QJsonDocument::Compact) + "\r\n";
        else if (name == "CLS" || cmd == "SESSION LIST" || cmd == "MATCH LOG")
            out = res + "200 " + name + " OK\r\n\r\n";
        else if (!refuse.isEmpty() && cmd.startsWith(refuse))
            out = res + "404 " + name + " ERROR\r\n";
        else if (name == "PING")
            out = res + "201 PING OK\r\nPONG\r\n";
        else
            out = res + "202 " + name + " OK\r\n";
        s->write(out.toUtf8());
    }
};


class TestControls : public QObject {
    Q_OBJECT
    QTemporaryDir dir;
    FakeServer *fake = nullptr;
    OvcpClient *client = nullptr;
    OvcpLink *link = nullptr;
    OvcpGame *game = nullptr;
    Settings *settings = nullptr;
    Controls *all = nullptr;

    void begin() {
        settings = new Settings;
        all = new Controls(link, game, settings);
        all->start();
    }
    void end() {
        delete std::exchange(all, nullptr);
        delete std::exchange(settings, nullptr);
    }
    StreamDeck *deck(int n = 0) const { return qobject_cast<StreamDeck *>(all->driverOf("deck", n)); }
    Controller *midi(int n = 0) const { return qobject_cast<Controller *>(all->driverOf("midi", n)); }
    Shuttle *shuttle(int n = 0) const { return qobject_cast<Shuttle *>(all->driverOf("shuttle", n)); }
    static FakeDeck *fakeOf(StreamDeck *d) { return qobject_cast<FakeDeck *>(d->device()); }
    static FakeMidi *fakeOf(Controller *c) { return qobject_cast<FakeMidi *>(c->midi()); }
    static FakeShuttle *fakeOf(Shuttle *s) { return qobject_cast<FakeShuttle *>(s->device()); }
    QStringList found() const {
        QStringList out;
        for (const QVariant &v : all->found())
            out << v.toMap().value("serial").toString();
        return out;
    }
    QVariantMap row(int n) const { return all->list().value(n).toMap(); }

private slots:
    void initTestCase() {
        for (const char *k : {"OVDJ_DECK_DEVICE", "OVDJ_MIDI_DEVICE", "OVDJ_SHUTTLE_DEVICE"})
            qputenv(k, "fake");
        QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path());
    }
    void init() {
        QFile::remove(dir.path() + "/ovdj-desktop/desktop.ini");
        fake = new FakeServer;
        client = new OvcpClient;
        client->setLate(30000); // the server is in this program too: when a busy computer holds it up, neither is dead (#632)
        client->setAddress(fake->address());
        game = new OvcpGame(client);
        link = new OvcpLink(client);
        client->start();
        QVERIFY(QTest::qWaitFor([&] { return game->up(); }, 3000));
        begin();
    }
    void cleanup() {
        end();
        delete game;
        delete link;
        delete client;
        delete fake;
        for (const Plugged &p : QList<Plugged>(FakeBus::bus().all()))
            if (p.serial.endsWith("2") || p.serial.endsWith("3"))
                FakeBus::bus().pull(p.kind, p.serial);
        FakeBus::bus().plug({"deck", "FAKE-DECK-1", "Stream Deck XL", "xl"});
    }

    // DC-154: nothing is used before it is added; each physical one is added once, and two alike are two.
    void eachIsAddedOnce() {
        QVERIFY(all->list().isEmpty() && !all->wrong() && !all->deckThere());
        QVERIFY(all->found().isEmpty()); // it looks for them only while that is wanted
        QVERIFY(!all->add("deck", "FAKE-DECK-1"));
        all->setLooking(true);
        QCOMPARE(found(), (QStringList{"FAKE-DECK-1", "Test controller/FAKE-MIDI-1", "FAKE-SHUTTLE-1"}));
        QVERIFY(all->add("deck", "FAKE-DECK-1"));
        QCOMPARE(found(), (QStringList{"Test controller/FAKE-MIDI-1", "FAKE-SHUTTLE-1"}));
        QVERIFY(row(0).value("on").toBool() && row(0).value("there").toBool());
        QCOMPARE(row(0).value("device").toString(), "Stream Deck XL");
        QVERIFY(all->deckThere());
        QCOMPARE(all->chosen(), all->control("deck")); // its settings are open
        // the same one again is refused
        QVERIFY(!all->add("deck", "FAKE-DECK-1"));
        QCOMPARE(all->list().size(), 1);
        // another one of the same kind is its own
        FakeBus::bus().plug({"deck", "FAKE-DECK-2", "Stream Deck XL", "xl"});
        QVERIFY(found().contains("FAKE-DECK-2"));
        QVERIFY(all->add("deck", "FAKE-DECK-2"));
        QVERIFY(!all->add("deck", "NOT-THERE"));
        QCOMPARE(all->list().size(), 2);
        // pulled out and put back it is the same one, and is not offered
        FakeBus::bus().pull("deck", "FAKE-DECK-2");
        QVERIFY(all->wrong() && !row(1).value("there").toBool() && row(0).value("there").toBool());
        FakeBus::bus().plug({"deck", "FAKE-DECK-2", "Stream Deck XL", "xl"});
        QVERIFY(!all->wrong() && !found().contains("FAKE-DECK-2"));
        // kept for the next start
        end();
        begin();
        QCOMPARE(all->list().size(), 2);
        QVERIFY(deck(0)->deckConnected() && deck(1)->deckConnected());
    }

    // DC-155: two decks have keys, a look and a name of their own.
    void eachHasItsOwnSettings() {
        FakeBus::bus().plug({"deck", "FAKE-DECK-2", "Stream Deck Mini", "mini"});
        all->setLooking(true);
        QVERIFY(all->add("deck", "FAKE-DECK-1") && all->add("deck", "FAKE-DECK-2"));
        QCOMPARE(QSize(deck(0)->cols(), deck(0)->rows()), QSize(8, 4));
        QCOMPARE(QSize(deck(1)->cols(), deck(1)->rows()), QSize(3, 2));
        deck(1)->setKey(0, "pause");
        all->control("deck", 1)->setSkin("solarized-light");
        all->control("deck", 1)->setName("  Deck by   the door ");
        QCOMPARE(deck(0)->faces()[0].label, "Home goal");
        QCOMPARE(deck(1)->faces()[0].label, "Pause");
        QCOMPARE(all->control("deck", 0)->skin(), "lcars");
        end();
        begin();
        QCOMPARE(row(1).value("name").toString(), "Deck by the door");
        QCOMPARE(deck(1)->faces()[0].label, "Pause");
        QCOMPARE(deck(0)->faces()[0].label, "Home goal");
        QCOMPARE(all->control("deck", 1)->skin(), "solarized-light");
        // out of its USB port its keys are as many as it has
        FakeBus::bus().pull("deck", "FAKE-DECK-2");
        QCOMPARE(QSize(deck(1)->cols(), deck(1)->rows()), QSize(3, 2));
        // both press for the arena
        fake->lines.clear();
        fakeOf(deck(0))->press(0, true);
        QTRY_VERIFY(!fake->commands().filter("1-60").isEmpty());
    }

    // DC-154: off, it is let go: neither read nor lit; its settings are kept.
    void offLeavesItAlone() {
        all->setLooking(true);
        QVERIFY(all->add("midi", "Test controller/FAKE-MIDI-1") && all->add("deck", "FAKE-DECK-1") && all->add("shuttle", "FAKE-SHUTTLE-1"));
        midi()->learn("a.play");
        QVERIFY(all->learning());
        fakeOf(midi())->press(0x90, 11, 127);
        QVERIFY(!all->learning());
        for (int n = 0; n < 3; ++n)
            all->setOn(row(n).value("id").toInt(), false);
        // no device is open at all
        QVERIFY(!midi()->midi() && !deck()->device() && !shuttle()->device());
        QVERIFY(!all->wrong() && !all->deckThere());
        QCOMPARE(row(0).value("on").toBool(), false);
        // not offered again: it is in the list
        QVERIFY(all->found().isEmpty());
        end();
        begin();
        QVERIFY(!midi()->midi() && !deck()->device() && !shuttle()->device());
        QCOMPARE(all->control("midi")->layout()["controls"].toObject()["a.play"].toString(), "note:0:11");
        all->setOn(row(0).value("id").toInt(), true);
        QVERIFY(midi()->plugged());
    }

    // DC-154: taken off the list it is let go, its settings go too, and it is offered again.
    void removedItIsOfferedAgain() {
        all->setLooking(true);
        QVERIFY(all->add("deck", "FAKE-DECK-1") && all->add("shuttle", "FAKE-SHUTTLE-1"));
        deck()->setKey(0, "pause");
        const QPointer<StreamDeck> was = deck();
        const QPointer<FakeDeck> dev = fakeOf(deck());
        all->choose(row(0).value("id").toInt());
        all->remove(row(0).value("id").toInt());
        QVERIFY(!all->chosen() && !all->driver());
        QVERIFY(!dev);
        QTRY_VERIFY(!was);
        QCOMPARE(all->list().size(), 1);
        QVERIFY(found().contains("FAKE-DECK-1"));
        QCOMPARE(settings->controllers().size(), 1);
        QVERIFY(all->add("deck", "FAKE-DECK-1"));
        QCOMPARE(deck()->faces()[0].label, "Home goal");
        all->remove(99); // not there: nothing happens
        QCOMPARE(all->list().size(), 2);
    }

    // DC-155: one from before the list has no serial number: it is the first of its kind that is found.
    void oneFromBeforeIsTheFirstFound() {
        end();
        FakeBus::bus().pull("deck", "FAKE-DECK-1");
        QSettings(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop").clear();
        {
            QSettings s(QSettings::IniFormat, QSettings::UserScope, "ovdj-desktop", "desktop");
            s.setValue("deck", true);
            s.setValue("deck-brightness", 30);
            s.setValue("shuttle", true);
        }
        begin();
        QCOMPARE(all->list().size(), 2);
        QVERIFY(all->wrong()); // the deck is not there
        QVERIFY(shuttle()->plugged());
        QCOMPARE(all->control("shuttle")->serial(), "FAKE-SHUTTLE-1");
        QVERIFY(all->control("deck")->serial().isEmpty());
        FakeBus::bus().plug({"deck", "FAKE-DECK-3", "Stream Deck Mini", "mini"});
        QVERIFY(!all->wrong() && deck()->deckConnected());
        QCOMPARE(fakeOf(deck())->brightness, 30);
        QCOMPARE(row(0).value("device").toString(), "Stream Deck Mini");
        // from now on it is that one
        FakeBus::bus().plug({"deck", "FAKE-DECK-1", "Stream Deck XL", "xl"});
        FakeBus::bus().pull("deck", "FAKE-DECK-3");
        QVERIFY(!deck()->deckConnected());
    }

    // DC-156: the pages hear every ShuttlePRO and every controller, and the song is heard by the one that moves it.
    void thePagesHearThemAll() {
        FakeBus::bus().plug({"shuttle", "FAKE-SHUTTLE-2", "ShuttlePRO v2", {}});
        FakeBus::bus().plug({"midi", "Mixer/2", "Mixer", {}});
        all->setLooking(true);
        QVERIFY(all->add("shuttle", "FAKE-SHUTTLE-1") && all->add("shuttle", "FAKE-SHUTTLE-2"));
        QVERIFY(all->add("midi", "Test controller/FAKE-MIDI-1") && all->add("midi", "Mixer/2"));
        QSignalSpy jogged(all, &Controls::jogged), pressed(all, &Controls::pressed), browsed(all, &Controls::browsed);
        for (int n : {0, 1}) {
            fakeOf(shuttle(n))->say(QByteArray::fromHex("0000000000"));
            fakeOf(shuttle(n))->say(QByteArray::fromHex("0001000000"));
            QCOMPARE(jogged.size(), n + 1);
        }
        fakeOf(shuttle(1))->say(QByteArray::fromHex("0301000000"));
        QCOMPARE(all->position(), 3);
        // the other one is still in the middle: the ring that is turned counts
        QCOMPARE(shuttle(0)->position(), 0);
        fakeOf(shuttle(1))->say(QByteArray::fromHex("0001000000"));
        QCOMPARE(all->position(), 0);
        fakeOf(shuttle(0))->say(QByteArray::fromHex("0001000008")); // button 12
        QCOMPARE(pressed.size(), 1);
        // each is taught by itself
        midi(1)->learn("browse");
        fakeOf(midi(0))->press(0xb0, 64, 1);
        QVERIFY(all->learning());
        fakeOf(midi(1))->press(0xb0, 64, 1);
        QVERIFY(!all->learning());
        fakeOf(midi(1))->press(0xb0, 64, 1);
        QCOMPARE(browsed.size(), 1);
        midi(0)->learn("stop");
        all->choose(row(0).value("id").toInt()); // another one's settings: this one waits no more
        QVERIFY(!all->learning());
    }

    // DC-154: two units without a serial number are told apart, and keep their numbers while the other goes.
    void withoutASerialNumberTheyAreNumbered() {
        using Devices::Unit;
        const auto serials = [](const QList<Unit> &l) {
            QStringList s;
            for (const Unit &u : l)
                s << u.serial;
            return s;
        };
        QCOMPARE(serials(Devices::numbered("t", {{"b", "", 0}, {"a", "", 1}})), (QStringList{"#1", "#2"}));
        QCOMPARE(serials(Devices::numbered("t", {{"a", "DDJ/", 0}, {"b", "DDJ/", 1}, {"c", "DDJ/77", 2}, {"d", "DDJ/77", 3}})), (QStringList{"DDJ/#1", "DDJ/#2", "DDJ/77", "DDJ/77#2"}));
        Devices::hold("t", "b", "#2");
        QCOMPARE(serials(Devices::numbered("t", {{"b", "", 0}})), (QStringList{"#2"}));
        QCOMPARE(serials(Devices::numbered("t", {{"b", "", 0}, {"c", "", 1}})), (QStringList{"#2", "#1"}));
        Devices::release("t", "b");
        QCOMPARE(serials(Devices::numbered("t", {{"b", "", 0}})), (QStringList{"#1"}));
        QCOMPARE(Devices::shown("DDJ/77#2"), "77");
        QCOMPARE(Devices::shown("DDJ/#1") + Devices::shown("#1"), "");
        QCOMPARE(Devices::shown("CL12"), "CL12");
    }

    // A kind a later version knows is kept as it is.
    void whatIsNotKnownIsKept() {
        end();
        const QJsonObject later{{"id", 7}, {"kind", "pedal"}, {"serial", "P1"}};
        Settings().setControllers({later, QJsonObject{{"id", 7}, {"kind", "deck"}, {"serial", "FAKE-DECK-1"}, {"on", true}}, QJsonObject{{"id", 8}, {"kind", "deck"}, {"serial", "FAKE-DECK-1"}}});
        begin();
        QCOMPARE(all->list().size(), 1); // the same deck twice is one
        all->setLooking(true);
        QVERIFY(all->add("shuttle", "FAKE-SHUTTLE-1"));
        QCOMPARE(row(1).value("id").toInt(), 8);
        QVERIFY(settings->controllers().contains(later));
    }
};

QTEST_MAIN(TestControls)
#include "tst_controls.moc"
