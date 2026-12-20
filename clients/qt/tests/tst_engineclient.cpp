// EngineClient against a fake engine: what it shows from the engine's messages, and the commands it sends (DC-02, DC-14).
#include "engineclient.h"

#include <QFile>
#include <functional>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSignalSpy>
#include <QTest>
#include <QWebSocket>
#include <QWebSocketServer>

class FakeEngine : public QObject {
    Q_OBJECT
public:
    QWebSocketServer server{"fake", QWebSocketServer::NonSecureMode};
    QList<QWebSocket *> clients;
    QList<QJsonObject> received;
    QString state;
    int protocol = 1;

    FakeEngine() {
        QFile f(FIXTURES "/state.json");
        f.open(QIODevice::ReadOnly);
        state = QString::fromUtf8(f.readAll());
        connect(&server, &QWebSocketServer::newConnection, this, [this] {
            QWebSocket *ws = server.nextPendingConnection();
            clients << ws;
            connect(ws, &QWebSocket::textMessageReceived, this, [this](const QString &m) { received << QJsonDocument::fromJson(m.toUtf8()).object(); });
            connect(ws, &QWebSocket::disconnected, this, [this, ws] { clients.removeAll(ws); ws->deleteLater(); });
            ws->sendTextMessage(QString(R"({"type":"hello","protocol":%1,"engine":"9.9.9"})").arg(protocol));
            ws->sendTextMessage(state);
            ws->sendTextMessage(R"({"type":"sessions","list":[{"name":"Demo","saved":1766150000,"home":"Norrby Lynx","away":"Hammarvik","tracks":5}]})");
            ws->sendTextMessage(R"({"type":"deck","connected":false,"skin":"lcars","brightness":70,"keys":[{"label":"Home goal","sub":"Top Shelf","icon":"goal","color":"home","lit":false,"gray":false,"hold":false,"press":true}]})");
        });
    }
    ~FakeEngine() override {
        // close and free the sockets before the server, which would otherwise free them twice
        const auto open = clients;
        clients.clear();
        for (QWebSocket *c : open) {
            c->disconnect(this);
            c->abort();
            delete c;
        }
        server.close();
    }
    bool listen(quint16 port = 0) { return server.listen(QHostAddress::LocalHost, port); }
    QUrl url() const { return QUrl(QString("ws://127.0.0.1:%1/ws").arg(server.serverPort())); }
    void broadcast(const QString &m) { for (auto *c : clients) c->sendTextMessage(m); }
};

class TestEngineClient : public QObject {
    Q_OBJECT
    FakeEngine *fake = nullptr;
    EngineClient *client = nullptr;

    QJsonObject lastSent() {
        if (!QTest::qWaitFor([&] { return !fake->received.isEmpty(); }, 2000))
            return {};
        return fake->received.takeLast();
    }

private slots:
    void init() {
        fake = new FakeEngine;
        QVERIFY(fake->listen());
        client = new EngineClient;
        client->setUrl(fake->url());
        client->start();
        QTRY_VERIFY_WITH_TIMEOUT(client->ready(), 3000);
    }
    void cleanup() {
        delete client;
        delete fake;
    }

    void showsTheStateTheEngineSends() {
        QVERIFY(client->connected());
        QCOMPARE(client->engineVersion(), "9.9.9");
        QCOMPARE(client->homeScore(), 2);
        QCOMPARE(client->awayScore(), 1);
        QCOMPARE(client->period(), 2);
        QCOMPARE(client->clock(), 767.0);
        QCOMPARE(client->slotList().size(), 3);
        QCOMPARE(client->queue().size(), 2);
        QCOMPARE(client->teams()["home"].toMap()["short"].toString(), "NOR");
        QCOMPARE(client->session(), "Demo");
        QVERIFY(client->dirty());
        QVERIFY(client->autoAdvance());
        QCOMPARE(client->sessions().size(), 1);
        QCOMPARE(client->pos(), 63.4);
    }

    // SD-02, SD-08: the deck's keys and whether one is plugged in.
    void showsTheDeckTheEngineSends() {
        QTRY_COMPARE(client->deckKeys().size(), 1);
        QCOMPARE(client->deckKeys()[0].toMap()["label"].toString(), "Home goal");
        QVERIFY(!client->deckConnected());
        QCOMPARE(client->deckSkin(), "lcars");
        QCOMPARE(client->deckBrightness(), 70);
        QSignalSpy changed(client, &EngineClient::deckChanged);
        fake->broadcast(R"({"type":"deck","connected":true,"skin":"solarized-dark","brightness":40,"keys":[]})");
        QTRY_COMPARE(changed.count(), 1);
        QVERIFY(client->deckConnected());
        QCOMPARE(client->deckSkin(), "solarized-dark");
        QCOMPARE(client->deckKeys().size(), 0);
    }

