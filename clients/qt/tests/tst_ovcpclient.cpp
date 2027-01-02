// OvcpClient against a fake OVCP server: the line splitter, the framing, REQ matching, the state cache and
// reconnecting (DC-16).
#include "boxkeys.h"
#include "ovcpclient.h"
#include "ovcplog.h"
#include "ovcprules.h"
#include "ovcpline.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QRegularExpression>
#include <QSignalSpy>
#include <QSslCertificate>
#include <QSslServer>
#include <QTcpServer>
#include <QTcpSocket>
#include <QTemporaryDir>
#include <QTest>
#include <QTimer>

static const char *State = R"({"seq":0,"rev":3,"channels":{"1":{"mastervolume":1.0,"duck":1.0,"curve":"SQUARE","layers":{"20":{"name":"Break music","resume":true},"60":{"name":"Home goal","resume":false}}},"2":{"layers":{"10":{"name":"Crowd SFX","resume":false}}}},"match":{"score":{"home":0,"away":0},"events":[{"id":"0724-goal-TBY","type":"goal"}]},"session":{"name":null,"modified":false},"warning":null})";

/// How SHA-256 of OneKey's public half begins, as openssl says it.
static const char *OneIs = "ff462ff6";

/// Answers as ovdj-engine does, with what a test sets; `hold` keeps replies back until release().
class FakeOvcp : public QObject {
    Q_OBJECT
public:
    QTcpServer server;
    /// A box's encrypted port, after box().
    QSslServer secure;
    QList<QTcpSocket *> sockets;
    QStringList lines;
    /// Those of `lines` that came encrypted.
    QStringList encrypted;
    QStringList clips{"goals/rock-the-rink 95000", "\"pause/warm up\" 240000"};
    QStringList sessions{R"({"name":"Final 3","saved":1})"};
    /// STREAMING TRACKS: one JSON a line.
    QStringList tracks{R"({"clip":"spotify:track:aaa","title":"Rock The Rink","artist":"The Zambonis","length":200000})"};
    /// A server on another computer: what it asks for, whom it knows, whether this one is in, and closed after wrong PINs.
    QString pin, token;
    bool in = false, shut = false;
    /// The connection ends before the answer to this many PAIR; the PIN is spent, and who asks with the same REQ is told (#1024).
    int loses = 0;
    /// Every line is one that it cannot read, which it quotes back.
    bool quotes = false;
    QString lately;
    bool hold = false;
    /// No reply to PING: a server, or a way to it, that is gone without closing.
    bool pingSilent = false;
    QList<QPair<QTcpSocket *, QByteArray>> held;

    FakeOvcp() {
        take(&server);
        take(&secure);
    }
    void take(QTcpServer *from) {
        connect(from, &QTcpServer::pendingConnectionAvailable, this, [this, from] {
            while (QTcpSocket *s = from->nextPendingConnection()) {
                sockets << s;
                connect(s, &QTcpSocket::disconnected, this, [this, s] { sockets.removeAll(s); s->deleteLater(); });
                const auto read = [this, s] {
                    while (s->canReadLine())
                        answer(s, QString::fromUtf8(s->readLine()).trimmed());
                };
                connect(s, &QTcpSocket::readyRead, this, read);
                read(); // what came with the end of the handshake
            }
        });
    }
    ~FakeOvcp() override {
        // close the sockets before the server, which owns them
        const auto open = sockets;
        sockets.clear();
        for (QTcpSocket *s : open) {
            s->disconnect(this);
            s->abort();
            delete s;
        }
        server.close();
        secure.close();
    }
    /// It is a box, with this certificate, and says where it takes encrypted connections.
    bool box(const char *certificate, const char *key, const QHostAddress &at = QHostAddress::LocalHost, quint16 port = 0) {
        secure.setSslConfiguration(boxOf(certificate, key));
        return secure.isListening() || secure.listen(at, port);
    }
    bool listen(quint16 port = 0) { return server.listen(QHostAddress::LocalHost, port); }
    QString address() const { return QString("127.0.0.1:%1").arg(server.serverPort()); }
    void push(const QString &text) {
        for (QTcpSocket *s : sockets)
            s->write(text.toUtf8());
    }
    void release(bool reversed) {
        auto h = held;
        held.clear();
        if (reversed)
            std::reverse(h.begin(), h.end());
        for (auto &[s, data] : h)
            s->write(data);
    }
    void answer(QTcpSocket *s, const QString &line) {
        lines << line;
        if (qobject_cast<QSslSocket *>(s))
            encrypted << line;
        const QString says = secure.isListening() ? QString(",\"secure\":{\"ovcp\":%1,\"web\":443}").arg(secure.serverPort()) : QString();
        const QStringList w = line.split(' ');
        const QString res = w.value(0) == "REQ" ? "RES " + w.value(1) + " " : QString();
        const QString cmd = w.value(0) == "REQ" ? w.mid(2).join(' ') : line;
        QString out;
        if (quotes && cmd != "PING") { // as a line that it cannot read
            out = res + "400 ERROR\r\n" + cmd + "\r\n";
        } else if (cmd.startsWith("HELLO") && !pin.isEmpty()) { // as to another computer
            const bool known = !token.isEmpty() && cmd.endsWith(" TOKEN " + token);
            if (cmd.contains(" TOKEN ") && !known)
                out = res + "503 HELLO FAILED\r\n";
            else {
                in = known;
                out = res + "201 HELLO OK\r\n{\"server\":\"OV DJ 0.1\",\"access\":\"" + (known ? "full" : "none") + "\"" + says + "}\r\n";
            }
        } else if (cmd == "PAIR " + pin + " desktop-test" && !token.isEmpty() && w.value(1) != lately) {
            out = res + "403 PAIR ERROR\r\n"; // spent
        } else if (cmd == "PAIR " + pin + " desktop-test" && loses-- > 0) {
            token = "s3cret";
            lately = w.value(1);
            s->abort();
            return;
        } else if (cmd == "PAIR " + pin + " desktop-test") {
            in = true;
            token = "s3cret";
            out = res + "201 PAIR OK\r\n{\"name\":\"desktop-test\",\"token\":\"s3cret\",\"readonly\":false}\r\n";
        } else if (cmd == "PAIR")
            out = res + "201 PAIR OK\r\n{\"pin\":\"123456\",\"seconds\":130}\r\n";
        else if (cmd.startsWith("PAIR"))
            out = res + (shut ? "503 PAIR FAILED\r\n" : "403 PAIR ERROR\r\n");
        else if (!pin.isEmpty() && !in && !cmd.startsWith("PING"))
            out = res + "503 " + cmd.section(' ', 0, 0) + " FAILED\r\n";
        else if (cmd.startsWith("HELLO"))
            out = res + "201 HELLO OK\r\n{\"server\":\"OV DJ 0.1\",\"protocol\":\"0.1\"}\r\n";
        else if (cmd == "SUBSCRIBE")
            out = res + "201 SUBSCRIBE OK\r\n" + State + "\r\n";
        else if (cmd == "CLS")
            out = res + "200 CLS OK\r\n" + clips.join("\r\n") + (clips.isEmpty() ? "" : "\r\n") + "\r\n";
        else if (cmd == "SESSION LIST")
            out = res + "200 SESSION OK\r\n" + sessions.join("\r\n") + (sessions.isEmpty() ? "" : "\r\n") + "\r\n";
        else if (cmd.startsWith("PING") && pingSilent)
            return;
        else if (cmd.startsWith("PING"))
            out = res + "201 PING OK\r\nPONG" + cmd.mid(4) + "\r\n";
        else if (cmd == "STREAMING TRACKS")
            out = res + "200 STREAMING OK\r\n" + tracks.join("\r\n") + (tracks.isEmpty() ? "" : "\r\n") + "\r\n";
        else if (cmd.startsWith("STREAMING LINK"))
            out = res + "201 STREAMING OK\r\n" + R"([{"clip":"spotify:track:bbb","title":"Organ Fanfare","artist":"Blue Line Band","length":1000}])" + "\r\n";
        else if (cmd == "CINF goals/rock-the-rink")
            out = res + "201 CINF OK\r\n" + R"({"clip":"goals/rock-the-rink","title":"Rock the Rink","artist":null,"length":95000})" + "\r\n";
        else if (cmd.startsWith("SESSION SAVE"))
            out = res + "202 SESSION OK\r\n";
        else if (cmd == "PLYA")
            out = res + "400 ERROR\r\nPLYA\r\n";
        else
            out = res + "401 " + cmd.section(' ', 0, 0).toUpper() + " ERROR\r\n";
        if (hold && !cmd.startsWith("HELLO") && cmd != "SUBSCRIBE" && cmd != "CLS" && cmd != "SESSION LIST" && cmd != "STREAMING TRACKS")
            held << qMakePair(s, out.toUtf8());
        else
            s->write(out.toUtf8());
    }
};

