// A DJ controller (#273) against a fake OVCP server and a fake controller: a control is learned, does its one thing and no
// other; a fader takes hold where the level is; the lights follow the server; a layout is kept, saved and loaded.
#include "controller.h"
#include "mididevice.h"
#include "ovcpclient.h"
#include "ovcpgame.h"
#include "ovcplink.h"
#include "control.h"

#include <QDir>
#include <QFile>
#include <QElapsedTimer>
#include <QThread>
#include <QPointer>
#include <QJsonDocument>
#include <QRegularExpression>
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
        if (!master.isEmpty())
            o["master"] = master;
        return o;
    }
    QJsonObject master;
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
                  QJsonDocument(QJsonObject{{"seq", 0}, {"rev", 1}, {"channels", channels}, {"pfl", headphones}, {"master", master}, {"match", QJsonDocument::fromJson(Match).object()},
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


class TestController : public QObject {
    Q_OBJECT
    QTemporaryDir dir;
    FakeServer *fake = nullptr;
    OvcpClient *client = nullptr;
    OvcpLink *link = nullptr;
    OvcpGame *game = nullptr;
    Control *settings = nullptr;
    Controller *ctl = nullptr;
    QPointer<FakeMidi> dev;

    bool got(const QString &c, int ms = 2000) {
        return QTest::qWaitFor([&] { return fake->commands().contains(c); }, ms);
    }
    int count(const QString &begins) const {
        int n = 0;
        for (const QString &c : fake->commands())
            n += c.startsWith(begins);
        return n;
    }
    QVariantMap row(const QString &fn) const {
        for (const QVariant &r : ctl->rows())
            if (r.toMap().value("fn") == fn)
                return r.toMap();
        return {};
    }
    void teach(const QString &fn, int status, int a, int b) {
        ctl->learn(fn);
        dev->press(status, a, b);
    }
    /// What a light was told last; -1: nothing.
    int light(int status, int a) const {
        for (auto it = dev->sent.crbegin(); it != dev->sent.crend(); ++it)
            if ((*it)[0] == status && (*it)[1] == a)
                return (*it)[2];
        return -1;
    }

private slots:
    void init() {
        QSettings::setPath(QSettings::IniFormat, QSettings::UserScope, dir.path());
        QFile::remove(dir.path() + "/ovdj-desktop/desktop.ini");
        fake = new FakeServer;
        fake->headphones = QJsonDocument::fromJson(R"({"lanes":["1-60"],"blend":0.2,"mastervolume":0.5,"output":{"state":"ok"},"player":{}})").object();
        fake->master = {{"volume", 0.8}};
        for (const auto &[ch, name] : {std::pair{"1", "Music"}, {"2", "Effects"}}) {
            QJsonObject c = fake->channels[ch].toObject();
            c["name"] = name;
            c["mastervolume"] = 0.5;
            c["muted"] = false;
            fake->channels[ch] = c;
        }
        client = new OvcpClient;
        client->setLate(30000); // the server is in this program too: when a busy computer holds it up, neither is dead (#632)
        client->setAddress(fake->address());
        game = new OvcpGame(client);
        link = new OvcpLink(client);
        settings = new Control;
        ctl = new Controller(link, game, settings);
        ctl->setFactory([this] { return dev = new FakeMidi; });
        client->start();
        QTRY_VERIFY(game->up());
        ctl->setEnabled(true);
    }
    void cleanup() {
        delete ctl;
        delete settings;
        delete game;
        delete link;
        delete client;
        delete fake;
    }

    void aButtonIsLearnedAndPlaysItsDeck() {
        ctl->setDeck("a", "Away goal");
        teach("a.play", 0x90, 11, 127);
        QCOMPARE(row("a.play").value("control").toString(), QString("Button 11, channel 1"));
        QCOMPARE(ctl->learning(), QString());
        // the press that taught it plays nothing, nor does letting go
        dev->press(0x80, 11, 0);
        QTest::qWait(80);
        QCOMPARE(count("PLAY"), 0);
        dev->press(0x90, 11, 127);
        QVERIFY(got("PLAY 1-50"));
        dev->press(0x90, 11, 0); // let go, as some controllers say it
        QTest::qWait(80);
        QCOMPARE(count("PLAY"), 1);
    }

    void aControlDoesOneThing() {
        teach("stop", 0x90, 5, 127);
        teach("stopnow", 0x90, 5, 127);
        QCOMPARE(row("stop").value("control").toString(), QString());
        QCOMPARE(row("stopnow").value("control").toString(), QString("Button 5, channel 1"));
        // a fader is not learned as a button, nor a button as a fader
        teach("stop", 0xb0, 7, 64);
        QCOMPARE(ctl->learning(), QString("stop"));
        teach("a.level", 0x90, 6, 127);
        QCOMPARE(ctl->learning(), QString("a.level"));
        // the fine half of a fader is passed over
        dev->press(0xb0, 51, 3);
        QCOMPARE(ctl->learning(), QString("a.level"));
        dev->press(0xb0, 19, 64);
        QCOMPARE(row("a.level").value("control").toString(), QString("Control 19, channel 1"));
        ctl->clear("a.level");
        QCOMPARE(row("a.level").value("control").toString(), QString());
    }

    void aFaderTakesHoldWhereTheLevelIs() {
        fake->push("MIXER", R"({"channel":1,"layer":"1-60","property":"VOLUME","level":0.5,"duration":0})");
        ctl->setDeck("b", "Home goal");
        teach("b.level", 0xb1, 19, 0);
        QTRY_COMPARE(row("b.level").value("level").toDouble(), 0.5);
        const int infos = count("INFO");
        dev->press(0xb1, 19, 10);
        dev->press(0xb1, 19, 30);
        QTest::qWait(60);
        QCOMPARE(count("MIXER 1-60 VOLUME"), 0);
        dev->press(0xb1, 19, 80); // past it
        QVERIFY(got("MIXER 1-60 VOLUME 0.630 20"));
        // many at once: the first and the last go out
        for (int v = 81; v <= 127; ++v)
            dev->press(0xb1, 19, v);
        QVERIFY(got("MIXER 1-60 VOLUME 1.000 20"));
        QVERIFY2(count("MIXER 1-60 VOLUME") < 8, qPrintable(QString::number(count("MIXER 1-60 VOLUME"))));
        // the level's own event does not read all lanes again
        fake->push("MIXER", R"({"channel":1,"layer":"1-60","property":"VOLUME","level":1.0,"duration":20})");
        QTRY_COMPARE(row("b.level").value("level").toDouble(), 1.0);
        QTest::qWait(120);
        QCOMPARE(count("INFO"), infos);
        // somebody else turns it down while the fader rests: it takes hold anew
        QTest::qWait(Controller::RestMs);
        fake->push("MIXER", R"({"channel":1,"layer":"1-60","property":"VOLUME","level":0.2,"duration":0})");
        QTRY_COMPARE(row("b.level").value("level").toDouble(), 0.2);
        const int before = count("MIXER 1-60 VOLUME");
        dev->press(0xb1, 19, 120);
        QTest::qWait(60);
        QCOMPARE(count("MIXER 1-60 VOLUME"), before);
        QVERIFY(!row("b.level").value("held").toBool());
    }

    void theLightsShowWhatTheServerSays() {
        ctl->setDeck("a", "Home goal");
        teach("a.play", 0x90, 11, 127);
        teach("a.pfl", 0x90, 84, 127);
        QCOMPARE(light(0x90, 11), 127);
        QCOMPARE(light(0x90, 84), 127);
        dev->press(0x80, 84, 0);
        dev->press(0x90, 84, 127);
        QVERIFY(got("MIXER 1-60 PFL OFF"));
        QCOMPARE(light(0x90, 84), 127); // not before the server says so
        fake->push("MIXER", R"({"channel":1,"layer":"1-60","property":"PFL","on":false})");
        QTRY_COMPARE(light(0x90, 84), 0);
        // pulled out and put back: told again
        dev->sent.clear();
        dev->plug(false);
        QVERIFY(!ctl->plugged());
        dev->plug(true);
        QCOMPARE(light(0x90, 11), 127);
        // the server gone: dark
        fake->drop();
        fake->server.close();
        QTRY_COMPARE(light(0x90, 11), 0);
    }

    void announceIsHeldAlsoWhenItIsPulledOut() {
        teach("announce", 0x90, 6, 127);
        dev->press(0x80, 6, 0);
        dev->press(0x90, 6, 127);
        QTRY_VERIFY(count("MIXER 1 DUCK") == 1);
        dev->plug(false);
        QTRY_VERIFY(count("MIXER 1 DUCK 1") >= 1);
    }

    void aShortcutThatIsGoneSaysSo() {
        QSignalSpy said(ctl, &Controller::toast);
        teach("pad:Goal horn", 0x97, 0, 127);
        dev->press(0x87, 0, 0);
        dev->press(0x97, 0, 127);
        QVERIFY(got("PLAY 2-20"));
        teach("pad:Nowhere", 0x97, 1, 127);
        dev->press(0x87, 1, 0);
        dev->press(0x97, 1, 127);
        QCOMPARE(said.count(), 1);
        QVERIFY(said[0][0].toString().contains("Nowhere"));
        teach("b.play", 0x97, 2, 127);
        dev->press(0x87, 2, 0);
        dev->press(0x97, 2, 127);
        QCOMPARE(said.count(), 2);
    }

    void theKnobSaysStepsAndLoadSaysItsLane() {
        QSignalSpy turned(ctl, &Controller::browsed), load(ctl, &Controller::loadPressed), said(ctl, &Controller::toast);
        // a button does not teach a knob, nor does a knob that says 0
        ctl->learn("browse");
        dev->press(0x90, 5, 127);
        dev->press(0xb0, 64, 0);
        QCOMPARE(ctl->learning(), QString("browse"));
        dev->press(0xb0, 64, 1);
        QCOMPARE(ctl->learning(), QString());
        QCOMPARE(turned.count(), 0);
        for (const auto &[b, steps] : {std::pair{1, 1}, {3, 3}, {127, -1}, {125, -3}, {65, 1}, {67, 3}, {63, -1}, {61, -3}}) {
            dev->press(0xb0, 64, b);
            QCOMPARE(turned.takeLast()[0].toInt(), steps);
        }
        dev->press(0xb0, 64, 0);
        dev->press(0xb0, 64, 64);
        QCOMPARE(turned.count(), 0);
        QCOMPARE(row("browse").value("kind").toString(), QString("turn"));
        ctl->setDeck("a", "Home goal");
        teach("a.load", 0x90, 70, 127);
        dev->press(0x80, 70, 0);
        dev->press(0x90, 70, 127);
        QCOMPARE(load.count(), 1);
        QCOMPARE(load[0][0].toString(), QString("1-60"));
        QVERIFY(!row("a.load").value("on").toBool()); // its lane plays; that is the play button's light
        // a deck without a shortcut says so
        teach("b.load", 0x90, 71, 127);
        dev->press(0x80, 71, 0);
        dev->press(0x90, 71, 127);
        QCOMPARE(load.count(), 1);
        QCOMPARE(said.count(), 1);
    }

    // ---------- mixing surfaces (#326) ----------

    void theMixersFadersAndMutesAreThere() {
        QCOMPARE(row("bus:1.fader").value("name").toString(), QString("Music: fader"));
        QCOMPARE(row("bus:2.mute").value("name").toString(), QString("Effects: mute"));
        QCOMPARE(row("bus:1.fader").value("level").toDouble(), 0.5);
        QCOMPARE(row("master.fader").value("level").toDouble(), 0.8);
        // one that was set for a bus this venue does not have stays in the list, to be taken away
        QVERIFY(row("bus:7.mute").isEmpty());
        teach("bus:7.mute", 0xb0, 54, 127);
        QCOMPARE(row("bus:7.mute").value("name").toString(), QString("Bus 7: mute"));
        QVERIFY(!row("bus:7.mute").value("control").toString().isEmpty());
    }

    void aBusFaderPicksUpFromBelowAndFromAbove() {
        teach("bus:1.fader", 0xb0, 0, 0);
        dev->press(0xb0, 0, 10);
        dev->press(0xb0, 0, 50);
        QTest::qWait(120);
        QCOMPARE(count("MIXER 1 MASTERVOLUME"), 0);
        dev->press(0xb0, 0, 80); // past 0.5, from below
        QVERIFY(got("MIXER 1 MASTERVOLUME 0.63"));
        // a screen moves it while the fader rests: it has to pick up again, now from above
        QTest::qWait(Controller::RestMs + 50);
        fake->push("MIXER", R"({"channel":1,"property":"MASTERVOLUME","level":0.3,"duration":0})");
        QTRY_COMPARE(row("bus:1.fader").value("level").toDouble(), 0.3);
        const int before = count("MIXER 1 MASTERVOLUME");
        dev->press(0xb0, 0, 70);
        QTest::qWait(120);
        QCOMPARE(count("MIXER 1 MASTERVOLUME"), before);
        dev->press(0xb0, 0, 30);
        QVERIFY(got("MIXER 1 MASTERVOLUME 0.24"));
        teach("master.fader", 0xb0, 7, 0);
        dev->press(0xb0, 7, 90);
        dev->press(0xb0, 7, 127);
        QVERIFY(got("MIXER MASTER VOLUME 1.00"));
    }

    void aMuteAndItsLight() {
        teach("bus:2.mute", 0xb0, 49, 127);
        QCOMPARE(light(0xb0, 49), 0);
        dev->press(0xb0, 49, 0);
        dev->press(0xb0, 49, 127);
        QVERIFY(got("MIXER 2 MUTE ON"));
        fake->push("MIXER", R"({"channel":2,"property":"MUTE","on":true})");
        QTRY_COMPARE(light(0xb0, 49), 127);
        dev->press(0xb0, 49, 0);
        dev->press(0xb0, 49, 127);
        QVERIFY(got("MIXER 2 MUTE OFF"));
        // a screen does it
        fake->push("MIXER", R"({"channel":2,"property":"MUTE","on":false})");
        QTRY_COMPARE(light(0xb0, 49), 0);
    }

    void aMotorFaderFollowsAndIsNotHeardAsAHand() {
        teach("bus:1.fader", 0xe0, 0, 0);
        QTest::qWait(300);
        QCOMPARE(light(0xe0, 0), -1); // a plain fader is told nothing
        ctl->setFollows("bus:1.fader", true);
        QVERIFY(row("bus:1.fader").value("follows").toBool());
        const auto told = [&] {
            for (auto it = dev->sent.crbegin(); it != dev->sent.crend(); ++it)
                if ((*it)[0] == 0xe0)
                    return ((*it)[2] << 7 | (*it)[1]) / 16383.0;
            return -1.0;
        };
        QTRY_VERIFY(std::abs(told() - 0.5) < 0.001);
        QTest::qWait(Controller::FollowMs + 50);
        fake->push("MIXER", R"({"channel":1,"property":"MASTERVOLUME","level":0.9,"duration":0})");
        QTRY_VERIFY(std::abs(told() - 0.9) < 0.001);
        // it says where it is on its way, and a last time when it is there: no new move
        for (const int v : {70, 80, 95, 110, 115})
            dev->press(0xe0, 0, v);
        QTest::qWait(Controller::FollowMs + 50);
        dev->press(0xe0, 0, 115);
        QTest::qWait(120);
        QCOMPARE(count("MIXER 1 MASTERVOLUME"), 0);
        // a hand moves it: at once, from where it is
        dev->press(0xe0, 0, 100);
        QVERIFY(got("MIXER 1 MASTERVOLUME 0.78"));
        // and it is not pulled back from under the hand
        const auto n = dev->sent.size();
        dev->press(0xe0, 0, 90);
        fake->push("MIXER", R"({"channel":1,"property":"MASTERVOLUME","level":0.78,"duration":0})");
        QTest::qWait(250);
        QCOMPARE(dev->sent.size(), n);
    }

    void aSurfacePutBackShowsWhatHoldsAndChangesNothing() {
        teach("bus:1.fader", 0xb0, 1, 0);
        ctl->setFollows("bus:1.fader", true);
        teach("bus:1.mute", 0xb0, 48, 127);
        QTRY_COMPARE(light(0xb0, 1), 64);
        dev->plug(false);
        fake->push("MIXER", R"({"channel":1,"property":"MASTERVOLUME","level":1.0,"duration":0})");
        fake->push("MIXER", R"({"channel":1,"property":"MUTE","on":true})");
        QTRY_VERIFY(row("bus:1.mute").value("on").toBool());
        dev->sent.clear();
        dev->plug(true);
        QTRY_COMPARE(light(0xb0, 1), 127);
        QCOMPARE(light(0xb0, 48), 127);
        QTest::qWait(120);
        QCOMPARE(count("MIXER 1 M"), 0);
    }

    void theReadyLayoutOfTheNanoKontrol2() {
        QVERIFY(!ctl->ready()); // another controller
        dev->setName("nanoKONTROL2");
        QVERIFY(ctl->ready());
        ctl->useReady();
        QCOMPARE(row("bus:1.fader").value("control").toString(), QString("Control 0, channel 1"));
        QCOMPARE(row("bus:2.fader").value("control").toString(), QString("Control 1, channel 1"));
        QCOMPARE(row("bus:2.mute").value("control").toString(), QString("Control 49, channel 1"));
        QCOMPARE(row("master.fader").value("control").toString(), QString("Control 7, channel 1"));
        QCOMPARE(row("stop").value("control").toString(), QString("Control 42, channel 1"));
        QVERIFY(!ctl->ready()); // what is set is not written over
    }

    void theReadyLayoutOfTheDdjFlx4() {
        dev->setName("DDJ-FLX4");
        QVERIFY(ctl->readyHint().contains("SYNC"));
        ctl->setDeck("a", "Away goal"); // a deck's shortcut is no control, and stays
        ctl->useReady();
        QCOMPARE(ctl->deckA(), QString("Away goal"));
        QCOMPARE(row("b.pfl").value("control").toString(), QString("Button 84, channel 2"));
        QCOMPARE(row("a.level").value("control").toString(), QString("Control 19, channel 1"));
        QCOMPARE(row("browse").value("control").toString(), QString("Control 64, channel 7"));
        // the pads: the shortcuts in their order
        QCOMPARE(row("pad:" + ctl->lanes()[0]).value("control").toString(), QString("Button 0, channel 8"));
        dev->press(0x90, 11, 127);
        QVERIFY(got("PLAY 1-50"));
        // no control is used twice, and all is understood
        const QJsonObject l = settings->layout();
        QCOMPARE(Controller::layoutOf(l)["controls"].toObject(), l["controls"].toObject());
    }

    void aLayoutKeepsTheMixersControls() {
        const QJsonObject l = Controller::layoutOf(QJsonDocument::fromJson(R"({"decks":{},"controls":{"bus:3.fader":"cc:0:2","bus:3.mute":"cc:0:50","master.fader":"bend:8","bus:0.fader":"cc:0:3","bus:x.mute":"cc:0:4","bus:3.level":"cc:0:5"},"follows":["master.fader","bus:3.mute","fly",7]})").object());
        QCOMPARE(l["controls"].toObject().keys(), QStringList({"bus:3.fader", "bus:3.mute", "master.fader"}));
        QCOMPARE(l["follows"].toArray(), QJsonArray({"master.fader"}));
    }

    void aLayoutIsKeptSavedAndLoaded() {
        ctl->setDeck("a", "Home goal");
        teach("a.play", 0x90, 11, 127);
        QCOMPARE(Controller::layoutOf(Control(settings->json()).layout())["controls"].toObject()["a.play"].toString(), QString("note:0:11"));
        const QUrl file = QUrl::fromLocalFile(dir.path() + "/layout.json");
        ctl->save(file);
        ctl->clear("a.play");
        ctl->setDeck("a", "");
        ctl->load(file);
        QCOMPARE(row("a.play").value("control").toString(), QString("Button 11, channel 1"));
        QCOMPARE(ctl->deckA(), QString("Home goal"));
        // no layout: nothing changes
        QFile bad(dir.path() + "/bad.json");
        QVERIFY(bad.open(QIODevice::WriteOnly));
        bad.write("{\"pads\":[]}");
        bad.close();
        ctl->load(QUrl::fromLocalFile(bad.fileName()));
        QCOMPARE(ctl->deckA(), QString("Home goal"));
        // what is not understood, and a control used twice, is left out
        const QJsonObject l = Controller::layoutOf(QJsonDocument::fromJson(R"({"decks":{"a":"X","c":"Y"},"controls":{"a.play":"note:0:200","b.play":"note:16:1","stop":"note:1:2","stopnow":"note:1:2","fly":"note:1:3","announce":"bend:4"}})").object());
        QCOMPARE(l["controls"].toObject().keys(), QStringList({"announce", "stop"}));
        QCOMPARE(l["decks"].toObject().keys(), QStringList({"a"}));
    }
};

QTEST_MAIN(TestController)
#include "tst_controller.moc"