    void findsTheTrackThatPlays() {
        QCOMPARE(client->nowTrack().toMap()["t"].toString(), "Blue Line Blues");
        QVERIFY(!client->resumeTrack().isValid());
        QCOMPARE(client->slotById("home")["name"].toString(), "Home goal");
        QVERIFY(client->slotById("nope").isEmpty());

        QSignalSpy changed(client, &EngineClient::stateChanged);
        QString s = fake->state;
        s.replace(R"("now":{"kind":"slot","id":"pause","i":1,"pos":63.4,"paused":false,"fade":0})", R"("now":{"kind":"queue","i":0,"pos":7,"paused":true,"fade":0})");
        s.replace(R"("resume":null)", R"("resume":{"kind":"slot","id":"home","i":1,"pos":4})");
        fake->broadcast(s);
        QTRY_COMPARE(changed.count(), 1);
        QCOMPARE(client->nowTrack().toMap()["t"].toString(), "Queue One");
        QCOMPARE(client->resumeTrack().toMap()["t"].toString(), "Light the Lamp");

        s.replace(R"("now":{"kind":"queue","i":0,"pos":7,"paused":true,"fade":0})", R"("now":null)");
        fake->broadcast(s);
        QTRY_COMPARE(changed.count(), 2);
        QVERIFY(!client->nowTrack().isValid());
        QVERIFY(!client->now().isValid());
    }

    void aTickMovesThePlayheadWithoutAWholeNewState() {
        QSignalSpy changed(client, &EngineClient::stateChanged);
        QSignalSpy ticked(client, &EngineClient::ticked);
        fake->broadcast(R"({"type":"tick","pos":70.2,"fade":1.5,"clock":760})");
        QTRY_COMPARE(ticked.count(), 1);
        QCOMPARE(client->pos(), 70.2);
        QCOMPARE(client->fadeLeft(), 1.5);
        QCOMPARE(client->clock(), 760.0);
        QCOMPARE(changed.count(), 0);
    }

    void sendsTheCommandsOfTheProtocol() {
        struct Case { std::function<bool()> call; const char *json; };
        const QList<Case> cases{
            {[&] { return client->playSlot("home"); }, R"({"cmd":"play_slot","slot":"home"})"},
            {[&] { return client->next(); }, R"({"cmd":"next"})"},
            {[&] { return client->pause(); }, R"({"cmd":"pause"})"},
            {[&] { return client->fade(); }, R"({"cmd":"fade"})"},
            {[&] { return client->score("away", -1); }, R"({"cmd":"score","delta":-1,"team":"away"})"},
            {[&] { return client->clockToggle(); }, R"({"cmd":"clock_toggle"})"},
            {[&] { return client->periodNext(); }, R"({"cmd":"period_next"})"},
            {[&] { return client->setAutoAdvance(false); }, R"({"cmd":"auto","on":false})"},
            {[&] { return client->setNext("pause", 1); }, R"({"cmd":"set_next","i":1,"slot":"pause"})"},
            {[&] { return client->queueRow(0); }, R"({"cmd":"queue_row","i":0})"},
            {[&] { return client->reshuffle(); }, R"({"cmd":"reshuffle"})"},
            {[&] { return client->newGame(); }, R"({"cmd":"new_game"})"},
            {[&] { return client->nudgeStart("home", 1, -0.5); }, R"({"cmd":"nudge_start","delta":-0.5,"i":1,"slot":"home"})"},
            {[&] { return client->setStart("home", 1, 12.25); }, R"({"cmd":"set_start","i":1,"slot":"home","start":12.25})"},
            {[&] { return client->preview("home", 0); }, R"({"cmd":"preview","i":0,"slot":"home"})"},
            {[&] { return client->setTeams("A", "AA", "B", ""); }, R"({"away":{"name":"B","short":""},"cmd":"teams","home":{"name":"A","short":"AA"}})"},
            {[&] { return client->sessionSave("  U16  ", true); }, R"({"cmd":"session_save","name":"U16","overwrite":true})"},
            {[&] { return client->sessionSave("", false); }, R"({"cmd":"session_save","overwrite":false})"},
            {[&] { return client->sessionLoad("U16", true); }, R"({"cmd":"session_load","fresh":true,"name":"U16"})"},
            {[&] { return client->sessionDelete("U16"); }, R"({"cmd":"session_delete","name":"U16"})"},
            {[&] { return client->spotifyLogin(); }, R"({"cmd":"spotify_login"})"},
            {[&] { return client->spotifyCode(" http:/" "/127.0.0.1:8898/login?code=c&state=s "); }, "{\"cmd\":\"spotify_code\",\"url\":\"http:/" "/127.0.0.1:8898/login?code=c&state=s\"}"},
            {[&] { return client->spotifyLogout(); }, R"({"cmd":"spotify_logout"})"},
            {[&] { return client->addLink("pause", " spotify:track:x "); }, R"({"cmd":"add_link","link":"spotify:track:x","slot":"pause"})"},
            {[&] { return client->addLink("", "spotify:album:x"); }, R"({"cmd":"add_link","link":"spotify:album:x"})"},
            {[&] { return client->deckPress(23, true); }, R"({"cmd":"deck_press","down":true,"key":23})"},
            {[&] { return client->deckPress(23, false); }, R"({"cmd":"deck_press","down":false,"key":23})"},
            {[&] { return client->setDeckBrightness(40); }, R"({"cmd":"deck_brightness","value":40})"},
            {[&] { return client->setDeckSkin("solarized-light"); }, R"({"cmd":"deck_skin","skin":"solarized-light"})"},
        };
        for (const Case &c : cases) {
            QVERIFY(c.call());
            const QJsonObject got = lastSent();
            QCOMPARE(QString(QJsonDocument(got).toJson(QJsonDocument::Compact)), QString(c.json));
        }
    }