class TestOvcpClient : public QObject {
    Q_OBJECT
    FakeOvcp *fake = nullptr;
    OvcpClient *client = nullptr;

    void ready() {
        QVERIFY(QTest::qWaitFor([&] { return client->connected() && !client->state().isEmpty() && !client->clips().isEmpty() && !client->sessions().isEmpty(); }, 3000));
    }

    /// `client` anew, for a box that is not on this computer.
    void toABox(const QString &address, const QString &file = {}) {
        delete client;
        client = new OvcpClient;
        client->setLate(30000);
        client->setName("desktop-test");
        client->setElsewhere();
        if (!file.isEmpty())
            client->setPairingFile(file);
        client->setAddress(address);
        client->start();
    }

private slots:
    void init() {
        fake = new FakeOvcp;
        QVERIFY(fake->listen());
        client = new OvcpClient;
        client->setLate(30000); // the server is in this program too: when a busy computer holds it up, neither is dead (#632)
        client->setName("desktop-test");
        client->setAddress(fake->address());
        client->start();
    }
    void cleanup() {
        delete client;
        delete fake;
    }

    void splitsAndQuotesAsTheServer() {
        // the cases of ovcp/src/line.rs
        QCOMPARE(OvcpLine::split("PLAY 1-60  goals/x"), QStringList({"PLAY", "1-60", "goals/x"}));
        QCOMPARE(OvcpLine::split(R"(HELLO 0.1 "bench tablet")"), QStringList({"HELLO", "0.1", "bench tablet"}));
        QCOMPARE(OvcpLine::split("X \"a \\\"b\\\" \\\\ c\\nd\""), QStringList({"X", "a \"b\" \\ c\nd"}));
        QCOMPARE(OvcpLine::split(R"(X "")"), QStringList({"X", ""}));
        bool ok = true;
        QCOMPARE(OvcpLine::split(R"(X "open)", &ok), QStringList({"X", "open"}));
        QVERIFY(!ok);
        QVERIFY(OvcpLine::split("   ").isEmpty());
        for (const QString p : {"plain", "with space", "q\"uote", "back\\slash", "new\nline", ""})
            QCOMPARE(OvcpLine::split(OvcpLine::quote(p)), QStringList({p}));
        QVERIFY(OvcpLine::validReq("a-B_9"));
        QVERIFY(!OvcpLine::validReq(""));
        QVERIFY(!OvcpLine::validReq(QString(33, 'x')));
        QVERIFY(!OvcpLine::validReq("bad!id"));
    }

    void framesRepliesListsAndEvents() {
        OvcpFramer f;
        OvcpMessage m;
        QVERIFY(!f.feed("201 PING OK", &m));
        QVERIFY(f.feed("PONG", &m));
        QCOMPARE(m.kind, OvcpMessage::Reply);
        QCOMPARE(m.code, 201);
        QCOMPARE(m.name, "PING");
        QCOMPARE(m.body, QStringList({"PONG"}));

        QVERIFY(!f.feed("RES q7 200 CLS OK", &m));
        QVERIFY(!f.feed("goals/a 10000", &m));
        QVERIFY(!f.feed("goals/b 10000", &m));
        QVERIFY(f.feed("", &m));
        QCOMPARE(m.req, "q7");
        QCOMPARE(m.head, "200 CLS OK");
        QCOMPARE(m.body, QStringList({"goals/a 10000", "goals/b 10000"}));

        QVERIFY(!f.feed("200 LANE OK", &m));
        QVERIFY(f.feed("", &m));
        QVERIFY(m.body.isEmpty());

        QVERIFY(f.feed("RES q2 202 LOADBG OK", &m));
        QCOMPARE(m.req, "q2");
        QCOMPARE(m.code, 202);
        QCOMPARE(m.name, "LOADBG");

        QVERIFY(!f.feed("101 PLAY", &m));
        QVERIFY(f.feed(R"({"seq":3,"layer":"1-60","clip":"goals/a"})", &m));
        QCOMPARE(m.kind, OvcpMessage::Event);
        QCOMPARE(m.name, "PLAY");
        QCOMPARE(m.json().value("layer").toString(), "1-60");

        // 400 echoes the line it did not understand
        QVERIFY(!f.feed("RES x 400 ERROR", &m));
        QVERIFY(f.feed("PLYA 1-60", &m));
        QCOMPARE(m.code, 400);
        QCOMPARE(m.name, "");
        QCOMPARE(m.body, QStringList({"PLYA 1-60"}));
        QVERIFY(!m.ok());

        QVERIFY(f.feed("403 HELLO ERROR", &m));
        QCOMPARE(m.name, "HELLO");
        QVERIFY(f.feed("500 SESSION FAILED", &m));
        QCOMPARE(m.code, 500);

        QVERIFY(f.feed("what is this", &m));
        QCOMPARE(m.kind, OvcpMessage::Stray);
    }

    void readsAddresses() {
        QString host;
        quint16 port = 0;
        QVERIFY(Util::parseAddress("nuc.local", &host, &port));
        QCOMPARE(host, "nuc.local");
        QCOMPARE(port, 5270);
        QVERIFY(Util::parseAddress(" 192.168.1.10:6000 ", &host, &port));
        QCOMPARE(host, "192.168.1.10");
        QCOMPARE(port, 6000);
        QVERIFY(!Util::parseAddress(""));
        QVERIFY(!Util::parseAddress("host:0"));
        QVERIFY(!Util::parseAddress("host:99999"));
        QVERIFY(!Util::parseAddress("tcp://host:5270"));
        QVERIFY(OvcpClient::defaultName().startsWith("desktop-"));
        QCOMPARE(OvcpLine::quote(OvcpClient::defaultName()), OvcpClient::defaultName()); // one word
    }

    void reqIdsAreNeverReused() {
        const QString a = client->nextReq(), b = client->nextReq();
        QVERIFY(a != b);
        QVERIFY(OvcpLine::validReq(a));
        QTest::qWait(5);
        OvcpClient later;
        // another start: another prefix, so the server's remembered replies are never hit
        QVERIFY(later.nextReq().section('-', 0, 0) != a.section('-', 0, 0));
    }

    void saysHelloSubscribesAndCaches() {
        ready();
        QCOMPARE(fake->lines.value(0).section(' ', 2), "HELLO 0.1 desktop-test");
        QCOMPARE(fake->lines.value(1).section(' ', 2), "SUBSCRIBE");
        for (const QString &l : fake->lines)
            QVERIFY2(l.startsWith("REQ ") && OvcpLine::validReq(l.section(' ', 1, 1)), qPrintable(l));
        QVERIFY(!client->state().contains("seq"));
        const auto lanes = client->lanes();
        QCOMPARE(lanes.size(), 3);
        QCOMPARE(lanes[0].address, "1-20");
        QCOMPARE(lanes[1].address, "1-60");
        QCOMPARE(lanes[1].name, "Home goal");
        QCOMPARE(lanes[2].address, "2-10");
        QCOMPARE(client->channels(), QStringList({"1", "2"}));
        QCOMPARE(client->clips(), QStringList({"goals/rock-the-rink", "pause/warm up"}));
        // whoever shows a cover hears that the files are known, also without a streaming track (DC-52)
        QCOMPARE(client->trackArt("goals/rock-the-rink"), "clip:goals/rock-the-rink");
        QVERIFY(client->tracksRev() > 0);
        QCOMPARE(client->sessions(), QStringList({"Final 3"}));
        QCOMPARE(client->matchEvents().value(0).first, "0724-goal-TBY");
    }

    void repliesFindTheirCommands() {
        ready();
        fake->hold = true;
        QString first, second;
        const QString a = client->request("PING one", [&](const OvcpMessage &m) { first = m.body.value(0); });
        const QString b = client->request("PING two", [&](const OvcpMessage &m) { second = m.body.value(0); });
        QVERIFY(QTest::qWaitFor([&] { return fake->held.size() == 2; }, 2000));
        fake->push("101 TIME\r\n{\"seq\":1,\"layer\":\"1-60\",\"position\":1000}\r\n");
        fake->release(true); // the other way round
        QVERIFY(QTest::qWaitFor([&] { return !first.isEmpty() && !second.isEmpty(); }, 2000));
        QCOMPARE(first, "PONG one");
        QCOMPARE(second, "PONG two");
        QVERIFY(a != b);
    }

    /// DC-92, #878: a Wi-Fi password is not in the terminal, whatever the network is called.
    void aWifiPasswordIsNotShown() {
        ready();
        QSignalSpy sent(client, &OvcpClient::sentLine);
        const QList<QStringList> lines = {{"NETWORK JOIN Arena \"rink-pass-1\"", "NETWORK JOIN Arena …"},
                                          {"NETWORK JOIN \"The \\\"old\\\" rink\" rink-pass-1 COUNTRY SE", "NETWORK JOIN \"The \\\"old\\\" rink\" …"},
                                          {"network own \"OV DJ 1\" COUNTRY-road", "network own \"OV DJ 1\" …"},
                                          {"NETWORK JOIN \"Open Arena\" COUNTRY SE", "NETWORK JOIN \"Open Arena\" COUNTRY SE"},
                                          {"NETWORK JOIN \"Open Arena\"", "NETWORK JOIN \"Open Arena\""},
                                          {"NETWORK JOIN \"Arena rink-pass-1", "NETWORK JOIN …"}, {"NETWORK OWN \"OV DJ\"rink-pass-1", "NETWORK OWN …"},
                                          {"NETWORK JOIN Are\"na rink-pass-1", "NETWORK JOIN …"},
                                          {"NETWORK OWN", "NETWORK OWN"}, {"NETWORK", "NETWORK"}};
        for (const QStringList &l : lines) {
            client->request(l[0]);
            QCOMPARE(sent.last().value(0).toString(), l[1]);
        }
        QTRY_VERIFY(fake->lines.join('\n').contains("NETWORK JOIN Arena \"rink-pass-1\"")); // Engine gets it
    }

    void sendsAlineWithItsOwnTagAsIs() {
        ready();
        QSignalSpy sent(client, &OvcpClient::sentLine);
        QSignalSpy got(client, &OvcpClient::received);
        QCOMPARE(client->send("REQ mine PING"), "mine");
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.last() == "REQ mine PING"; }, 2000));
        QCOMPARE(sent.first().value(0).toString(), "PING");
        QCOMPARE(sent.first().value(1).toString(), "mine");
        QVERIFY(QTest::qWaitFor([&] { return !got.isEmpty(); }, 2000));
        const auto m = got.last().value(0).value<OvcpMessage>();
        QCOMPARE(m.req, "mine");
        QCOMPARE(m.head, "201 PING OK");
        QVERIFY(client->send("   ").isEmpty());
    }

    void eventsKeepTheCacheUpToDate() {
        ready();
        QSignalSpy changed(client, &OvcpClient::stateChanged);
        fake->push("101 LANE\r\n{\"seq\":2,\"rev\":4,\"layer\":\"1-35\",\"name\":\"Big save\",\"resume\":true,\"volume\":1.0}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->lanes().size() == 4; }, 2000));
        QCOMPARE(client->lanes()[1].address, "1-35");
        QCOMPARE(client->lanes()[1].name, "Big save");
        fake->push("101 LANE\r\n{\"seq\":3,\"layer\":\"1-35\",\"name\":\"Great save\"}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->lanes()[1].name == "Great save"; }, 2000));
        // the pause before a song that starts by itself (#98): Fade out reaches it
        auto pause = [&] { return client->state()["channels"].toObject()["1"].toObject()["layers"].toObject()["35"].toObject().contains("delay"); };
        fake->push("101 DELAY\r\n{\"seq\":3,\"layer\":\"1-35\",\"delay\":500}\r\n");
        QTRY_VERIFY(pause());
        QVERIFY(OvcpRules::stoppableLanes(client->state()["channels"].toObject()).contains("1-35"));
        fake->push("101 DELAY\r\n{\"seq\":3,\"layer\":\"1-35\",\"delay\":null}\r\n");
        QTRY_VERIFY(!pause());
        fake->push("101 LANE\r\n{\"seq\":4,\"layer\":\"1-20\",\"removed\":true}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->lanes().size() == 3; }, 2000));
        QCOMPARE(client->lanes()[0].address, "1-35");

        fake->push("101 MATCH\r\n{\"seq\":5,\"id\":\"1200-penalty-HAM\",\"type\":\"penalty\"}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->matchEvents().size() == 2; }, 2000));
        fake->push("101 MATCH\r\n{\"seq\":6,\"id\":\"0724-goal-TBY\",\"removed\":true}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->matchEvents().size() == 1; }, 2000));
        QCOMPARE(client->matchEvents()[0].first, "1200-penalty-HAM");
        fake->push("101 MATCHINFO\r\n{\"seq\":7,\"score\":{\"home\":1,\"away\":0}}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->state()["match"].toObject()["score"].toObject()["home"].toInt() == 1; }, 2000));
        QCOMPARE(client->matchEvents().size(), 1);
        fake->push("101 STREAMING\r\n{\"seq\":8,\"rev\":9,\"service\":\"spotify\",\"state\":\"ready\",\"user\":\"x\"}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->state()["streaming"].toObject()["spotify"].toObject()["state"].toString() == "ready"; }, 2000));
        QVERIFY(changed.size() >= 7);

        // new clips and sessions are asked for again
        fake->clips << "goals/new 1000";
        fake->push("101 MEDIA\r\n{\"seq\":8,\"added\":[\"goals/new\"],\"removed\":[],\"renamed\":[]}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->clips().contains("goals/new"); }, 2000));
        fake->sessions << R"({"name":"Cup","saved":2})";
        client->send("SESSION SAVE Cup");
        QVERIFY(QTest::qWaitFor([&] { return client->sessions().contains("Cup"); }, 2000));
    }

    // The titles of streaming tracks (#42, DC-36): the server's list at connect, a link's tracks, CINF, and the
    // list again when an event names a track not known yet (once per track).
    void learnsTrackTitles() {
        ready();
        QVERIFY(QTest::qWaitFor([&] { return client->tracks().size() == 1; }, 2000));
        QCOMPARE(client->tracks()[0].title, "Rock The Rink");
        QCOMPARE(client->tracks()[0].artist, "The Zambonis");
        client->send("STREAMING LINK https://open.spotify.com/album/x");
        QVERIFY(QTest::qWaitFor([&] { return client->tracks().size() == 2; }, 2000));
        QCOMPARE(client->tracks()[0].clip, "spotify:track:bbb"); // by title
        client->send("CINF goals/rock-the-rink");
        QVERIFY(QTest::qWaitFor([&] { return client->tracks().size() == 3; }, 2000));
        QCOMPARE(client->tracks()[1].clip, "goals/rock-the-rink");
        QCOMPARE(client->tracks()[1].artist, "");
        const auto asked = [&] { return fake->lines.filter(" STREAMING TRACKS").size(); };
        QCOMPARE(asked(), 1);
        // another screen cued a track this one has not seen
        fake->tracks << R"({"clip":"spotify:track:ccc","title":"Zamboni Waltz","artist":"Ice Crew","length":1000})";
        fake->push("101 LOADBG\r\n{\"seq\":9,\"layer\":\"1-60\",\"clip\":\"spotify:track:ccc\",\"seek\":0}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->tracks().size() == 4; }, 2000));
        QCOMPARE(asked(), 2);
        // known now, or files: not asked again
        fake->push("101 WAITING\r\n{\"seq\":10,\"layer\":\"1-60\",\"waiting\":[{\"clip\":\"spotify:track:ccc\"}],\"played\":[{\"clip\":\"goals/x\"}]}\r\n");
        // one the server does not know either: asked once only
        fake->push("101 PLAY\r\n{\"seq\":11,\"layer\":\"1-60\",\"clip\":\"spotify:track:ddd\"}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return asked() == 3; }, 2000));
        fake->push("101 PLAY\r\n{\"seq\":12,\"layer\":\"1-60\",\"clip\":\"spotify:track:ddd\"}\r\n");
        client->send("PING");
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.last().endsWith("PING"); }, 2000));
        QCOMPARE(asked(), 3);
        QCOMPARE(client->tracks().size(), 4);
    }

    // Requirements: DC-52, SP-13. A streaming track's cover (#82): from the list, and the list again when a MEDIA event
    // names a streaming track (its cover was found later); files in MEDIA only ask CLS.
    void learnsTrackCovers() {
        ready();
        QVERIFY(QTest::qWaitFor([&] { return client->tracks().size() == 1; }, 2000));
        const QString clip = client->tracks()[0].clip;
        QCOMPARE(client->trackArt(clip), "");
        const int rev = client->tracksRev();
        const auto asked = [&] { return fake->lines.filter(" STREAMING TRACKS").size(); };
        fake->push("101 MEDIA\r\n{\"seq\":9,\"added\":[\"goals/new\"],\"removed\":[],\"renamed\":[]}\r\n");
        // the client has heard of it when it asks for the clips again; what it asks because of it comes before this PING
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.filter(" CLS").size() == 2; }, 2000));
        const QString ping = "REQ " + client->send("PING") + " PING";
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.contains(ping); }, 2000));
        QCOMPARE(asked(), 1);
        fake->tracks.first().replace("}", ",\"art\":\"https://i.scdn.co/image/x\"}");
        fake->push(QString("101 MEDIA\r\n{\"seq\":10,\"added\":[\"") + clip + "\"],\"removed\":[],\"renamed\":[]}\r\n");
        QVERIFY(QTest::qWaitFor([&] { return client->trackArt(clip) == "https://i.scdn.co/image/x"; }, 2000));
        QCOMPARE(asked(), 2);
        QVERIFY(client->tracksRev() > rev);
    }

    void reconnectsByItself() {
        ready();
        QSignalSpy conn(client, &OvcpClient::connectedChanged);
        const quint16 port = fake->server.serverPort();
        delete fake;
        fake = nullptr;
        QVERIFY(QTest::qWaitFor([&] { return !client->connected(); }, 2000));
        QVERIFY(client->send("PING").isEmpty()); // not sent while away
        fake = new FakeOvcp;
        QVERIFY(fake->listen(port));
        QVERIFY(QTest::qWaitFor([&] { return client->connected(); }, 8000));
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.size() >= 2; }, 2000));
        QCOMPARE(fake->lines.value(0).section(' ', 2), "HELLO 0.1 desktop-test");
    }

    /// DC-92: a server on another computer lets this one in after its PIN, and knows it from then on.
    void pairsWithAServerOnAnotherComputer() {
        delete client;
        fake->lines.clear();
        fake->pin = "654321";
        QTemporaryDir dir;
        const QString file = dir.filePath("ovdj-desktop/paired.json");
        const auto start = [&] {
            client = new OvcpClient;
            client->setName("desktop-test");
            client->setPairingFile(file);
            client->setAddress(fake->address());
        };
        start();
        QSignalSpy sent(client, &OvcpClient::sentLine);
        QSignalSpy got(client, &OvcpClient::received);
        client->start();
        QTRY_COMPARE(client->access(), "none");
        // nothing it would be refused is asked
        QCOMPARE(fake->lines.size(), 1);
        client->pair("12");
        QVERIFY(client->pairError().contains("6 digits"));
        QCOMPARE(fake->lines.size(), 1);
        // each wrong one is told of, also for the same reason (#732)
        QSignalSpy refused(client, &OvcpClient::pairRefused);
        client->pair("111111");
        QTRY_VERIFY(client->pairError().contains("Wrong PIN"));
        client->pair("111113");
        QTRY_COMPARE(refused.size(), 2);
        QVERIFY(!client->pairClosed());
        fake->shut = true;
        client->setPairWait(200);
        client->pair("111112");
        QTRY_VERIFY(client->pairError().contains("Too many"));
        QVERIFY(client->pairClosed());
        QTRY_VERIFY(!client->pairClosed());
        QCOMPARE(client->before(), ""); // no server has let it in
        QVERIFY(!client->paired());
        client->pair("654 321");
        QTRY_COMPARE(client->access(), "full");
        QVERIFY(client->pairError().isEmpty());
        QCOMPARE(client->before(), client->address());
        ready();
        QCOMPARE(client->token(), "s3cret");
#ifndef Q_OS_WIN // there the user's own folder is what keeps it private; Qt sees no more than read-only or not
        QCOMPARE(QFile::permissions(file) & (QFile::ReadGroup | QFile::ReadOther | QFile::WriteGroup | QFile::WriteOther), QFile::Permissions());
#endif
        // the next start: no PIN
        delete client;
        start();
        QSignalSpy sent2(client, &OvcpClient::sentLine);
        client->start();
        ready();
        QVERIFY(fake->lines.last(8).join('\n').contains("HELLO 0.1 desktop-test TOKEN s3cret"));
        // the token is nowhere to be read
        for (const QSignalSpy *s : {&sent, &sent2})
            for (const auto &l : *s)
                QVERIFY(!l.value(0).toString().contains("s3cret"));
        for (const auto &m : got)
            QVERIFY(!m.value(0).value<OvcpMessage>().body.join(' ').contains("s3cret"));
        // another server is not told it
        FakeOvcp other;
        QVERIFY(other.listen());
        other.pin = "1";
        client->setAddress(other.address());
        QTRY_COMPARE(client->access(), "none");
        QVERIFY(!other.lines.join('\n').contains("TOKEN"));
        // forgotten there: asked again
        fake->token = "new";
        client->setAddress(fake->address());
        QTRY_VERIFY(fake->lines.last().endsWith("HELLO 0.1 desktop-test"));
        QTRY_COMPARE(client->access(), "none");
        QVERIFY(!client->paired());
        // before `other`, which is on the stack
        delete std::exchange(client, nullptr);
    }

    /// DC-201 (#1044): Engine let it in, and the connection ended before it heard: it asks the same again, and is in.
    void isInAlsoWhenTheAnswerToItsPinIsLost() {
        delete client;
        client = new OvcpClient;
        client->setName("desktop-test");
        fake->lines.clear();
        fake->pin = "654321";
        client->setAddress(fake->address());
        client->start();
        QTRY_COMPARE(client->access(), "none");
        QSignalSpy refused(client, &OvcpClient::pairRefused);
        fake->loses = 2; // and once more
        client->pair("654321");
        QTRY_COMPARE_WITH_TIMEOUT(client->access(), "full", 15000);
        QCOMPARE(client->token(), "s3cret");
        QCOMPARE(refused.size(), 0);
        const QStringList asked = fake->lines.filter(" PAIR 654321 ");
        QCOMPARE(asked.size(), 3);
        QCOMPARE(QSet<QString>(asked.begin(), asked.end()).size(), 1);
        QVERIFY(QRegularExpression("^REQ [0-9a-f]{32} ").match(asked.first()).hasMatch());

        // a wrong one is answered once, and not asked again on the next connection
        client->unpair();
        fake->token.clear();
        QTRY_VERIFY(!client->paired());
        fake->sockets.first()->abort();
        QTRY_COMPARE_WITH_TIMEOUT(client->access(), "none", 15000);
        client->pair("111111");
        QTRY_COMPARE(refused.size(), 1);
        const auto hellos = [&] { return fake->lines.filter(" HELLO ").size(); };
        const auto before = hellos();
        fake->sockets.first()->abort();
        QTRY_COMPARE_WITH_TIMEOUT(hellos(), before + 1, 15000);
        QTRY_COMPARE(client->access(), "none");
        QTest::qWait(200);
        QCOMPARE(fake->lines.filter(" PAIR 111111 ").size(), 1);
    }

    /// DC-201: the same PIN written once more while it is asked again, and the answer is lost twice.
    void thePinWrittenAgainIsTheSameQuestion() {
        delete client;
        client = new OvcpClient;
        client->setName("desktop-test");
        fake->lines.clear();
        fake->pin = "654321";
        client->setAddress(fake->address());
        client->start();
        QTRY_COMPARE(client->access(), "none");
        QSignalSpy refused(client, &OvcpClient::pairRefused);
        int again = 0;
        connect(client, &OvcpClient::accessChanged, client, [&] {
            if (client->access() == "none" && fake->loses == 1 && !again++)
                QTimer::singleShot(0, client, [&] { client->pair("654 321"); });
        });
        fake->loses = 2;
        client->pair("654321");
        QTRY_COMPARE_WITH_TIMEOUT(client->access(), "full", 15000);
        QCOMPARE(again, 1);
        QTest::qWait(200);
        QCOMPARE(refused.size(), 0);
        const QStringList asked = fake->lines.filter(" PAIR 654321 ");
        QCOMPARE(asked.size(), 3);
        QCOMPARE(QSet<QString>(asked.begin(), asked.end()).size(), 1);
    }

    /// DC-201: also as somebody may write it, and when Engine quotes the line back.
    void noPinIsInTheTerminal() {
        ready();
        OvcpLog log;
        log.attach(client);
        QSignalSpy got(client, &OvcpClient::received);
        const QStringList pins = {"PAIR 135791 x", "PAIR \"135791\" x", "REQ a-1 pair 135791 x", "REQ bad!id PAIR 135791 x", "REQ \"b d\" PAIR 135791 x", "PAIR K7QM2XWD9RTB4HNC x",
                                  "PAIR \"135791 x", "PAIR 135\"791\" x", "\"PAIR\" 135791 x", "PA\\IR 135791 x", "PAIR 135 791 x", "PAIR 135791"};
        const QStringList others = {"PAIR PASSWORD 135791 x", "\"PAIR\" \"PASSWORD\" 135791 x", "REQ bad!id PASSWORD 135791", "PASSWORD \"135791", "HELLO 0.1 x \"TOKEN\" 135791",
                                    "REQ bad!id USER ADD Vera DJ 135791"};
        for (const QString &l : pins + others) {
            fake->quotes = true;
            const auto before = got.size();
            client->send(l);
            QTRY_VERIFY(got.size() > before);
            QVERIFY2(got.last().value(0).value<OvcpMessage>().body.value(0).contains(QRegularExpression("135|K7QM")), "the fake quotes the line");
        }
        fake->quotes = false;
        int lines = 0;
        for (int i = 0; i < log.rowCount(); ++i) {
            const QString row = log.entry(i).head + '\n' + log.entry(i).body.join('\n');
            QVERIFY2(!row.contains(QRegularExpression("135|791|K7QM")), qPrintable(row));
            lines += row.contains("…") ? 1 : 0;
        }
        QCOMPARE(lines, 2 * (pins + others).size());
        for (const char *l : {"PAIR", "PAIR ROLE DJ", "PAIR LINK READONLY", "PASSWORD NONE", "PLAY \"1-60\" \"goals/x", "MATCH SET PERIOD 2"})
            QCOMPARE(OvcpLine::shown(l), QString(l));
    }

    /// DC-201, SEC-36: another one answers on the next connection, with a key of its own: it does not get the PIN.
    void aPinIsNotAskedAgainOfABoxWithAnotherKey() {
        fake->pin = "123456";
        QVERIFY(fake->box(One, OneKey));
        toABox(fake->address());
        QTRY_COMPARE(client->access(), QString("none"));
        QSignalSpy sent(client, &OvcpClient::sentLine);
        // the same box gets it again
        fake->loses = 1;
        client->pair("123456");
        QTRY_COMPARE_WITH_TIMEOUT(client->access(), QString("full"), 15000);
        QCOMPARE(fake->lines.filter(" PAIR 123456 ").size(), 2);
        for (const auto &l : sent)
            QVERIFY2(!l.value(0).toString().contains("123456"), "nor is it in the terminal");
        QVERIFY(sent.first().value(0).toString().startsWith("PAIR …"));

        fake->token.clear();
        toABox(fake->address());
        QTRY_COMPARE(client->access(), QString("none"));
        fake->lines.clear();
        fake->loses = 1;
        QVERIFY(fake->box(Other, OtherKey)); // for the connections from now on
        client->pair("123456");
        const auto hellos = [&] { return fake->lines.filter(" HELLO ").size(); };
        QTRY_VERIFY_WITH_TIMEOUT(hellos() >= 1, 15000);
        QTRY_COMPARE(client->access(), QString("none"));
        QTest::qWait(500);
        QCOMPARE(fake->lines.filter(" PAIR 123456 ").size(), 1);
        QVERIFY(!client->paired());
    }

    /// DC-93: the PIN for another screen.
    void showsThePin() {
        ready();
        client->askPin();
        QTRY_COMPARE(client->pin().value("pin").toString(), "123456");
        QCOMPARE(client->pin().value("minutes").toInt(), 3);
        client->hidePin();
        QVERIFY(client->pin().isEmpty());
    }

    void pingsSoTheServerKeepsTheConnection() {
        ready();
        QSignalSpy conn(client, &OvcpClient::connectedChanged);
        QSignalSpy sent(client, &OvcpClient::sentLine);
        QSignalSpy got(client, &OvcpClient::received);
        client->setKeepalive(100, 1000);
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.filter(QRegularExpression(" PING$")).size() >= 3; }, 3000));
        QVERIFY(conn.isEmpty());
        QVERIFY(client->connected());
        // marked, so the terminal can hide them
        QVERIFY(sent.first().value(2).toBool());
        QVERIFY(QTest::qWaitFor([&] { return !got.isEmpty(); }, 2000));
        QVERIFY(got.first().value(0).value<OvcpMessage>().keepalive);
        // a PING typed is not one
        client->send("PING");
        QVERIFY(!sent.last().value(2).toBool());
    }

    void aPingWithoutReplyDropsTheConnection() {
        ready();
        QSignalSpy notice(client, &OvcpClient::notice);
        fake->pingSilent = true;
        client->setKeepalive(100, 400);
        // dropped, connected again, HELLO and SUBSCRIBE again
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.filter(QRegularExpression(" HELLO 0.1 desktop-test$")).size() >= 2; }, 5000));
        QVERIFY(QTest::qWaitFor([&] { return fake->lines.filter(QRegularExpression(" SUBSCRIBE$")).size() >= 2; }, 2000));
        QVERIFY(QTest::qWaitFor([&] { return client->connected(); }, 2000));
        bool told = false;
        for (const auto &n : notice)
            told = told || n.value(0).toString().startsWith("no reply from");
        QVERIFY(told);
    }

    /// The network goes, and a goal is pressed: it is not to come when the network is back (#608). Requirements: DC-181.
    void aPressThatDoesNotGetThroughIsThrownAway() {
        ready();
        client->setLate(600);
        QSignalSpy conn(client, &OvcpClient::connectedChanged);
        // a reply that takes its time is no dead connection: the PING after it is answered
        fake->hold = true;
        client->request("PLAY 1-10");
        QVERIFY(QTest::qWaitFor([&] { return !fake->held.isEmpty(); }, 2000));
        fake->hold = false;
        QTest::qWait(1500);
        QVERIFY(conn.isEmpty());
        fake->release(false);
        // the server reads nothing more: what is pressed waits on the way
        QTcpSocket *s = fake->sockets.first();
        s->disconnect(fake);
        client->request("PLAY 1-60");
        QElapsedTimer t;
        t.start();
        QVERIFY(QTest::qWaitFor([&] { return !conn.isEmpty(); }, 3000));
        QVERIFY2(t.elapsed() >= 550 && t.elapsed() < 1200, qPrintable(QString::number(t.elapsed())));
        QVERIFY(!client->connected() || conn.size() >= 2);
        // and it connects again by itself
        QVERIFY(QTest::qWaitFor([&] { return client->connected(); }, 3000));
    }

    void followsANewAddress() {
        ready();
        FakeOvcp other;
        QVERIFY(other.listen());
        client->setAddress(other.address());
        QCOMPARE(client->address(), other.address());
        QVERIFY(QTest::qWaitFor([&] { return client->connected() && !other.lines.isEmpty(); }, 5000));
        client->setAddress("not an address:x");
        QCOMPARE(client->address(), other.address());
    }

    // --- a box is spoken to encrypted, and only with the key it had (#664) ---

    void aCertificatesKeyIsTheSameWhenItIsRenewed() {
        const auto key = [](const char *pem) { return OvcpClient::keyOf(QSslCertificate(QByteArray(pem)).toDer()); };
        QCOMPARE(key(One).size(), 64);
        QCOMPARE(key(Renewed), key(One));
        QVERIFY(key(Other) != key(One));
        QVERIFY(key(One).startsWith(OneIs));
        const QByteArray der = QSslCertificate(QByteArray(One)).toDer();
        for (qsizetype n = 0; n < 200; ++n) // cut short: no key, and no crash
            QCOMPARE(OvcpClient::keyOf(der.first(n)), QString());
    }

    void aBoxGetsNoPinOrTokenInPlainText() {
        QTemporaryDir dir;
        const QString file = dir.filePath("paired.json");
        fake->pin = "123456";
        QVERIFY(fake->box(One, OneKey));
        fake->lines.clear();
        toABox(fake->address(), file);
        // it says in its HELLO that it is a box: Desktop turns to the encrypted port before it asks for the PIN
        QTRY_COMPARE(client->access(), QString("none"));
        QVERIFY(client->key().startsWith(OneIs));
        client->pair("123456");
        QTRY_COMPARE(client->access(), QString("full"));
        QCOMPARE(client->token(), QString("s3cret"));
        QVERIFY(fake->encrypted.join('\n').contains("PAIR 123456"));
        QStringList plain = fake->lines;
        for (const QString &l : std::as_const(fake->encrypted))
            plain.removeOne(l);
        QCOMPARE(plain.size(), 1); // the first HELLO
        QVERIFY(!plain.first().contains("TOKEN"));

        // the next time it is encrypted from the first word, also with a certificate made anew
        QVERIFY(fake->box(Renewed, OneKey));
        fake->lines.clear();
        fake->encrypted.clear();
        toABox(fake->address(), file);
        QTRY_COMPARE(client->access(), QString("full"));
        QCOMPARE(fake->lines, fake->encrypted);
        QVERIFY(!client->stranger());
    }

    void withAnotherKeyNothingIsSent() {
        QTemporaryDir dir;
        const QString file = dir.filePath("paired.json");
        fake->pin = "123456";
        QVERIFY(fake->box(One, OneKey));
        toABox(fake->address(), file);
        QTRY_COMPARE(client->access(), QString("none"));
        client->pair("123456");
        QTRY_COMPARE(client->access(), QString("full"));

        QVERIFY(fake->box(Other, OtherKey));
        delete client;
        client = nullptr;
        QTRY_VERIFY(fake->sockets.isEmpty()); // what the paired one said last has been read
        fake->lines.clear();
        toABox(fake->address(), file);
        QTRY_VERIFY(client->stranger());
        QTest::qWait(1200); // it tries again, and still says nothing, nor in plain text
        QVERIFY(client->stranger());
        QVERIFY(!client->connected());
        QCOMPARE(fake->lines, QStringList());

        // it was wiped: pair again, encrypted
        fake->token.clear();
        fake->encrypted.clear();
        client->acceptStranger();
        QVERIFY(!client->stranger());
        QTRY_COMPARE(client->access(), QString("none"));
        QVERIFY(!client->key().startsWith(OneIs));
        client->pair("123456");
        QTRY_COMPARE(client->access(), QString("full"));
        QCOMPARE(fake->lines, fake->encrypted);
    }

    void aBoxThatForgotThisComputerIsStillTheSame() {
        fake->pin = "123456";
        QVERIFY(fake->box(One, OneKey));
        toABox(fake->address());
        QTRY_COMPARE(client->access(), QString("none"));
        client->pair("123456");
        QTRY_COMPARE(client->access(), QString("full"));
        fake->token = "another";
        fake->in = false;
        client->setAddress("127.0.0.1:1");
        client->setAddress(fake->address());
        QTRY_COMPARE(client->access(), QString("none"));
        QVERIFY(!client->paired());
        // the key is remembered still
        QVERIFY(fake->box(Other, OtherKey));
        client->setAddress("127.0.0.1:1");
        client->setAddress(fake->address());
        QTRY_VERIFY(client->stranger());
    }

    void triesTheEncryptedPortFirst() {
        const QHostAddress there("127.0.0.77");
        FakeOvcp box;
        box.pin = "123456";
        if (!box.server.listen(there, 5270) || !box.box(One, OneKey, there, 5273))
            QSKIP("127.0.0.77 is taken");
        toABox("127.0.0.77");
        QTRY_COMPARE(client->access(), QString("none"));
        QCOMPARE(box.lines, box.encrypted);
    }

    void anEngineThatIsNoBoxIsSpokenToAsBefore() {
        const QHostAddress there("127.0.0.78");
        FakeOvcp pc;
        if (!pc.server.listen(there, 5270))
            QSKIP("127.0.0.78 is taken");
        toABox("127.0.0.78");
        QTRY_VERIFY(client->connected());
        QTRY_VERIFY(!client->state().isEmpty());
        QCOMPARE(client->key(), QString());
    }
};

QTEST_GUILESS_MAIN(TestOvcpClient)
#include "tst_ovcpclient.moc"