    void showsSpotifysStatus() {
        QSignalSpy changed(client, &EngineClient::spotifyChanged);
        fake->broadcast(R"({"type":"spotify","state":"ready","user":"falken","sim":false})");
        QTRY_COMPARE(changed.count(), 1);
        QCOMPARE(client->spotify().value("state").toString(), "ready");
        QCOMPARE(client->spotify().value("user").toString(), "falken");
        QVERIFY(!client->spotify().contains("type"));
    }

    void showsTheSoundOutput() {
        QSignalSpy changed(client, &EngineClient::audioChanged);
        fake->broadcast(R"({"type":"audio","output":"lost","error":"The sound output stopped: gone"})");
        QTRY_COMPARE(changed.count(), 1);
        QCOMPARE(client->audio().value("output").toString(), "lost");
        QVERIFY(client->silent());
        fake->broadcast(R"({"type":"audio","output":"ok","error":null})");
        QTRY_COMPARE(changed.count(), 2);
        QVERIFY(!client->silent());
    }

    void passesOnToastsAndErrors() {
        QSignalSpy toast(client, &EngineClient::toast);
        QSignalSpy error(client, &EngineClient::engineError);
        fake->broadcast(R"({"type":"toast","text":"Saved U16"})");
        fake->broadcast(R"({"type":"error","code":"exists","name":"U16","text":"A session called U16 exists."})");
        QTRY_COMPARE(error.count(), 1);
        QCOMPARE(toast.count(), 1);
        QCOMPARE(toast.at(0).at(0).toString(), "Saved U16");
        QCOMPARE(error.at(0).at(1).toString(), "exists");
        QCOMPARE(error.at(0).at(2).toString(), "U16");
    }

    void refusesToSendWhenNotConnected() {
        EngineClient offline;
        QSignalSpy toast(&offline, &EngineClient::toast);
        QVERIFY(!offline.playSlot("home"));
        QCOMPARE(toast.count(), 1);
        QCOMPARE(toast.at(0).at(0).toString(), "Not connected to the engine");
    }

    void reconnectsWhenTheEngineComesBack() {
        const quint16 port = fake->server.serverPort();
        delete fake;
        fake = nullptr;
        QTRY_VERIFY_WITH_TIMEOUT(!client->connected(), 3000);
        fake = new FakeEngine;
        QVERIFY(fake->listen(port));
        QTRY_VERIFY_WITH_TIMEOUT(client->connected(), 8000);
        QTRY_COMPARE_WITH_TIMEOUT(client->homeScore(), 2, 3000);
    }

    void staysConnectedOnceConnected() {
        // the retry timer must not drop a connection that works
        QTest::qWait(2600);
        QVERIFY(client->connected());
        QCOMPARE(fake->clients.size(), 1);
    }

    void warnsAboutAnotherProtocol() {
        FakeEngine other;
        other.protocol = 2;
        QVERIFY(other.listen());
        EngineClient c;
        QSignalSpy error(&c, &EngineClient::engineError);
        c.setUrl(other.url());
        c.start();
        QTRY_COMPARE_WITH_TIMEOUT(error.count(), 1, 3000);
        QCOMPARE(error.at(0).at(1).toString(), "protocol");
    }

    void aNewAddressConnectsThere() {
        FakeEngine other;
        other.state.replace(R"("score":{"home":2,"away":1})", R"("score":{"home":7,"away":0})");
        QVERIFY(other.listen());
        client->setUrl(other.url());
        QTRY_COMPARE_WITH_TIMEOUT(client->homeScore(), 7, 3000);
    }
};

QTEST_GUILESS_MAIN(TestEngineClient)
#include "tst_engineclient.moc"
